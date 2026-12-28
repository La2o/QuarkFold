//! Persistent cache of independent v6 frames. A key is only a lookup hint.
//! Every hit must decode to the exact bytes read from the current inputs.
use crate::{Job, destination, volumes};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

pub(crate) struct Cache {
    pub(crate) path: PathBuf,
    reused: AtomicU64,
}

impl Job {
    /// Retain unencrypted, independently coded frames between attempts.
    /// Callers should use a private folder and remove it when no longer needed.
    pub fn use_checkpoints(&mut self, path: &Path) -> anyhow::Result<()> {
        let path = if path.try_exists()? {
            anyhow::ensure!(
                path.symlink_metadata()?.is_dir(),
                "Expected a checkpoint directory"
            );
            path.canonicalize()?
        } else {
            destination(path)?
        };
        self.checkpoint = Some(Arc::new(Cache {
            path,
            reused: AtomicU64::new(0),
        }));
        Ok(())
    }

    /// Configured cache location, for starting a fresh attempt with new counters.
    pub fn checkpoint_path(&self) -> Option<&Path> {
        self.checkpoint.as_ref().map(|cache| cache.path.as_path())
    }

    pub fn reused_bytes(&self) -> u64 {
        self.checkpoint
            .as_ref()
            .map_or(0, |c| c.reused.load(Relaxed))
    }
}

impl Cache {
    pub(crate) fn prepare(&self) -> io::Result<()> {
        let builder = &mut fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&self.path) {
            Err(e)
                if e.kind() == io::ErrorKind::AlreadyExists
                    && self.path.symlink_metadata()?.is_dir() => {}
            result => result?,
        }
        self.reused.store(0, Relaxed);
        Ok(())
    }

    pub(super) fn key(&self, raw: &[u8], level: i32, restore_overhead: u8) -> PathBuf {
        let hash = Sha256::digest(raw);
        use std::fmt::Write;
        let mut name = format!("v6-{level}-");
        if matches!(level, 3..=5 | 12) {
            name.push_str("search6-");
        }
        // Older Small records did not compare the Balanced payload, or missed
        // some byte groupings.
        if level == 12 {
            name.push_str("dual2-");
        }
        if restore_overhead != 0 {
            write!(name, "restore{restore_overhead}-").unwrap();
        }
        for byte in hash {
            write!(name, "{byte:02x}").unwrap();
        }
        name.push_str(".qfc");
        self.path.join(name)
    }

    pub(super) fn lookup(&self, path: &Path, raw: &[u8]) -> io::Result<Option<(u8, Vec<u8>)>> {
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
            Ok(meta) if !meta.is_file() => return Err(io::Error::other("Invalid checkpoint path")),
            Ok(_) => {}
        }
        let mut file = volumes::open_file(path).map_err(io::Error::other)?;
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take(raw.len() as u64 + 1)
            .read_to_end(&mut bytes)?;
        let Some(kind) = bytes.pop() else {
            return Ok(None);
        };
        if super::decoder::decode_cached(kind, &bytes, raw.len(), crc32fast::hash(raw))
            .is_ok_and(|decoded| decoded == raw)
        {
            self.reused.fetch_add(raw.len() as u64, Relaxed);
            return Ok(Some((kind, bytes)));
        }
        // Treat a stale, damaged or truncated record as a cache miss.
        Ok(None)
    }

    pub(super) fn save(&self, path: &Path, kind: u8, payload: &[u8]) -> io::Result<()> {
        let mut stage = crate::stage::Stage::new(&self.path)?;
        stage.file_mut().write_all(payload)?;
        stage.file_mut().write_all(&[kind])?;
        // Other workers may have finished an identical frame first. Never
        // overwrite an existing file, even a corrupt or unrecognized one.
        match stage.publish(path) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(e) => Err(e),
        }
    }
}
