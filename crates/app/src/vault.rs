//! Passwords that have worked. Those of this session are only in memory. Those
//! that the user wants to keep are in the password store of Windows.
//!
//! Nothing here implements Debug, so that no password gets into a message.
use std::{
    io,
    time::{SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

type Secret = Zeroizing<String>;

/// The most that Windows stores in one entry, in bytes.
const MAX_ENTRY: usize = 2560;
const MAX_SESSION: usize = 10;
/// Each try takes up to a second.
const MAX_TRIES: usize = 20;

/// One entry for each password. The names of the entries tell nothing.
pub(crate) trait Store {
    fn read(&self) -> io::Result<Vec<(String, Zeroizing<Vec<u8>>)>>;
    /// Replaces the entry with this name, or makes a new one.
    fn write(&self, name: Option<&str>, data: &mut [u8]) -> io::Result<()>;
    fn remove(&self, name: &str) -> io::Result<()>;
}

/// What an entry of the store holds.
pub(crate) struct Saved {
    pub entry: String,
    pub password: Secret,
    /// The name of the archive that it was last used for.
    pub archive: String,
    /// In seconds since 1970.
    pub saved: u64,
    pub used: u64,
}

impl Saved {
    fn parse(entry: String, data: &[u8]) -> Option<Self> {
        let mut parts = std::str::from_utf8(data).ok()?.splitn(5, '\n');
        if parts.next()? != "1" {
            return None; // From a later version.
        }
        let saved = parts.next()?.parse().ok()?;
        let used = parts.next()?.parse().ok()?;
        let archive = parts.next()?.to_owned();
        let password = Zeroizing::new(parts.next()?.to_owned());
        (!password.is_empty()).then_some(Self {
            entry,
            password,
            archive,
            saved,
            used,
        })
    }

    fn data(&self) -> io::Result<Zeroizing<Vec<u8>>> {
        let head = format!("1\n{}\n{}\n", self.saved, self.used);
        let room = MAX_ENTRY
            .checked_sub(head.len() + 1 + self.password.len())
            .ok_or(io::ErrorKind::FileTooLarge)?;
        // The password comes last, because it can hold any character.
        let mut name = self.archive.replace(char::is_control, " ");
        while name.len() > room {
            name.pop();
        }
        // With all its room from the start, so that growing leaves no copy behind.
        let mut data = Zeroizing::new(Vec::with_capacity(MAX_ENTRY));
        for part in [&head, &name, "\n", self.password.as_str()] {
            data.extend_from_slice(part.as_bytes());
        }
        Ok(data)
    }
}

/// A password to try, and its entry if it is a saved one.
pub(crate) struct Candidate {
    pub password: Secret,
    pub entry: Option<String>,
}

pub(crate) struct Passwords {
    /// With the name of the archive, the last one first.
    session: Vec<(Secret, String)>,
    /// Only Windows has one.
    store: Option<Box<dyn Store>>,
}

impl Default for Passwords {
    fn default() -> Self {
        Self {
            session: Vec::new(),
            store: store(),
        }
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_secs())
}

impl Passwords {
    #[cfg(test)]
    pub(crate) fn with_store(store: Box<dyn Store>) -> Self {
        Self {
            session: Vec::new(),
            store: Some(store),
        }
    }

    pub(crate) fn can_save(&self) -> bool {
        self.store.is_some()
    }

    #[cfg(test)]
    pub(crate) fn session(&self) -> Vec<&str> {
        self.session.iter().map(|(p, _)| p.as_str()).collect()
    }

    pub(crate) fn worked(&mut self, archive: &str, password: &Secret) {
        self.session.retain(|(known, _)| known != password);
        self.session
            .insert(0, (password.clone(), archive.to_owned()));
        self.session.truncate(MAX_SESSION);
    }

    /// The last one used comes first.
    pub(crate) fn saved(&self) -> io::Result<Vec<Saved>> {
        let entries = self.store.as_ref().map(|store| store.read()).transpose()?;
        let mut saved = entries
            .into_iter()
            .flatten()
            .filter_map(|(entry, data)| Saved::parse(entry, &data))
            .collect::<Vec<_>>();
        saved.sort_by_key(|saved| std::cmp::Reverse(saved.used));
        Ok(saved)
    }

    /// What to try on this archive, the most likely one first. `open` is the
    /// password of the open archive.
    pub(crate) fn candidates(&self, archive: &str, open: Option<&Secret>) -> Vec<Candidate> {
        // Without the store there are still the others.
        let saved = self.saved().unwrap_or_default();
        let session = self.session.iter().map(|(password, name)| (password, name));
        let stored = saved.iter().map(|saved| (&saved.password, &saved.archive));
        let known = session.chain(stored).collect::<Vec<_>>();
        let same = known.iter().filter(|(_, name)| *name == archive);
        let mut found: Vec<Candidate> = Vec::new();
        for password in open
            .into_iter()
            .chain(same.map(|known| known.0))
            .chain(known.iter().map(|known| known.0))
        {
            if found.iter().any(|other| other.password == *password) {
                continue;
            }
            let entry = saved.iter().find(|saved| saved.password == *password);
            found.push(Candidate {
                password: password.clone(),
                entry: entry.map(|saved| saved.entry.clone()),
            });
        }
        found.truncate(MAX_TRIES);
        found
    }

    /// Keep a password that was proven to be right.
    pub(crate) fn save(&self, archive: &str, password: &Secret) -> io::Result<()> {
        let store = self.store.as_ref().ok_or(io::ErrorKind::Unsupported)?;
        let present = self.saved()?.into_iter().find(|s| s.password == *password);
        let now = now();
        let saved = Saved {
            saved: present.as_ref().map_or(now, |present| present.saved),
            entry: String::new(),
            password: password.clone(),
            archive: archive.to_owned(),
            used: now,
        };
        let entry = present.as_ref().map(|present| present.entry.as_str());
        store.write(entry, &mut saved.data()?)
    }

    /// Note the archive that a saved password was used for.
    pub(crate) fn used(&self, entry: &str, archive: &str) -> io::Result<()> {
        let saved = self.saved()?.into_iter().find(|s| s.entry == entry);
        // It may have been removed in another window. Then it stays away.
        match saved {
            Some(saved) => self.save(archive, &saved.password),
            None => Ok(()),
        }
    }

    /// Also forgets it for the rest of this session.
    pub(crate) fn remove(&mut self, saved: &Saved) -> io::Result<()> {
        if let Some(store) = &self.store {
            store.remove(&saved.entry)?;
        }
        self.session.retain(|(known, _)| *known != saved.password);
        Ok(())
    }
}

#[cfg(test)]
fn store() -> Option<Box<dyn Store>> {
    Some(Box::<tests::Memory>::default())
}

#[cfg(all(windows, not(test)))]
fn store() -> Option<Box<dyn Store>> {
    Some(Box::new(system::Credentials("QuarkFold/password/")))
}

#[cfg(not(any(windows, test)))]
fn store() -> Option<Box<dyn Store>> {
    None
}

/// The day as the user writes it.
#[cfg(windows)]
pub(crate) use system::day;

#[cfg(not(windows))]
pub(crate) fn day(seconds: u64) -> String {
    let (year, month, day) = calendar(seconds / 86400);
    format!("{year}-{month:02}-{day:02}")
}

/// Year, month and day from the days since 1970.
fn calendar(days: u64) -> (u64, u64, u64) {
    // Count from 1 March of the year 0, so that the leap day ends a year.
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let first = (153 * month + 2) / 5;
    let january = month >= 10;
    let number = if january { month - 9 } else { month + 3 };
    let year = era * 400 + year + u64::from(january);
    (year, number, day - first + 1)
}

#[cfg(windows)]
mod system {
    use super::*;
    use ring::rand::{SecureRandom, SystemRandom};
    use std::{ptr, slice};
    use windows_sys::Win32::{
        Foundation::{ERROR_NOT_FOUND, FILETIME, SYSTEMTIME},
        Globalization::{DATE_SHORTDATE, GetDateFormatEx},
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW,
            CredEnumerateW, CredFree, CredWriteW,
        },
        Storage::FileSystem::FileTimeToLocalFileTime,
    };
    use zeroize::Zeroize;

    /// The Windows Credential Manager. Holds the start of the entry names.
    pub(super) struct Credentials(pub &'static str);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn check(result: i32) -> io::Result<()> {
        if result == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    impl Store for Credentials {
        fn read(&self) -> io::Result<Vec<(String, Zeroizing<Vec<u8>>)>> {
            let filter = wide(&format!("{}*", self.0));
            let mut count = 0;
            let mut found: *mut *mut CREDENTIALW = ptr::null_mut();
            // SAFETY: the filter ends with a zero, and both results outlive the call.
            let result =
                check(unsafe { CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut found) });
            match result {
                Err(e) if e.raw_os_error() == Some(ERROR_NOT_FOUND as i32) => return Ok(vec![]),
                result => result?,
            }
            let mut entries = Vec::new();
            // SAFETY: Windows returned `count` pointers to complete entries. Their
            // names end with a zero, and an empty entry may have no data. Nothing
            // points into this memory any more when it is wiped and given back.
            unsafe {
                for &item in slice::from_raw_parts(found, count as usize) {
                    let item = &*item;
                    let name = item.TargetName;
                    let length = (0..).take_while(|&i| *name.add(i) != 0).count();
                    let name = String::from_utf16_lossy(slice::from_raw_parts(name, length));
                    if !item.CredentialBlob.is_null() {
                        let size = item.CredentialBlobSize as usize;
                        let data = slice::from_raw_parts_mut(item.CredentialBlob, size);
                        if item.Type == CRED_TYPE_GENERIC {
                            entries.push((name, Zeroizing::new(data.to_vec())));
                        }
                        data.zeroize();
                    }
                }
                CredFree(found.cast());
            }
            Ok(entries)
        }

        fn write(&self, name: Option<&str>, data: &mut [u8]) -> io::Result<()> {
            let name = match name {
                Some(name) => name.to_owned(),
                None => {
                    let mut random = [0; 16];
                    SystemRandom::new()
                        .fill(&mut random)
                        .map_err(|_| io::Error::other("No random numbers"))?;
                    format!("{}{:032x}", self.0, u128::from_le_bytes(random))
                }
            };
            let mut name = wide(&name);
            let entry = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: name.as_mut_ptr(),
                CredentialBlobSize: data.len() as u32,
                CredentialBlob: data.as_mut_ptr(),
                // On this PC only, also with a profile that moves between PCs.
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            };
            // SAFETY: the name and the data live for the call, which copies them.
            check(unsafe { CredWriteW(&entry, 0) })
        }

        fn remove(&self, name: &str) -> io::Result<()> {
            let name = wide(name);
            // SAFETY: the name ends with a zero and lives for the call.
            match check(unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) }) {
                Err(e) if e.raw_os_error() == Some(ERROR_NOT_FOUND as i32) => Ok(()),
                result => result,
            }
        }
    }

    pub(crate) fn day(seconds: u64) -> String {
        // Windows counts tenths of a microsecond from 1601.
        const EPOCH: u64 = 11_644_473_600;
        let ticks = (seconds + EPOCH) * 10_000_000;
        let utc = FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };
        let mut local = utc;
        // SAFETY: both times live for the call. If it fails, the day is that of UTC.
        unsafe { FileTimeToLocalFileTime(&utc, &mut local) };
        let ticks = u64::from(local.dwHighDateTime) << 32 | u64::from(local.dwLowDateTime);
        let (year, month, day) = calendar((ticks / 10_000_000).saturating_sub(EPOCH) / 86400);
        let date = SYSTEMTIME {
            wYear: year as u16,
            wMonth: month as u16,
            wDay: day as u16,
            ..Default::default()
        };
        let mut text = [0; 80];
        // SAFETY: the date and the buffer live for the call, which gets its size.
        let length = unsafe {
            GetDateFormatEx(
                ptr::null(),
                DATE_SHORTDATE,
                &date,
                ptr::null(),
                text.as_mut_ptr(),
                text.len() as i32,
                ptr::null(),
            )
        };
        if length < 1 {
            return format!("{year}-{month:02}-{day:02}");
        }
        String::from_utf16_lossy(&text[..length as usize - 1])
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeMap,
        rc::Rc,
    };

    /// Stands in for the store of Windows, which no test may touch.
    #[derive(Clone, Default)]
    pub(crate) struct Memory {
        pub entries: Rc<RefCell<BTreeMap<String, Vec<u8>>>>,
        pub broken: Rc<Cell<bool>>,
        made: Rc<Cell<u32>>,
    }

    impl Memory {
        fn check(&self) -> io::Result<()> {
            if self.broken.get() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(())
        }
    }

    impl Store for Memory {
        fn read(&self) -> io::Result<Vec<(String, Zeroizing<Vec<u8>>)>> {
            self.check()?;
            let entries = self.entries.borrow();
            let copy = |(name, data): (&String, &Vec<u8>)| (name.clone(), data.clone().into());
            Ok(entries.iter().map(copy).collect())
        }
        fn write(&self, name: Option<&str>, data: &mut [u8]) -> io::Result<()> {
            self.check()?;
            assert!(data.len() <= MAX_ENTRY);
            self.made.set(self.made.get() + 1);
            let name = name.map_or(format!("entry {}", self.made.get()), str::to_owned);
            self.entries.borrow_mut().insert(name, data.to_vec());
            Ok(())
        }
        fn remove(&self, name: &str) -> io::Result<()> {
            self.check()?;
            self.entries.borrow_mut().remove(name);
            Ok(())
        }
    }

    fn secret(text: &str) -> Secret {
        Zeroizing::new(text.to_owned())
    }

    #[test]
    fn the_most_likely_password_comes_first() -> io::Result<()> {
        let mut known = Passwords::default();
        for i in 0..12 {
            known.save(&format!("saved-{i}.zip"), &secret(&format!("s{i}")))?;
            known.worked(&format!("{i}.zip"), &secret(&format!("{i}")));
        }
        known.worked("again.zip", &secret("5"));
        known.save("same.zip", &secret("6"))?;
        let open = secret("open");
        let list = known.candidates("saved-3.zip", Some(&open));
        assert_eq!(list.len(), MAX_TRIES);
        let order = list.iter().map(|c| c.password.as_str()).collect::<Vec<_>>();
        // The open archive, the same name, this session, and then the saved ones.
        let expected = [
            "open", "s3", "5", "11", "10", "9", "8", "7", "6", "4", "3", "2",
        ];
        assert_eq!(order[..12], expected);
        assert!(order[12..].iter().all(|p| p.starts_with('s')));
        let stored = list.iter().map(|c| c.entry.is_some()).collect::<Vec<_>>();
        assert!(stored[1] && stored[8] && !stored[0] && !stored[2]);
        known.session.clear();
        assert_eq!(&*known.candidates("same.zip", None)[0].password, "6");
        Ok(())
    }

    #[test]
    fn an_entry_keeps_any_password_and_stays_below_the_limit() -> io::Result<()> {
        let memory = Memory::default();
        let mut known = Passwords::with_store(Box::new(memory.clone()));
        let odd = secret("1\n2\n ü 🔑\t\n");
        known.save("a\nb.zip", &odd)?;
        known.save("later.zip", &odd)?;
        let saved = known.saved()?;
        assert_eq!(saved.len(), 1, "one entry for each password");
        assert!(saved[0].password == odd);
        assert_eq!(saved[0].archive, "later.zip");
        assert!(saved[0].saved > 1_700_000_000 && saved[0].used >= saved[0].saved);

        known.save(&"ü".repeat(2000), &secret(&"p".repeat(2000)))?;
        assert_eq!(known.saved()?.len(), 2);
        assert!(known.save("b.zip", &secret(&"p".repeat(2600))).is_err());

        // What a later version or another program wrote is left alone.
        for data in ["2\n1\n1\na\nb", "1\n1\n1\na\n", "", "1\nx\n1\na\nb"] {
            memory.write(Some(data), &mut data.as_bytes().to_vec())?;
        }
        assert_eq!(known.saved()?.len(), 2);

        known.worked("later.zip", &odd);
        let saved = known.saved()?;
        let first = saved.iter().find(|s| s.password == odd).unwrap();
        known.remove(first)?;
        assert_eq!(known.saved()?.len(), 1);
        assert!(known.session().is_empty(), "it is not tried any more");
        known.used(&first.entry, "c.zip")?;
        assert_eq!(known.saved()?.len(), 1);
        Ok(())
    }

    #[test]
    fn days_follow_the_calendar() {
        for (days, date) in [
            (0, (1970, 1, 1)),
            (11_016, (2000, 2, 29)),
            (11_017, (2000, 3, 1)),
            (20_088, (2024, 12, 31)),
            (47_540, (2100, 2, 28)),
            (47_541, (2100, 3, 1)),
        ] {
            assert_eq!(calendar(days), date);
        }
        assert!(day(1_700_000_000).contains("23"));
    }

    /// Uses the real store of this account, with names of its own.
    #[cfg(windows)]
    #[test]
    #[ignore = "writes to the password store of Windows and removes it again"]
    fn windows_keeps_lists_and_removes_an_entry() -> io::Result<()> {
        struct Clean(system::Credentials);
        impl Drop for Clean {
            fn drop(&mut self) {
                for (name, _) in self.0.read().unwrap_or_default() {
                    let _ = self.0.remove(&name);
                }
            }
        }
        const NAMES: &str = "QuarkFold-test-only/password/";
        let _clean = Clean(system::Credentials(NAMES));
        let mut known = Passwords::with_store(Box::new(system::Credentials(NAMES)));
        assert!(known.saved()?.is_empty(), "left over from an earlier run");
        let password = secret("not a real password ü🔑");
        known.save("test-only.zip", &password)?;
        known.save(&"n".repeat(250), &secret(&"p".repeat(2200)))?;
        known.save("again.zip", &password)?;
        let saved = known.saved()?;
        assert_eq!(saved.len(), 2);
        let entry = saved.iter().find(|s| s.password == password).unwrap();
        assert_eq!(entry.archive, "again.zip");
        for saved in &saved {
            assert!(saved.entry.starts_with(NAMES));
            assert_eq!(saved.entry.len(), NAMES.len() + 32);
            assert!(!saved.entry.contains("again"));
        }
        for saved in &saved {
            known.remove(saved)?;
        }
        assert!(known.saved()?.is_empty());
        Ok(())
    }
}
