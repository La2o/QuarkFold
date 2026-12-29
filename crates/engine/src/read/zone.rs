//! Carry Windows download warnings across extraction. Only the source
//! archive's fixed stream can supply a zone. Never replay URLs, arbitrary
//! fields, stream names or data provided by archive entries.
use anyhow::{Context, Result};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const MAX_MARK: u64 = 16 << 10;
const SHARE_READ: u32 = 1;
const INTERNET: &[u8] = b"[ZoneTransfer]\r\nZoneId=3\r\n";
const RESTRICTED: &[u8] = b"[ZoneTransfer]\r\nZoneId=4\r\n";

fn stream(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(":Zone.Identifier");
    name.into()
}

/// The later, the stricter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Origin {
    Local,
    Internet,
    Restricted,
}

impl Origin {
    pub(super) fn open_archive(&mut self, path: &Path) -> Result<File> {
        // Keep the source open without delete sharing while reading its
        // named stream and decoding the archive.
        let file = File::options()
            .read(true)
            .share_mode(SHARE_READ)
            .open(path)?;
        *self = Self::read(path).context("Could not read the archive's Windows download mark")?;
        Ok(file)
    }

    fn read(path: &Path) -> io::Result<Self> {
        let mark = match File::options()
            .read(true)
            .share_mode(SHARE_READ)
            .open(stream(path))
        {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::Local),
            // Filesystems without named streams may reject the stream name.
            Err(e) if matches!(e.raw_os_error(), Some(1 | 50 | 123)) => return Ok(Self::Local),
            Err(e) => return Err(e),
        };
        let mut bytes = Vec::new();
        mark.take(MAX_MARK + 1).read_to_end(&mut bytes)?;
        Ok(Self::parse(&bytes))
    }

    fn parse(bytes: &[u8]) -> Self {
        // A present but oversized, ambiguous or unrecognized mark must
        // never silently turn a download into an unmarked local file.
        if bytes.len() as u64 > MAX_MARK {
            return Self::Restricted;
        }
        let text = if let Some(bytes) = bytes.strip_prefix(&[0xff, 0xfe]) {
            let (units, tail) = bytes.as_chunks::<2>();
            if !tail.is_empty() {
                return Self::Restricted;
            }
            let words: Vec<_> = units.iter().copied().map(u16::from_le_bytes).collect();
            String::from_utf16_lossy(&words)
        } else {
            String::from_utf8_lossy(bytes).into_owned()
        };
        let mut transfer = false;
        let mut zone = None;
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.starts_with('[') {
                transfer = line.eq_ignore_ascii_case("[ZoneTransfer]");
            } else if transfer
                && let Some((key, value)) = line.split_once('=')
                && key.trim().eq_ignore_ascii_case("ZoneId")
            {
                if zone.is_some() {
                    return Self::Restricted;
                }
                zone = Some(match value.trim() {
                    "0" | "1" | "2" => Self::Local,
                    "3" => Self::Internet,
                    _ => Self::Restricted,
                });
            }
        }
        zone.unwrap_or(Self::Restricted)
    }

    pub(super) fn create(self, path: &Path) -> Result<File> {
        self.create_output(path, false)
    }

    // Indexed archives contain ordinary files and directories only. Most
    // parents already exist, even when the previous entry was in a sibling.
    pub(super) fn create_indexed(self, path: &Path) -> Result<File> {
        self.create_output(path, true)
    }

    fn create_output(self, path: &Path, implicit_parents: bool) -> Result<File> {
        let mut options = File::options();
        options.create_new(true).write(true);
        if self != Self::Local {
            options.share_mode(SHARE_READ);
        }
        // Retry only the primary file open. Never retry a failed warning
        // stream operation or replace an existing staged file.
        let file = match options.open(path) {
            Err(e) if implicit_parents && e.kind() == io::ErrorKind::NotFound => {
                let Some(parent) = path.parent() else {
                    return Err(e.into());
                };
                std::fs::create_dir_all(parent)?;
                options.open(path)?
            }
            result => result?,
        };
        // Attach the warning before writing the first byte, including on
        // empty files. A failed mark aborts the entire staged extraction.
        self.attach(path)?;
        Ok(file)
    }

    /// Mark a new file that has no mark yet.
    pub(super) fn attach(self, path: &Path) -> Result<()> {
        let mark = match self {
            Self::Local => return Ok(()),
            Self::Internet => INTERNET,
            Self::Restricted => RESTRICTED,
        };
        File::create_new(stream(path))
            .and_then(|mut f| f.write_all(mark))
            .context("Cannot preserve the Windows download mark. Choose an NTFS destination")
    }
}

/// Give a new archive the download warning of the one that it replaces.
pub(crate) fn copy_mark(from: &Path, to: &Path) -> Result<()> {
    Origin::read(from)
        .context("Could not read the archive's Windows download mark")?
        .attach(to)
}

#[cfg(test)]
mod tests;
