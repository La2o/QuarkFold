//! Encrypted RAR 5 archives: AES-256 in CBC mode, with keys from PBKDF2 and HMAC-SHA256.
//!
//! The records are those of RARLAB's public description of the RAR 5.0 archive format. How many
//! rounds the two other values take and how a digest is folded was confirmed with archives that
//! RAR 7.30 made. No code of another program was used.

use std::collections::HashMap;
use std::io;

use aes::Aes256Dec;
use cbc::cipher::{BlockModeDecrypt, InnerIvInit};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::entry::Checksum;
use crate::rar5::header::Cur;
use crate::{Error, LimitKind, Result, Unsupported};

/// Encrypted data has a whole number of blocks.
pub(crate) const BLOCK: usize = 16;

/// RAR ignores what goes beyond this many UTF-16 units of a password.
const MAX_PASSWORD: usize = 127;

/// Key derivation takes two to the power of this many rounds at most, by the format.
const MAX_STRENGTH: u8 = 24;
/// The source is asked for no bytes after this many rounds, so that it can end the work.
const PULSE: u32 = 1 << 14;

/// What turns a password into a key, as a header states it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Lock {
    salt: [u8; 16],
    strength: u8,
    /// Tells a wrong password.
    check: Option<[u8; 8]>,
}

impl Lock {
    /// Reads the part that the header of an encrypted archive and that of an encrypted file share.
    /// An initialization vector `iv` lies between the salt and the check in the latter.
    pub(crate) fn read(c: &mut Cur<'_>, checked: bool, iv: Option<&mut [u8; 16]>) -> Result<Self> {
        let strength = c.bytes(1)?[0];
        if strength > MAX_STRENGTH {
            return Err(Error::Corrupt("invalid key derivation count"));
        }
        let mut salt = [0; 16];
        salt.copy_from_slice(c.bytes(16)?);
        if let Some(iv) = iv {
            iv.copy_from_slice(c.bytes(16)?);
        }
        let mut check = None;
        if checked {
            let (value, sum) = c.bytes(12)?.split_at(8);
            // A damaged check must not turn the right password away.
            if Sha256::digest(value)[..4] == *sum {
                check = value.try_into().ok();
            }
        }
        Ok(Self {
            salt,
            strength,
            check,
        })
    }

    pub(crate) fn checked(&self) -> bool {
        self.check.is_some()
    }
}

/// How the data of an entry is encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Crypt {
    /// Position in [`Keys`].
    pub key: u32,
    pub iv: [u8; 16],
}

struct Key {
    data: Aes256Dec,
    /// Makes checksums depend on the password.
    sums: Zeroizing<[u8; 32]>,
}

/// The password, and the keys of an archive as far as they were needed.
pub(crate) struct Keys {
    password: Option<Zeroizing<Vec<u8>>>,
    locks: Vec<(Lock, Option<Key>)>,
    places: HashMap<Lock, u32>,
    /// Rounds that may still be done.
    rounds: u64,
}

impl Keys {
    pub(crate) fn new(password: Option<&str>, rounds: u64) -> Self {
        Self {
            password: password.map(cut),
            locks: Vec::new(),
            places: HashMap::new(),
            rounds,
        }
    }

    /// The number of a lock. Files packed together usually share one.
    pub(crate) fn add(&mut self, lock: Lock) -> u32 {
        *self.places.entry(lock).or_insert_with(|| {
            self.locks.push((lock, None));
            self.locks.len() as u32 - 1
        })
    }

    /// Makes key `i` from the password if that did not happen yet. `pulse` is called now and then
    /// and can end the work.
    pub(crate) fn unlock(
        &mut self,
        i: u32,
        mut pulse: impl FnMut() -> io::Result<()>,
    ) -> Result<()> {
        let (lock, key) = &mut self.locks[i as usize];
        if key.is_some() {
            return Ok(());
        }
        let password = self.password.as_ref().ok_or(Error::PasswordRequired)?;
        let count = 1u32 << lock.strength;
        self.rounds = self
            .rounds
            .checked_sub(count.into())
            .ok_or(Error::Limit(LimitKind::KeyRounds))?;
        // PBKDF2 with one block of output, which goes on for the two other values.
        let mac = Hmac::<Sha256>::new_from_slice(password).expect("any length will do");
        let mut last = mac
            .clone()
            .chain_update(lock.salt)
            .chain_update([0, 0, 0, 1]);
        let mut sum = Zeroizing::new([0u8; 32]);
        let mut made: [Zeroizing<[u8; 32]>; 3] = Default::default();
        for round in 1..=count + 32 {
            let u = last.finalize().into_bytes();
            sum.iter_mut().zip(&u).for_each(|(s, u)| *s ^= u);
            if round >= count && (round - count).is_multiple_of(16) {
                made[(round - count) as usize / 16] = sum.clone();
            }
            if round.is_multiple_of(PULSE) {
                pulse()?;
            }
            last = mac.clone().chain_update(u);
        }
        let [data, sums, check] = made;
        if lock.check.is_some_and(|c| fold::<8>(&check[..]) != c) {
            return Err(Error::WrongPassword);
        }
        let data = Aes256Dec::new((&*data).into());
        *key = Some(Key { data, sums });
        Ok(())
    }

    fn key(&self, i: u32) -> Result<&Key> {
        let key = self.locks.get(i as usize).and_then(|k| k.1.as_ref());
        key.ok_or(Error::PasswordRequired)
    }

    /// Decrypts whole blocks that follow the encrypted block `before`.
    pub(crate) fn decrypt(&self, i: u32, before: &[u8; 16], data: &mut [u8]) -> Result<()> {
        let key = &self.key(i)?.data;
        let (blocks, rest) = data.as_chunks_mut::<BLOCK>();
        if !rest.is_empty() {
            return Err(Error::Corrupt("encrypted data of an odd size"));
        }
        cbc::Decryptor::inner_iv_init(key.clone(), before.into())
            .decrypt_blocks(aes::Block::cast_slice_from_core_mut(blocks));
        Ok(())
    }

    /// What the archive stores in place of `sum`.
    pub(crate) fn seal(&self, i: u32, sum: Checksum) -> Result<Checksum> {
        let mac = Hmac::<Sha256>::new_from_slice(&self.key(i)?.sums[..]).expect("any length");
        Ok(match sum {
            Checksum::Crc32(c) => {
                let d = mac.chain_update(c.to_le_bytes()).finalize().into_bytes();
                Checksum::Crc32(u32::from_le_bytes(fold(&d)))
            }
            Checksum::Blake2sp(h) => {
                Checksum::Blake2sp(mac.chain_update(h).finalize().into_bytes().into())
            }
        })
    }
}

/// What RAR uses of a password, as UTF-8. If only half of the last character fits, RAR writes that
/// half in three bytes.
fn cut(password: &str) -> Zeroizing<Vec<u8>> {
    let mut out = Zeroizing::new(Vec::with_capacity(password.len()));
    let mut left = MAX_PASSWORD;
    for c in password.chars() {
        let mut units = [0; 2];
        let units = c.encode_utf16(&mut units);
        if units.len() > left {
            if left > 0 {
                let half = units[0];
                let bytes = [0xe0 | half >> 12, 0x80 | half >> 6 & 63, 0x80 | half & 63];
                out.extend(bytes.map(|b| b as u8));
            }
            break;
        }
        left -= units.len();
        out.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
    }
    out
}

/// Reads the record of an encrypted file and returns how its data is encrypted, and whether its
/// checksum depends on the password.
pub(crate) fn file_record(c: &mut Cur<'_>, keys: &mut Keys) -> Result<(Crypt, bool, bool)> {
    version(c)?;
    let flags = c.vint()?;
    let mut iv = [0; 16];
    let lock = Lock::read(c, flags & 1 != 0, Some(&mut iv))?;
    let key = keys.add(lock);
    Ok((Crypt { key, iv }, flags & 2 != 0, lock.checked()))
}

/// Reads the header in front of encrypted headers.
pub(crate) fn archive_record(c: &mut Cur<'_>) -> Result<Lock> {
    version(c)?;
    let flags = c.vint()?;
    Lock::read(c, flags & 1 != 0, None)
}

fn version(c: &mut Cur<'_>) -> Result<()> {
    match c.vint()? {
        0 => Ok(()),
        v => Err(Error::Unsupported(Unsupported::Encryption(v))),
    }
}

fn fold<const N: usize>(digest: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    for (i, b) in digest.iter().enumerate() {
        out[i % N] ^= b;
    }
    out
}
