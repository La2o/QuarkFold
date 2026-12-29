use super::*;
use io::{Seek, SeekFrom};
use zip::ZipArchive;

/// Open a ZIP file. The reader keeps only the last of several entries with the
/// same name. Refuse that, except for repeated folders without content.
pub(super) fn open(file: File) -> Result<ZipArchive<BufReader<File>>> {
    let archive = ZipArchive::new(BufReader::with_capacity(128 << 10, file))?;
    if !archive.has_duplicate_names() {
        return Ok(archive);
    }
    // Copies of a folder can differ in their permissions, but none may be a link
    // or a special entry.
    let ordinary = |attributes: u32| matches!(attributes >> 16 & TYPE, 0 | FOLDER | 0o100000);
    // The position of each entry that was kept, and the names of folders.
    let mut kept = HashSet::new();
    let mut folders = HashSet::new();
    for i in 0..archive.len() {
        let item = archive.by_index_data(i)?;
        kept.insert(item.central_header_start());
        if item.is_dir() && item.size() == 0 && ordinary(item.external_attributes()) {
            folders.insert(item.name_raw().to_vec());
        }
    }
    let mut at = archive.central_directory_start();
    let mut input = archive.into_inner();
    input.seek(SeekFrom::Start(at))?;
    loop {
        let mut signature = [0; 4];
        input.read_exact(&mut signature)?;
        if &signature != b"PK\x01\x02" {
            break;
        }
        let mut header = [0; 42];
        input.read_exact(&mut header)?;
        let short = |n: usize| u16::from_le_bytes([header[n], header[n + 1]]);
        let long = |n: usize| u32::from(short(n)) | u32::from(short(n + 2)) << 16;
        let mut name = vec![0; usize::from(short(24))];
        input.read_exact(&mut name)?;
        // Checksum and size of the content.
        let empty = long(12) == 0 && long(20) == 0;
        ensure!(
            kept.contains(&at) || (empty && ordinary(long(34)) && folders.contains(&name)),
            "Duplicate ZIP member names: {:?}",
            String::from_utf8_lossy(&name)
        );
        let rest = i64::from(short(26)) + i64::from(short(28));
        input.seek_relative(rest)?;
        at += 46 + name.len() as u64 + rest as u64;
    }
    Ok(ZipArchive::new(input)?)
}

/// Some writers mark a folder only by its Unix type or its DOS attribute. If
/// there is a Unix type, it counts. Never take content for a folder.
pub(super) fn is_dir(slash: bool, size: u64, mode: Option<u32>, attributes: u32) -> bool {
    slash
        || size == 0
            && match mode.unwrap_or_default() & TYPE {
                0 => attributes & 0x10 != 0,
                kind => kind == FOLDER,
            }
}

impl Scan<'_> {
    pub(super) fn zip_member(
        &mut self,
        file: File,
        name: &str,
        expected_size: u64,
    ) -> Result<Summary> {
        names::check(self.job, Zip)?;
        let packed = file.metadata()?.len();
        let mut archive = ZipArchive::new(BufReader::with_capacity(self.read_ahead(), file))?;
        ensure!(
            archive.len() <= self.job.options.max_entries,
            "Too many entries"
        );
        // The ZIP reader indexes by raw name and can collapse identical keys.
        // Index also rejects aliases after path normalization, NFC and case folding.
        // Repeated folders are refused too, because the header check below is
        // not available with them.
        ensure!(!archive.has_duplicate_names(), "Duplicate ZIP member names");
        let mut directory = Index::default();
        let mut selected = None;
        for i in 0..archive.len() {
            self.job.check()?;
            let item = archive.by_index_data(i)?;
            let path = item.name()?;
            ensure!(!path.starts_with('/'), "Absolute path in archive");
            let attributes = item.external_attributes();
            let dir = is_dir(item.is_dir(), item.size(), item.unix_mode(), attributes);
            // Match the name exposed by list(), including its handling of ./.
            let mut clean = path.trim_start_matches("./");
            if dir {
                clean = clean.trim_end_matches('/');
                if (clean.is_empty() || clean == ".") && item.size() == 0 {
                    continue;
                }
            }
            directory.register(
                &Entry {
                    name: clean.to_owned(),
                    dir,
                    size: item.size(),
                },
                self.job,
            )?;
            if clean == name {
                let kind = item.unix_mode().unwrap_or_default() & TYPE;
                // Some producers omit Unix type bits. Never accept a symlink, a
                // special file, a Windows reparse point or a disguised directory.
                ensure!(
                    !item.is_symlink()
                        && attributes & 0x400 == 0
                        && (dir || attributes & 0x10 == 0)
                        && (kind == 0 || kind == if dir { FOLDER } else { 0o100000 }),
                    "Unsupported ZIP link or special entry {path:?}"
                );
                ensure!(!dir && item.size() == expected_size, "ZIP member changed");
                selected = Some(i);
            }
        }
        drop(directory);
        let index = selected.context("ZIP member not found")?;
        let password = self.job.password();
        if password.is_none() && archive.by_index_data(index)?.encrypted() {
            return Err(PasswordRequired.into());
        }
        let options = zip::ZipReadOptions::new()
            .password(password.map(str::as_bytes))
            .enforce_header_consistency(true);
        let mut item = match archive.by_index_with_options(index, options) {
            Err(zip::result::ZipError::InvalidPassword) => return Err(PasswordRejected.into()),
            result => result?,
        };
        let mtime = item
            .last_modified()
            .and_then(|dt| time::PrimitiveDateTime::try_from(dt).ok())
            .map(|dt| FileTime::from_unix_time(dt.assume_utc().unix_timestamp(), 0));
        self.read_totals(1, || Some(expected_size));
        // Keep the normal staged, zone-aware write path. Read to EOF for
        // checksum and (when encrypted with AES) authentication checks.
        self.visit_entry(
            name,
            expected_size,
            false,
            (mtime, item.unix_mode()),
            false,
            |to| {
                io::copy(&mut item, to)?;
                Ok(())
            },
        )?;
        Ok(self.index.summary(packed))
    }
}
