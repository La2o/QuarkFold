//! Lab-only bridge to the engine's existing archive policies and age envelope.
use super::{Entry, Index, Job, protection};
use anyhow::{Result, ensure};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek, Write},
    path::Path,
};

#[derive(Default)]
pub struct Names(Index);
impl Names {
    pub fn register(&mut self, entry: &Entry, job: &Job) -> Result<()> {
        self.0.register(entry, job)
    }
}

pub fn write(
    file: &mut File,
    job: &Job,
    emit: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    job.check()?;
    if job.has_password() {
        let mut encrypted = protection::writer(file, job)?;
        emit(&mut encrypted)?;
        encrypted.finish()?;
    } else {
        emit(file)?;
    }
    job.check()?;
    Ok(())
}

pub fn open(path: &Path, job: &Job) -> Result<(impl Read + Seek, impl Fn(&Path) -> Result<File>)> {
    job.check()?;
    #[cfg(windows)]
    let (file, create) = super::read::lab_marked_archive(path)?;
    #[cfg(not(windows))]
    let (file, create) = (File::open(path)?, |p: &Path| -> Result<File> {
        Ok(File::create_new(p)?)
    });
    ensure!(file.metadata()?.is_file(), "Expected a regular bundle");
    let mut buf = BufReader::new(file);
    ensure!(
        buf.fill_buf()?.starts_with(b"age-encryption.org/v1\n") == job.has_password(),
        "Incorrect protection mode"
    );
    Ok((protection::reader(buf, job)?, create))
}

pub fn check(job: &Job) -> Result<()> {
    job.check()?;
    Ok(())
}
