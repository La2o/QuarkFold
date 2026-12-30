//! Recovery records (.qfr) protect the stored bytes of a file without parsing
//! or decrypting it. [`v2`] describes the format. Files of version 1 still
//! repair, but are no longer written.
//! Keep the records of an unprotected archive private: they reveal content.
//! Checksums detect damage, but cannot authenticate untrusted records.
use crate::{Format, Job, destination, stage::Stage, volumes::open_file};
use anyhow::{Context, Result, bail, ensure};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, Metadata},
    io::{BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::Ordering::Relaxed,
};

mod gf;
mod v1;
mod v2;

const HASH: usize = 32;
const CHECKING: &str = "Checking for damage";
/// The largest directory of a QFold archive. No other index is compared beyond it.
const MAX_INDEX: u64 = 128 << 20;
type Hash = [u8; HASH];

/// How much repair data to write. The archive is divided into pieces of 4 to
/// 32 KiB, and even one bad byte costs a whole piece. Archives above 512 MiB
/// have several groups of pieces, each with its own share of the repair data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Amount {
    /// 3 to 4% of the archive, but at least 21 KB. Repairs one stretch of 2.5%,
    /// or 512 separate spots in a full group.
    #[default]
    Normal,
    /// 10 to 11% of the archive, but at least 37 KB. Repairs one stretch of 9%,
    /// or 1,664 separate spots in a full group.
    Strong,
}

/// What [`check`] found out without writing anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every byte is as it was. Damaged records should be made again.
    Undamaged {
        records_damaged: bool,
    },
    /// [`repair`] can restore the archive.
    Repairable {
        /// Separate damaged stretches, including a missing or added end.
        places: usize,
        pieces: usize,
        /// Nothing rules out that the archive was changed on purpose after the
        /// records were made. False only for a ZIP, 7Z or QFold archive that
        /// fails its test and still has its length and its original index.
        unsure: bool,
    },
    TooMuch,
    /// The archive passes its test but was changed, or it is another file.
    OtherVersion,
}

/// What a comparison of an archive with its records found.
#[derive(Default)]
struct Found {
    /// Damaged or missing pieces in ascending order. Incomplete if hopeless.
    lost: Vec<u64>,
    /// Pieces of the archive that were compared, and how many of them matched.
    present: u64,
    matched: u64,
    /// The file is longer than the original.
    extra: bool,
    same_length: bool,
    hopeless: bool,
    /// Same length and same checksum as the original.
    whole: bool,
    records_damaged: bool,
}

/// What became of the repair data of a new archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepairData {
    /// Saved with this size in bytes.
    Saved(u64),
    /// The archive is complete, but has no repair data.
    Failed(String),
}

impl Job {
    /// The repair data that the last creation was asked for.
    pub fn repair_data(&self) -> Option<RepairData> {
        self.repair.lock().unwrap().clone()
    }
}

/// Where the records of an archive belong, such as `Photos.qfold.qfr`.
pub fn beside(archive: &Path) -> PathBuf {
    let mut records = archive.to_owned();
    records.as_mut_os_string().push(".qfr");
    records
}

/// The amount in the records beside an archive, if they were made for a file of
/// its length. Another file with that name is not ours to move or replace.
/// Reads only the headers.
pub fn belonging(archive: &Path) -> Result<Option<Amount>> {
    let Some((length, amount)) = header(&beside(archive))? else {
        return Ok(None);
    };
    Ok((length == archive.metadata()?.len()).then_some(amount))
}

/// Whether a file has the header of records, for whatever archive.
pub fn is_records(file: &Path) -> bool {
    matches!(header(file), Ok(Some(_)))
}

/// The length of the archive and the amount, or None for another kind of file.
fn header(records: &Path) -> Result<Option<(u64, Amount)>> {
    if !records.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Ok(None);
    }
    let mut side = open_file(records).with_context(|| records.display().to_string())?;
    if v1::matches(&mut side)? {
        let mut length = [0; 8];
        if read_at(&mut side, 8, &mut length).is_err() {
            return Ok(None);
        }
        Ok(Some((u64::from_le_bytes(length), Amount::Normal)))
    } else {
        let layout = v2::Layout::read(&mut side, &Job::default());
        Ok(layout.ok().map(|layout| (layout.length, layout.amount)))
    }
}

/// Finished records that have no name yet, so that a caller can publish an
/// archive and its records together. Dropping them leaves nothing behind.
#[must_use]
pub struct Records {
    stage: Stage,
    path: PathBuf,
    size: u64,
}

impl Records {
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Never replaces an existing file.
    pub fn publish(self) -> Result<()> {
        self.stage
            .publish(&self.path)
            .with_context(|| format!("Cannot save {}", self.path.display()))?;
        // Until someone looks at the file itself, Windows lists it with the size
        // it had when it got its name, which is mostly 0.
        let _ = self.path.metadata();
        Ok(())
    }
}

/// Write a separate file of records without changing the original.
pub fn create(archive: &Path, records: &Path, job: &Job) -> Result<()> {
    create_with(archive, records, Amount::Normal, job)
}

pub fn create_with(archive: &Path, records: &Path, amount: Amount, job: &Job) -> Result<()> {
    job.check()?;
    destination(records)?;
    let mut input = open_file(archive)?;
    let initial = input.metadata()?;
    let made = create_from(&mut input, records, amount, job)
        .with_context(|| format!("Reading {}", archive.display()))?;
    unchanged(&input, &initial)?;
    job.check()?;
    made.publish()
}

/// Make records from an open file, which can still be without a name. Moves
/// the position of `file`. The caller must keep others from writing to it.
pub fn create_from(file: &mut File, records: &Path, amount: Amount, job: &Job) -> Result<Records> {
    job.check()?;
    let path = destination(records)?;
    let layout = v2::Layout::new(file.metadata()?.len(), amount, job)?;
    let mut stage = Stage::new(path.parent().unwrap())?;
    let out = stage.file_mut();
    with_workers(job, || v2::write(file, out, &layout, job))?;
    let size = out.metadata()?.len();
    Ok(Records { stage, path, size })
}

/// Compare an archive with its records. Only reads. Set the password of a
/// protected archive in the job to recognize one that was changed on purpose.
pub fn check(archive: &Path, records: &Path, job: &Job) -> Result<Verdict> {
    Ok(examine(archive, records, job)?.verdict)
}

/// Write a repaired copy and return the number of repaired pieces. Fails
/// without writing if there is nothing to repair or too much is damaged.
pub fn repair(archive: &Path, records: &Path, output: &Path, job: &Job) -> Result<usize> {
    match repair_copy(archive, records, output, job)? {
        Verdict::Repairable { pieces, .. } => Ok(pieces),
        verdict => bail!("{verdict}"),
    }
}

/// Like [`repair`], but return what [`check`] found. A copy was written if and
/// only if that is [`Verdict::Repairable`].
pub fn repair_copy(archive: &Path, records: &Path, output: &Path, job: &Job) -> Result<Verdict> {
    job.check()?;
    let output = destination(output)?;
    let mut open = examine(archive, records, job)?;
    if !matches!(open.verdict, Verdict::Repairable { .. }) {
        return Ok(open.verdict);
    }
    let mut stage = Stage::new(output.parent().unwrap())?;
    let out = stage.file_mut();
    let (input, side) = (&mut open.input, &mut open.side);
    with_workers(job, || match &open.layout {
        Some(layout) => v2::rebuild(input, side, layout, &open.found.lost, out, job),
        None => {
            let write = |_, data: &[u8]| Ok(out.write_all(data)?);
            let found = v1::run(input, side, "Verifying and repairing", write, job)?;
            ensure!(!found.hopeless, "Input changed during recovery operation");
            Ok(())
        }
    })
    .with_context(|| format!("Cannot repair {}", archive.display()))?;
    unchanged(&open.input, &open.initial)?;
    unchanged(&open.side, &open.side_initial)?;
    job.check()?;
    stage
        .publish(&output)
        .with_context(|| format!("Cannot save {}", output.display()))?;
    Ok(open.verdict)
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Undamaged { .. } => {
                f.write_str("The archive is not damaged. There is nothing to repair.")
            }
            Self::Repairable { places: 1, .. } => {
                f.write_str("The archive is damaged in 1 place. It can be repaired.")
            }
            Self::Repairable { places, .. } => write!(
                f,
                "The archive is damaged in {places} places. All can be repaired."
            ),
            Self::TooMuch => {
                f.write_str("Too much is damaged. These recovery records cannot repair it.")
            }
            Self::OtherVersion => {
                f.write_str("These recovery records belong to another version of the archive")
            }
        }
    }
}

struct Examined {
    input: File,
    side: File,
    initial: Metadata,
    side_initial: Metadata,
    /// None for version 1.
    layout: Option<v2::Layout>,
    found: Found,
    verdict: Verdict,
}

fn examine(archive: &Path, records: &Path, job: &Job) -> Result<Examined> {
    job.check()?;
    let mut input = open_file(archive)?;
    let mut side = open_file(records)?;
    let initial = input.metadata()?;
    let side_initial = side.metadata()?;
    let layout = if v1::matches(&mut side)? {
        None
    } else {
        let layout = v2::Layout::read(&mut side, job);
        Some(layout.with_context(|| format!("Reading {}", records.display()))?)
    };
    let found = with_workers(job, || match &layout {
        Some(layout) => v2::scan(&mut input, &mut side, layout, job),
        None => v1::run(&mut input, &mut side, CHECKING, |_, _| Ok(()), job),
    })
    .with_context(|| format!("Comparing {}", archive.display()))?;
    let same_index = |format| {
        with_workers(job, || {
            same_index(format, &mut input, &mut side, layout.as_ref(), &found, job)
        })
        .with_context(|| format!("Comparing {}", archive.display()))
    };
    let verdict = judge(&found, archive, same_index, job)?;
    unchanged(&input, &initial)?;
    unchanged(&side, &side_initial)?;
    Ok(Examined {
        input,
        side,
        initial,
        side_initial,
        layout,
        found,
        verdict,
    })
}

fn judge(
    found: &Found,
    archive: &Path,
    same_index: impl FnOnce(Format) -> Result<bool>,
    job: &Job,
) -> Result<Verdict> {
    if found.whole {
        return Ok(Verdict::Undamaged {
            records_damaged: found.records_damaged,
        });
    }
    let passed = crate::test(archive, job).is_ok();
    job.check()?;
    if found.hopeless {
        // Damage leaves something in place. A protected archive that was
        // changed without its password at hand shows only here.
        return Ok(if passed || found.matched * 10 < found.present {
            Verdict::OtherVersion
        } else {
            Verdict::TooMuch
        });
    }
    // Old records would silently bring back the archive from before an edit.
    // A failed test does not rule that out, because an edited archive can be
    // damaged as well. But every edit changes the index.
    let unsure = match Format::detect(archive) {
        Ok(format) if !passed || has_checksums(archive) => {
            let certain = matches!(format, Format::Zip | Format::Seven | Format::Qf);
            let same = found.same_length && (passed || certain) && same_index(format)?;
            let only_added = found.extra && found.lost.is_empty();
            if passed && !same && !only_added {
                return Ok(Verdict::OtherVersion);
            }
            passed || !same || !certain
        }
        _ => true,
    };
    let gaps = found.lost.windows(2).filter(|w| w[0] + 1 != w[1]).count();
    let end = usize::from(found.extra);
    Ok(Verdict::Repairable {
        places: gaps + usize::from(!found.lost.is_empty()) + end,
        pieces: found.lost.len() + end,
        unsure,
    })
}

/// Whether the index is the original one, byte for byte. A lost piece can hold
/// both the index and damaged content, so this restores it in memory.
fn same_index(
    format: Format,
    input: &mut File,
    side: &mut File,
    layout: Option<&v2::Layout>,
    found: &Found,
    job: &Job,
) -> Result<bool> {
    let Some((start, index)) = read_index(format, input) else {
        return Ok(false);
    };
    let range = start..start + index.len() as u64;
    let mut same = true;
    let compare = |at: u64, original: &[u8]| {
        let from = at.max(range.start);
        let to = (at + original.len() as u64).min(range.end);
        if from < to {
            let part = |start| (from - start) as usize..(to - start) as usize;
            same &= original[part(at)] == index[part(range.start)];
        }
        Ok(())
    };
    match layout {
        Some(layout) => v2::originals(input, side, layout, &found.lost, &range, compare, job)?,
        None => drop(v1::run(input, side, CHECKING, compare, job)?),
    }
    Ok(same)
}

/// Position and bytes of the part that names or covers all content with
/// checksums. None if it is damaged or the format has none.
fn read_index(format: Format, file: &mut File) -> Option<(u64, Vec<u8>)> {
    let size = file.metadata().ok()?.len();
    let range = match format {
        // Up to the end, so that the same bytes lead to the same directory.
        Format::Zip => {
            let archive = zip::ZipArchive::new(BufReader::new(&*file)).ok()?;
            archive.central_directory_start()..size
        }
        // The start has the checksum of the header at the end.
        Format::Seven => 0..32,
        // The checksum of the directory, or of all content before version 5.
        Format::Qf => size.checked_sub(56)?..size,
        // Checksum of the content and what follows it. An archive of several
        // streams or blocks has more of them, so this alone is not certain.
        Format::Gzip | Format::Zstd | Format::Lz4 | Format::Bzip2 | Format::Xz | Format::Lzip => {
            size.saturating_sub(64)..size
        }
        _ => return None,
    };
    let length = range.end.checked_sub(range.start)?;
    if length > MAX_INDEX {
        return None;
    }
    let mut index = vec![0; length as usize];
    read_at(file, range.start, &mut index).ok()?;
    Some((range.start, index))
}

/// Whether a passed test proves that no content byte is damaged.
fn has_checksums(archive: &Path) -> bool {
    match Format::detect(archive) {
        Ok(Format::Tar | Format::Brotli | Format::Lzma) | Err(_) => false,
        // Optional in both. The same bit of the same byte tells.
        Ok(Format::Zstd | Format::Lz4) => {
            let mut start = [0; 5];
            let read = File::open(archive).and_then(|mut f| f.read_exact(&mut start));
            read.is_ok() && start[4] & 4 != 0
        }
        Ok(_) => true,
    }
}

fn with_workers<T: Send>(job: &Job, f: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(job.options.threads.clamp(1, 8))
        .build()?
        .install(f)
}

fn begin(job: &Job, phase: &'static str, bytes: u64) {
    job.done.store(0, Relaxed);
    job.total.store(bytes, Relaxed);
    job.phase(phase, 1);
}

trait Source: Read + Seek + Send {}
impl<T: Read + Seek + Send> Source for T {}

fn read_at(file: &mut impl Source, start: u64, data: &mut [u8]) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(data)
}

/// Read neighboring pieces. A drive reports one bad sector as an error for the
/// whole request, so ask again for each piece and return the unreadable ones.
fn read_pieces(
    file: &mut impl Source,
    start: u64,
    data: &mut [u8],
    piece: usize,
    job: &Job,
) -> Result<Vec<usize>> {
    let mut bad = Vec::new();
    job.check()?;
    if read_at(file, start, data).is_err() {
        for (i, part) in data.chunks_mut(piece).enumerate() {
            job.check()?;
            if read_at(file, start + (i * piece) as u64, part).is_err() {
                bad.push(i);
            }
        }
    }
    job.done.fetch_add(data.len() as u64, Relaxed);
    Ok(bad)
}

fn digests(data: &[u8], piece: usize) -> Vec<Hash> {
    data.par_chunks(piece)
        .map(|piece| Sha256::digest(piece).into())
        .collect()
}

fn unchanged(file: &File, initial: &Metadata) -> Result<()> {
    let current = file.metadata()?;
    ensure!(
        initial.len() == current.len() && initial.modified()? == current.modified()?,
        "Input changed during recovery operation"
    );
    Ok(())
}
