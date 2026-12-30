use super::*;
use ::cabinet::Cabinet;
use io::{Seek, SeekFrom};

// Solid folders can require decoding preceding blocks before a member
// produces any output. Keep cancellation responsive during that work too.
struct Input<'a>(BufReader<File>, &'a Job);

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.1.check()?;
        self.0.read(buf)
    }
}

impl Seek for Input<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }

    fn stream_position(&mut self) -> io::Result<u64> {
        self.0.stream_position()
    }
}

impl Scan<'_> {
    pub(super) fn cabinet(&mut self, file: File) -> Result<()> {
        // Use the supplied stream only. Never follow neighbor names in a CAB set.
        let mut cab = Cabinet::new(Input(BufReader::new(file), self.job))?;
        let entries = cab.entries();
        ensure!(
            entries.len() <= self.job.options.max_entries
                && entries.iter().map(|e| u64::from(e.size)).sum::<u64>()
                    <= self.job.options.max_bytes,
            "CAB archive exceeds limits"
        );
        self.read_totals(entries.len(), || {
            let chosen = |e: &&::cabinet::Entry| self.wants(&e.name.replace('\\', "/"));
            let chosen = entries.iter().filter(chosen);
            Some(chosen.map(|e| u64::from(e.size)).sum())
        });
        // The decoder goes on from one member to the next. Read in the order
        // of the folders, also when the directory has another one. An error
        // then names the first damaged file in the folders.
        let order = if self.listing {
            (0..entries.len()).collect()
        } else {
            cab.decoding_order()
        };
        for i in order {
            let entry = &cab.entries()[i];
            let name = entry.name.replace('\\', "/");
            let modified = zip::DateTime::try_from_msdos(entry.dos_date, entry.dos_time)
                .ok()
                .and_then(|dt| time::PrimitiveDateTime::try_from(dt).ok())
                .map(|dt| FileTime::from_unix_time(dt.assume_utc().unix_timestamp(), 0));
            // CAB files hold no folders, but some writers mark an empty file.
            let dir = entry.size == 0 && entry.attributes & 0x10 != 0;
            self.note_attributes(entry.attributes.into());
            self.visit(&name, u64::from(entry.size), dir, modified, |to| {
                io::copy(&mut cab.read_file(&name)?, to)?;
                Ok(())
            })?;
            self.go_on(&name, visit::RESTARTS)?;
        }
        Ok(())
    }
}
