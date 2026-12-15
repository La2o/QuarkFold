//! Publish exactly one completed file without replacing any existing path.
//! The OS reclaims an abandoned stage even on process termination where
//! supported. Never scan for temp names or remove another job's files.
use std::{fs::File, io, path::Path};
use tempfile::NamedTempFile;

pub(crate) enum Stage {
    Named(NamedTempFile),
    #[cfg(windows)]
    AutoDelete(NamedTempFile),
    #[cfg(target_os = "linux")]
    Anonymous(File),
}

impl Stage {
    pub(crate) fn new(dir: &Path) -> io::Result<Self> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const DELETE_ON_CLOSE: u32 = 0x0400_0000;
            // Deny rename, removal and other writers until the hard link
            // has been created. The handle owns cleanup of the first name.
            let stage = tempfile::Builder::new()
                .prefix(".qfold-")
                .disable_cleanup(true)
                .make_in(dir, |path| {
                    File::options()
                        .read(true)
                        .write(true)
                        .create_new(true)
                        .share_mode(1)
                        .custom_flags(DELETE_ON_CLOSE)
                        .open(path)
                });
            if let Ok(file) = stage {
                return Ok(Self::AutoDelete(file));
            }
        }
        #[cfg(target_os = "linux")]
        {
            use rustix::fs::{Mode, OFlags, open};
            // O_EXCL would disallow publishing this unnamed inode.
            if let Ok(fd) = open(
                dir,
                OFlags::TMPFILE | OFlags::RDWR | OFlags::CLOEXEC,
                Mode::RUSR | Mode::WUSR,
            ) {
                return Ok(Self::Anonymous(fd.into()));
            }
        }
        NamedTempFile::new_in(dir).map(Self::Named)
    }

    pub(crate) fn file_mut(&mut self) -> &mut File {
        match self {
            Self::Named(file) => file.as_file_mut(),
            #[cfg(windows)]
            Self::AutoDelete(file) => file.as_file_mut(),
            #[cfg(target_os = "linux")]
            Self::Anonymous(file) => file,
        }
    }

    pub(crate) fn edit_path(&self) -> io::Result<&Path> {
        match self {
            Self::Named(file) => Ok(file.path()),
            #[cfg(any(windows, target_os = "linux"))]
            _ => Err(io::Error::other("Edit verification requires a named file")),
        }
    }

    pub(crate) fn publish(self, dest: &Path) -> io::Result<()> {
        match self {
            Self::Named(file) => file.persist_noclobber(dest).map(drop).map_err(|e| e.error),
            #[cfg(windows)]
            Self::AutoDelete(mut file) => {
                let result = std::fs::hard_link(file.path(), dest);
                publish_or_copy(result, file.as_file_mut(), dest)
            }
            #[cfg(target_os = "linux")]
            Self::Anonymous(mut file) => {
                use rustix::fs::{AtFlags, CWD, linkat};
                use std::os::fd::AsRawFd;
                let src = format!("/proc/self/fd/{}", file.as_raw_fd());
                let result = linkat(CWD, src, CWD, dest, AtFlags::SYMLINK_FOLLOW);
                publish_or_copy(result.map_err(Into::into), &mut file, dest)
            }
        }
    }
}

// Some filesystems have no hard links and restricted Linux hosts may lack
// /proc. Never copy directly into the destination or overwrite existing data.
#[cfg(any(windows, target_os = "linux"))]
fn publish_or_copy(result: io::Result<()>, file: &mut File, dest: &Path) -> io::Result<()> {
    use io::Seek;
    match result {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(error),
        Err(_) => {}
    }
    let mut named = NamedTempFile::new_in(
        dest.parent()
            .ok_or_else(|| io::Error::other("Missing archive folder"))?,
    )?;
    file.rewind()?;
    let count = io::copy(file, named.as_file_mut())?;
    if count != file.metadata()?.len() {
        return Err(io::Error::other("Incomplete staged file"));
    }
    named.persist_noclobber(dest).map(drop).map_err(|e| e.error)
}
