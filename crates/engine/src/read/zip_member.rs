use super::*;

impl Scan<'_> {
    pub(super) fn zip_member(
        &mut self,
        file: File,
        name: &str,
        expected_size: u64,
    ) -> Result<Summary> {
        let packed = file.metadata()?.len();
        let mut archive = zip::ZipArchive::new(BufReader::with_capacity(128 << 10, file))?;
        ensure!(
            archive.len() <= self.job.options.max_entries,
            "Too many entries"
        );
        // The ZIP reader indexes by raw name and can collapse identical keys.
        // Index also rejects aliases after path normalization, NFC and case folding.
        ensure!(!archive.has_duplicate_names(), "Duplicate ZIP member names");
        let mut directory = Index::default();
        let mut selected = None;
        for i in 0..archive.len() {
            self.job.check()?;
            let item = archive.by_index_data(i)?;
            let path = item.name()?;
            ensure!(!path.starts_with('/'), "Absolute path in archive");
            let dir = item.is_dir();
            let kind = item.unix_mode().unwrap_or_default() & 0o170000;
            // Some producers omit Unix type bits. Never accept a symlink, a
            // special file, a Windows reparse point or a disguised directory.
            ensure!(
                !item.is_symlink()
                    && item.external_attributes() & 0x400 == 0
                    && (dir || item.external_attributes() & 0x10 == 0)
                    && (kind == 0 || kind == if dir { 0o040000 } else { 0o100000 }),
                "Unsupported ZIP link or special entry {path:?}"
            );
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
