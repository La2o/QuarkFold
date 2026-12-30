//! The encryption of WinZip with AES-256, which 7-Zip and WinRAR read, too.
use aes::{
    Aes256, Block,
    cipher::{BlockCipherEncrypt, KeyInit},
};
use anyhow::{Result, anyhow};
use hmac::{Mac, SimpleHmacReset};
use sha1::Sha1;
use zeroize::Zeroizing;

type Hmac = SimpleHmacReset<Sha1>;

const SALT: usize = 16;
/// The salt and two bytes that tell most wrong passwords.
pub(super) const BEFORE: usize = SALT + 2;
/// The authentication code after the data.
pub(super) const AFTER: usize = 10;
/// The format has this fixed number.
const ROUNDS: u32 = 1000;
const BLOCK: usize = 16;

/// Encrypts one file from its start to its end.
pub(super) struct Cipher {
    aes: Aes256,
    mac: Hmac,
    /// Counts blocks from 1, with the lowest byte first.
    counter: u128,
    /// The key stream of the block that the last call has begun, and how much
    /// of it is used.
    rest: [u8; BLOCK],
    used: usize,
}

impl Cipher {
    /// A cipher with a new random salt, and the bytes that go before the data.
    pub(super) fn new(password: &str) -> Result<(Self, [u8; BEFORE])> {
        let mut salt = [0; SALT];
        getrandom::fill(&mut salt)
            .map_err(|e| anyhow!("No random numbers for the encryption: {e}"))?;
        Self::with_salt(password, salt)
    }

    fn with_salt(password: &str, salt: [u8; SALT]) -> Result<(Self, [u8; BEFORE])> {
        // The keys for AES and for the code, then the check of the password.
        let mut keys = Zeroizing::new([0; 32 + 32 + 2]);
        pbkdf2::pbkdf2::<Hmac>(password.as_bytes(), &salt, ROUNDS, &mut *keys)?;
        let mut before = [0; BEFORE];
        before[..SALT].copy_from_slice(&salt);
        before[SALT..].copy_from_slice(&keys[64..]);
        let cipher = Self {
            aes: Aes256::new_from_slice(&keys[..32])?,
            mac: Hmac::new_from_slice(&keys[32..64])?,
            counter: 1,
            rest: [0; BLOCK],
            used: BLOCK,
        };
        Ok((cipher, before))
    }

    pub(super) fn apply(&mut self, data: &mut [u8]) {
        let begun = data.len().min(BLOCK - self.used);
        let (first, rest) = data.split_at_mut(begun);
        combine(first, &self.rest[self.used..]);
        self.used += begun;
        // Several blocks at once use the processor better.
        let mut stream = [Block::default(); 32];
        for part in rest.chunks_mut(stream.len() * BLOCK) {
            let blocks = &mut stream[..part.len().div_ceil(BLOCK)];
            for block in blocks.iter_mut() {
                *block = self.counter.to_le_bytes().into();
                self.counter += 1;
            }
            self.aes.encrypt_blocks(blocks);
            for (part, block) in part.chunks_mut(BLOCK).zip(blocks) {
                combine(part, block);
                if part.len() < BLOCK {
                    self.rest = (*block).into();
                    self.used = part.len();
                }
            }
        }
        self.mac.update(data);
    }

    /// The bytes that go after the data.
    pub(super) fn finish(self) -> [u8; AFTER] {
        let code = self.mac.finalize().into_bytes();
        std::array::from_fn(|i| code[i])
    }
}

fn combine(data: &mut [u8], key: &[u8]) {
    for (byte, key) in data.iter_mut().zip(key) {
        *byte ^= key;
    }
}

#[test]
fn pieces_of_any_size_give_the_same_as_the_zip_crate() -> Result<()> {
    use std::io::{Cursor, Write};
    let data: Vec<u8> = (0..5000u32).map(|i| (i * i / 32) as u8).collect();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .with_aes_encryption(zip::AesMode::Aes256, "käse");
    zip.start_file("a", options)?;
    zip.write_all(&data)?;
    let archive = zip.finish()?.into_inner();
    // The salt of the crate is random: take it from the archive.
    let start = zip::ZipArchive::new(Cursor::new(&archive))?
        .by_index_raw(0)?
        .data_start()
        .unwrap() as usize;
    let salt: [u8; SALT] = archive[start..start + SALT].try_into()?;
    for step in [1, 15, 16, 17, 511, 512, 5000] {
        let (mut cipher, before) = Cipher::with_salt("käse", salt)?;
        let mut packed = data.clone();
        packed.chunks_mut(step).for_each(|part| cipher.apply(part));
        let all = [&before[..], &packed, &cipher.finish()].concat();
        assert!(archive[start..start + all.len()] == all, "{step}");
    }
    Ok(())
}
