use super::*;
use io::{BufReader, BufWriter, Cursor, Seek, SeekFrom};
use rayon::prelude::*;
use zip::{ZipArchive, ZipWriter, write::FileOptions};

mod auto;
mod dedup;
mod sections;
pub use auto::{Recommendation, recommend};

struct Source {
    path: PathBuf,
    entry: Entry,
    // Reuse the scan's metadata for TAR headers, avoiding a second filesystem
    // query for every item. We still recheck every source file before commit.
    metadata: fs::Metadata,
}

fn validate_type(meta: &fs::Metadata) -> Result<()> {
    ensure!(
        meta.is_file() || meta.is_dir(),
        "Unsupported link or special file"
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "Reparse points are unsupported"
        );
    }

    Ok(())
}

fn collect(inputs: &[PathBuf], output: Option<&Path>, job: &Job) -> Result<(Vec<Source>, Index)> {
    job.check()?;
    let mut index = Index::default();
    let mut sources = Vec::new();
    for input in inputs {
        let initial = input.symlink_metadata()?;
        ensure!(!initial.is_symlink(), "Cannot archive symbolic links");
        let root = input
            .canonicalize()
            .with_context(|| input.display().to_string())?;
        ensure!(
            !output.is_some_and(|path| path.starts_with(&root)),
            "Choose an output outside the input folder"
        );
        let parent = root
            .parent()
            .context("Choose a file or folder below the drive root")?;
        if initial.is_file() {
            validate_type(&initial)?;
            let name = root
                .file_name()
                .and_then(|n| n.to_str())
                .context("Filename is not UTF-8")?
                .to_owned();
            let entry = Entry {
                name,
                dir: false,
                size: initial.len(),
            };
            index.register(&entry, job)?;
            job.item(sources.len(), &entry.name);
            sources.push(Source {
                path: root,
                entry,
                metadata: initial,
            });
            continue;
        }
        for item in walkdir::WalkDir::new(&root)
            .follow_links(false)
            .sort_by_file_name()
        {
            let item = item?;
            let meta = item.metadata()?;
            validate_type(&meta)?;
            let path = item.into_path();
            let name = path
                .strip_prefix(parent)?
                .to_str()
                .context("Filename is not UTF-8")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let dir = meta.is_dir();
            let entry = Entry {
                name,
                dir,
                size: if dir { 0 } else { meta.len() },
            };
            index.register(&entry, job)?;
            job.item(sources.len(), &entry.name);
            sources.push(Source {
                path,
                entry,
                metadata: meta,
            });
        }
    }
    ensure!(!sources.is_empty(), "Choose at least one input");
    Ok((sources, index))
}

pub fn create(output: &Path, inputs: &[PathBuf], job: &Job) -> Result<Summary> {
    let format = Format::detect(output)?;
    ensure!(
        !(job.options.deduplicate || job.options.deep_deduplicate) || format == Qf,
        "Deduplication requires a .qfold archive"
    );
    ensure!(
        !job.has_password() || format.supports_password(),
        "Password protection requires ZIP, 7Z or QFold"
    );
    ensure!(format != Rar, "RAR is read-only");
    ensure!(
        (1..=64).contains(&job.options.threads),
        "Threads must be between 1 and 64"
    );
    let output = destination(output)?;
    job.begin("Scanning", format);
    let (sources, index) = collect(inputs, Some(&output), job)?;
    job.phase("Archiving", sources.len());
    job.total.store(index.bytes, Relaxed);
    job.done.store(0, Relaxed);
    let parent = output.parent().unwrap();
    let stage = if format == Qf
        && !job.has_password()
        && let [s] = sources.as_slice()
        && !s.entry.dir
        && s.entry.size <= qf::COMPACT_LIMIT
        && s.entry.name.len() <= 100
    {
        job.item(0, &s.entry.name);
        compact_archive(s, parent, job)?
    } else {
        let mut stage = tempfile::NamedTempFile::new_in(parent)?;
        let mut file = BufWriter::with_capacity(256 << 10, stage.as_file_mut());
        match format {
            Zip => write_zip(&mut file, &sources, job)?,
            Seven => {
                use sevenz_rust2::{EncoderMethod, encoder_options::AesEncoderOptions};

                let mut archive = sevenz_rust2::ArchiveWriter::new(&mut file)?;
                // Use 7-Zip's work factor and one random salt per archive. Give
                // each encrypted stream a fresh IV, including the header.
                let header = job.password().map(|password| {
                    let mut aes = AesEncoderOptions::new(password.into());
                    aes.num_cycles_power = 19;
                    aes
                });
                for (i, s) in sources.iter().enumerate() {
                    job.check()?;
                    job.item(i, &s.entry.name);
                    let entry =
                        sevenz_rust2::ArchiveEntry::from_path(&s.path, s.entry.name.clone());
                    let data = if s.entry.dir {
                        None
                    } else {
                        if let Some(header) = &header {
                            let mut aes = AesEncoderOptions::new(header.password.clone());
                            aes.salt = header.salt;
                            aes.num_cycles_power = header.num_cycles_power;
                            archive
                                .set_content_methods(vec![aes.into(), EncoderMethod::LZMA2.into()]);
                        }
                        Some(Tracked(File::open(&s.path)?, job))
                    };
                    archive.push_archive_entry(entry, data)?;
                }
                job.phase("Writing archive", sources.len());
                if let Some(header) = header {
                    archive.set_content_methods(vec![header.into(), EncoderMethod::LZMA2.into()]);
                    archive.set_encrypt_header(true);
                }
                archive.finish()?;
            }
            Qf if job.has_password() => {
                let mut encrypted = protection::writer(&mut file, job)?;
                write_tar(&mut encrypted, &sources, format, job)?;
                encrypted.finish()?;
            }
            _ => write_tar(&mut file, &sources, format, job)?,
        }
        file.flush()?;
        drop(file);
        stage
    };
    job.phase("Checking source files", sources.len());
    for (i, s) in sources.iter().enumerate() {
        job.check()?;
        job.item(i, &s.entry.name);
        if !s.entry.dir {
            let meta = s.path.symlink_metadata()?;
            ensure!(
                meta.is_file()
                    && meta.len() == s.entry.size
                    && meta.modified()? == s.metadata.modified()?,
                "Source changed during compression: {}",
                s.entry.name
            );
        }
    }
    job.phase("Saving archive", sources.len());
    job.check()?;
    let summary = index.summary(stage.as_file().metadata()?.len());
    stage.persist_noclobber(output)?;
    Ok(summary)
}

// A regular file with a short name needs exactly one GNU header, its
// 512-byte-aligned payload and two zero records. Long names continue through
// tar::Builder so the GNU extended name records are preserved.
fn compact_archive(s: &Source, parent: &Path, job: &Job) -> Result<tempfile::NamedTempFile> {
    let pack = || -> Result<Vec<u8>> {
        let mut file = File::open(&s.path)?;
        let mut header = tar::Header::new_gnu();
        header.set_metadata(&s.metadata);
        header.set_size(s.entry.size);
        header.set_path(&s.entry.name)?;
        header.set_cksum();
        let n = s.entry.size as usize;
        let length = 512 + n.next_multiple_of(512) + 1024;
        let mut raw = Vec::with_capacity(length);
        raw.extend_from_slice(header.as_bytes());
        job.check()?;
        let count = Read::by_ref(&mut file)
            .take(s.entry.size + 1)
            .read_to_end(&mut raw)?;
        ensure!(count == n, "Source changed during compression");
        job.done.store(s.entry.size, Relaxed);
        raw.resize(length, 0);
        let mut encoded = Vec::with_capacity(length + 34);
        let level = job.options.preset.level(1, 3, 12) as i32;
        qf::single(&mut encoded, level, s.entry.size, raw)?;
        Ok(encoded)
    };
    let stage = || tempfile::NamedTempFile::new_in(parent);
    // Hide temporary file creation behind the read and compression. For a
    // very short file the thread startup costs more than the work it hides.
    let (mut output, packed) = if job.options.threads > 1 && s.entry.size >= 4 << 10 {
        std::thread::scope(|scope| -> Result<_> {
            let Ok(task) = std::thread::Builder::new().spawn_scoped(scope, stage) else {
                return Ok((stage()?, pack()?));
            };
            let data = pack()?;
            Ok((
                task.join()
                    .map_err(|_| anyhow::anyhow!("Staging worker stopped"))??,
                data,
            ))
        })?
    } else {
        (stage()?, pack()?)
    };
    job.check()?;
    output.write_all(&packed)?;
    Ok(output)
}

fn zip_entry<W: Write + Seek>(zip: &mut ZipWriter<W>, s: &Source, job: &Job) -> Result<()> {
    job.check()?;
    let date = time::OffsetDateTime::from(s.metadata.modified()?);
    let mut opts = FileOptions::<()>::default().large_file(s.entry.size >= 0xffff_0000);
    if let Ok(date) = zip::DateTime::from_date_and_time(
        date.year() as u16,
        date.month() as u8,
        date.day(),
        date.hour(),
        date.minute(),
        date.second(),
    ) {
        opts = opts.last_modified_time(date);
    }
    if s.entry.dir {
        zip.add_directory(&s.entry.name, opts)?;
        return Ok(());
    }
    let mut input = File::open(&s.path)?;
    // Trial-compress beginning, middle and end to avoid wasting CPU on media or random data.
    let store = if s.entry.size >= 65536 {
        let mut sample = [0u8; 24576];
        for (part, pos) in sample
            .chunks_mut(8192)
            .zip([0, s.entry.size / 2, s.entry.size - 8192])
        {
            input.seek(SeekFrom::Start(pos))?;
            input.read_exact(part)?;
        }
        input.rewind()?;
        let mut trial = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        trial.write_all(&sample)?;
        trial.finish()?.len() >= sample.len()
    } else {
        false
    };
    if store {
        opts = opts.compression_method(zip::CompressionMethod::Stored);
    } else {
        opts = opts
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(job.options.preset.level(1, 6, 9) as i64));
    }
    if let Some(password) = job.password() {
        opts = opts.with_aes_encryption(zip::AesMode::Aes256, password);
    }
    zip.start_file(&s.entry.name, opts)?;
    let n = io::copy(
        &mut BufReader::with_capacity(128 << 10, Tracked(input, job)),
        zip,
    )?;
    ensure!(n == s.entry.size, "Source length changed");
    Ok(())
}

fn write_zip(out: impl Write + Seek, sources: &[Source], job: &Job) -> Result<()> {
    ensure!(
        job.password().is_none() || sources.iter().any(|s| !s.entry.dir),
        "ZIP cannot encrypt folder names. Add a file or use 7Z."
    );
    let mut zip = ZipWriter::new(out);
    let threads = job.options.threads.min(sources.len());
    // Merge independent ZIP streams in input order. Large entries stay on the streaming path.
    let pool = if threads > 1 {
        Some(
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()?,
        )
    } else {
        None
    };
    let mut at = 0;
    while at < sources.len() {
        let mut end = at;
        let mut bytes = 0;
        while end < sources.len()
            && end - at < threads * 4
            && sources[end].entry.size <= 16 << 20
            && bytes + sources[end].entry.size <= 64 << 20
        {
            bytes += sources[end].entry.size;
            end += 1;
        }
        if let Some(pool) = &pool
            && end - at > 1
            && bytes >= 128 << 10
        {
            job.phase("Archiving", sources.len());
            let parts: Vec<_> = pool.install(|| {
                sources[at..end]
                    .par_iter()
                    .enumerate()
                    .map(|(i, s)| {
                        job.parallel_item(at + i, &s.entry.name);
                        let mut part = ZipWriter::new(Cursor::new(Vec::new()));
                        zip_entry(&mut part, s, job)?;
                        let archive = ZipArchive::new(part.finish()?)?;
                        job.finished_item(at + i);
                        Ok(archive)
                    })
                    .collect::<Result<_>>()
            })?;
            job.phase("Writing ZIP entries", sources.len());
            for (i, part) in parts.into_iter().enumerate() {
                job.check()?;
                job.item(at + i, &sources[at + i].entry.name);
                zip.merge_archive(part)?;
            }
            at = end;
        } else {
            job.phase("Archiving", sources.len());
            for (i, s) in sources[at..end.max(at + 1)].iter().enumerate() {
                job.item(at + i, &s.entry.name);
                zip_entry(&mut zip, s, job)?;
            }
            at = end.max(at + 1);
        }
    }
    job.phase("Writing ZIP directory", sources.len());
    zip.finish()?;
    Ok(())
}

fn write_tar(out: &mut dyn Write, sources: &[Source], format: Format, job: &Job) -> Result<()> {
    let logical = job.total.load(Relaxed);
    let mut options = job.options;
    let (refs, recipes) = if format == Qf && (options.deduplicate || options.deep_deduplicate) {
        let refs = dedup::references(sources, job)?;
        let recipes = if options.deep_deduplicate {
            sections::plan(sources, &refs, job)?
        } else {
            Default::default()
        };
        job.done.store(0, Relaxed);
        job.total.store(logical, Relaxed);
        job.phase("Archiving", sources.len());
        (refs, recipes)
    } else {
        Default::default()
    };
    options.deep_deduplicate = !recipes.is_empty();
    options.deduplicate = !refs.is_empty();
    let physical = logical - refs.keys().map(|&i| sources[i].entry.size - 8).sum::<u64>();
    let physical = physical
        - recipes
            .iter()
            .map(|(&i, r)| sources[i].entry.size - r.length)
            .sum::<u64>();
    let fill = |writer: &mut dyn Write| -> Result<()> {
        let mut buf = BufWriter::with_capacity(128 << 10, writer);
        let mut tar = tar::Builder::new(&mut buf);
        for (i, s) in sources.iter().enumerate() {
            job.check()?;
            job.item(i, &s.entry.name);
            let mut h = tar::Header::new_gnu();
            h.set_metadata(&s.metadata);
            h.set_size(s.entry.size);
            if let Some(&original) = refs.get(&i) {
                h.set_entry_type(tar::EntryType::new(b'Q'));
                h.set_size(8);
                let payload = (original as u64).to_le_bytes();
                tar.append_data(&mut h, &s.entry.name, payload.as_slice())?;
                job.done.fetch_add(s.entry.size, Relaxed);
            } else if let Some(recipe) = recipes.get(&i) {
                h.set_entry_type(tar::EntryType::new(b'R'));
                h.set_size(recipe.length);
                tar.append_data(&mut h, &s.entry.name, recipe.reader(s, job)?)?;
            } else if s.entry.dir {
                tar.append_data(&mut h, &s.entry.name, io::empty())?;
            } else {
                let f = Tracked(File::open(&s.path)?, job);
                tar.append_data(
                    &mut h,
                    &s.entry.name,
                    BufReader::with_capacity(s.entry.size.clamp(1, 128 << 10) as usize, f),
                )?;
            }
        }
        job.phase("Finishing compression", sources.len());
        tar.into_inner()?.flush()?;
        Ok(())
    };
    encode(out, format, options, physical, fill)
}

// Trials and real archives use identical encoders and levels.
fn encode(
    out: &mut dyn Write,
    format: Format,
    options: Options,
    bytes: u64,
    fill: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    let p = options.preset;
    match format {
        Tar => fill(out)?,
        Qf => qf::encode(
            out,
            p.level(1, 3, 12) as i32,
            options.threads,
            bytes,
            if options.deep_deduplicate {
                4
            } else if options.deduplicate {
                3
            } else {
                2
            },
            fill,
        )?,
        Zstd => {
            let mut encoder = zstd::Encoder::new(out, p.level(1, 3, 12) as i32)?;
            encoder.include_checksum(true)?;
            if bytes >= 8 << 20 && options.threads > 1 {
                encoder.multithread(options.threads as u32)?;
            }
            fill(&mut encoder)?;
            encoder.finish()?;
        }
        Gzip => {
            let mut e =
                flate2::write::GzEncoder::new(out, flate2::Compression::new(p.level(1, 6, 9)));
            fill(&mut e)?;
            e.finish()?;
        }
        Bzip2 => {
            let mut e =
                bzip2::write::BzEncoder::new(out, bzip2::Compression::new(p.level(1, 6, 9)));
            fill(&mut e)?;
            e.finish()?;
        }
        Xz => {
            let mut e = lzma_rust2::XzWriter::new(
                out,
                lzma_rust2::XzOptions::with_preset(p.level(1, 5, 7)),
            )?;
            fill(&mut e)?;
            e.finish()?;
        }
        Lz4 => {
            use lz4_flex::frame::*;
            let mut e = FrameEncoder::with_frame_info(FrameInfo::new().content_checksum(true), out);
            fill(&mut e)?;
            e.finish()?;
        }
        Snappy => {
            let mut e = snap::write::FrameEncoder::new(out);
            fill(&mut e)?;
            e.into_inner().map_err(|err| err.into_error())?;
        }
        Brotli => {
            let checked = CheckedWriter {
                writer: out,
                failed: false,
            };
            let mut e = brotli::CompressorWriter::new(checked, 128 << 10, p.level(2, 5, 10), 22);
            fill(&mut e)?;
            let mut checked = e.into_inner();
            ensure!(!checked.failed, "Error finishing Brotli stream");
            checked.flush()?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

// CompressorWriter::into_inner discards finalization errors. Remember downstream
// write failures so a truncated Brotli frame can never be published as success.
struct CheckedWriter<W> {
    writer: W,
    failed: bool,
}
impl<W: Write> Write for CheckedWriter<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let result = self.writer.write(data);
        self.failed |= result.is_err() || matches!(result,Ok(0) if !data.is_empty());
        result
    }
    fn flush(&mut self) -> io::Result<()> {
        let result = self.writer.flush();
        self.failed |= result.is_err();
        result
    }
}

/// Compare the production encoders on identical bytes, excluding source I/O,
/// TAR creation, output allocation, verification and process startup.
#[test]
#[ignore = "set QF_BENCH_INPUT to the absolute path of a file that fits in memory"]
fn compare_in_memory() -> Result<()> {
    let input = std::fs::read(std::env::var_os("QF_BENCH_INPUT").context("Set QF_BENCH_INPUT")?)?;
    let mut output = Vec::with_capacity(input.len() + input.len() / 16 + 4096);
    let mut methods = [Qf, Zstd];
    for threads in [1, 8] {
        for preset in [Preset::Fast, Preset::Balanced] {
            let options = Options {
                threads,
                preset,
                ..Options::default()
            };
            let mut times = [Vec::new(), Vec::new()];
            let mut sizes = [0; 2];
            for round in 0..8 {
                for method in methods {
                    let index = usize::from(method == Zstd);
                    output.clear();
                    let start = std::time::Instant::now();
                    encode(&mut output, method, options, input.len() as u64, |out| {
                        for chunk in input.chunks(128 << 10) {
                            out.write_all(chunk)?;
                        }
                        out.flush()?;
                        Ok(())
                    })?;
                    let elapsed = start.elapsed();
                    if round == 0 {
                        let mut restored = Vec::with_capacity(input.len());
                        if method == Qf {
                            qf::Decoder::new(output.as_slice())?.read_to_end(&mut restored)?;
                        } else {
                            zstd::stream::copy_decode(output.as_slice(), &mut restored)?;
                        }
                        ensure!(restored == input, "Compression round trip failed");
                    } else {
                        times[index].push(elapsed);
                    }
                    sizes[index] = output.len();
                }
                methods.reverse();
            }
            for (i, method) in [Qf, Zstd].into_iter().enumerate() {
                times[i].sort_unstable();
                let seconds = times[i][3].as_secs_f64();
                println!(
                    "{threads} {preset:?} {method:?} {} bytes {:.2} ms {:.1} MB/s",
                    sizes[i],
                    seconds * 1000.0,
                    input.len() as f64 / seconds / 1e6
                );
            }
        }
    }
    Ok(())
}

#[test]
fn compact_file_matches_streaming_encoder() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("short file.txt");
    for n in [0, 1, 511, 512, 513, 4096, 32768, 196609, 768 << 10] {
        let data: Vec<_> = (0..n).map(|i| (i % 251) as u8).collect();
        fs::write(&input, &data)?;
        for preset in [Preset::Fast, Preset::Balanced, Preset::Small] {
            let mut job = Job::default();
            job.options.preset = preset;
            job.options.threads = 2;
            let inputs = std::slice::from_ref(&input);
            let output = tmp.path().join(format!("{n}-{preset:?}.qfold"));
            create(&output, inputs, &job)?;
            let (sources, _) = collect(inputs, None, &job)?;
            let mut expected = vec![];
            write_tar(&mut expected, &sources, Qf, &job)?;
            ensure!(
                fs::read(output)? == expected,
                "Framing differs at {n} bytes"
            );
        }
    }
    Ok(())
}
