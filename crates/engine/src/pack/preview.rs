//! Optional in-memory projection. No output path, cache writes or password needed.
use super::*;
use std::time::Instant;

#[derive(Debug, Clone, Copy)]
pub struct Preview {
    pub bytes: u64,
    pub sampled: u64,
    pub packed: (u64, u64),
    pub seconds: (u64, u64),
}

impl Preview {
    /// Approximate QFold v6 worker budget in MiB, not measured peak process memory.
    /// Uses the capacity assumptions from qfold_workers and pack::v5. The real
    /// frame boundaries, model choices and deduplication depend on the files.
    pub fn qfold_workspace_mib(&self, options: Options) -> usize {
        let (base, per_worker, budget) = match options.preset {
            Preset::Fast => (16, 12, options.memory_mib),
            Preset::Balanced if self.bytes >= 96 << 20 => (32, 32, options.memory_mib),
            Preset::Balanced => (16, 24, options.memory_mib),
            Preset::Small => (
                16,
                72,
                if options.memory_mib == 0 {
                    256
                } else {
                    options.memory_mib
                },
            ),
        };
        let frame = if self.bytes <= qf::COMPACT_LIMIT || options.preset == Preset::Small {
            2 << 20
        } else {
            self.bytes.div_ceil(8).clamp(256 << 10, 2 << 20)
        };
        let mut workers = options
            .qfold_workers(false)
            .min(self.bytes.div_ceil(frame).clamp(1, 16) as usize);
        if budget > 0 {
            workers = workers.min((budget.saturating_sub(base) / per_worker).max(1));
        }
        base + workers * per_worker
    }
}

/// Time the chosen codec on up to 32 distributed windows. Project each half
/// separately to expose variation. These are scenarios, not confidence bounds.
pub fn preview(inputs: &[PathBuf], format: Format, job: &Job) -> Result<Preview> {
    job.options.level_for(format)?;
    let sample = sample(inputs, format, job, 1)?;
    sample.project(format, job, job)
}

/// Compare Fast, Balanced and Small in that order, ignoring any manual level.
/// One scan and one in-memory sample keep the input identical across all trials.
/// A short sample cannot predict the full writer's adaptive decisions.
pub fn preview_presets(inputs: &[PathBuf], format: Format, job: &Job) -> Result<[Preview; 3]> {
    ensure!(format.tunable(), "This format has no compression presets");
    let sample = sample(inputs, format, job, 3)?;
    let estimate = |preset| {
        let codec = Job {
            options: Options {
                preset,
                custom_level: None,
                ..job.options
            },
            ..Job::default()
        };
        sample.project(format, job, &codec)
    };
    Ok([
        estimate(Preset::Fast)?,
        estimate(Preset::Balanced)?,
        estimate(Preset::Small)?,
    ])
}

struct Sample {
    data: Vec<u8>,
    bytes: u64,
    overhead: u64,
    scan: f64,
    read: f64,
}

fn sample(inputs: &[PathBuf], format: Format, job: &Job, passes: u64) -> Result<Sample> {
    ensure!(format.writable(), "This format is read-only");
    ensure!(
        (1..=64).contains(&job.options.threads),
        "Invalid thread count"
    );
    job.reset_links();
    ensure!(
        job.options.links != LinkPolicy::Preserve || format.supports_links(),
        "Preserving symbolic links requires TAR or compressed TAR"
    );
    job.begin("Scanning", format);
    let start = Instant::now();
    let (sources, index) = collect(inputs, None, job)?;
    let scan = start.elapsed().as_secs_f64();
    let bytes = index.bytes;
    ensure!(bytes > 0, "There are no file contents to sample.");
    job.phase("Sampling files", sources.len());
    let start = Instant::now();
    let data = auto::sample(&sources, bytes, 64 << 10, job)?;
    let read = start.elapsed().as_secs_f64();
    let sampled = data.len() as u64;
    ensure!(sampled > 0, "No file data available");
    job.phase("Estimating compression", 0);
    job.done.store(0, Relaxed);
    job.total.store(sampled * passes, Relaxed);
    // Approximate per-entry metadata once, outside the extrapolated payload.
    let overhead = sources
        .iter()
        .map(|s| {
            let name = s.entry.name.len() as u64;
            match format {
                Zip => 76 + 2 * name,
                Tar => 512 + (512 - s.entry.size % 512) % 512,
                Qf => 32 + name,
                Seven => 16 + name,
                _ => 32 + name / 2,
            }
        })
        .sum::<u64>()
        + match format {
            Zip => 22,
            Tar => 1024,
            _ => 0,
        };
    Ok(Sample {
        data,
        bytes,
        overhead,
        scan,
        read,
    })
}

impl Sample {
    fn project(&self, format: Format, job: &Job, codec_job: &Job) -> Result<Preview> {
        let Self {
            ref data,
            bytes,
            overhead,
            scan,
            read,
        } = *self;
        let sampled = data.len() as u64;
        let width = if sampled < 128 << 10 {
            data.len()
        } else {
            data.len().div_ceil(2)
        };
        let mut packed = (u64::MAX, 0);
        let mut seconds = (u64::MAX, 0);
        for chunk in data.chunks(width) {
            job.check()?;
            let start = Instant::now();
            let length = trial(chunk, format, codec_job)?;
            job.check()?;
            let scale = bytes as f64 / chunk.len() as f64;
            let codec = start.elapsed().as_secs_f64() * scale;
            let input = read * bytes as f64 / sampled as f64;
            let size = overhead.saturating_add((length as f64 * scale).round() as u64);
            // One scenario overlaps input and encoding, the other serializes them.
            // Destination speed, parallel scheduling and later file changes are unknown.
            packed = (packed.0.min(size), packed.1.max(size));
            seconds.0 = seconds.0.min((scan + codec.max(input)).ceil() as u64);
            seconds.1 = seconds.1.max((scan + codec + input).ceil() as u64);
            job.done.fetch_add(chunk.len() as u64, Relaxed);
        }
        Ok(Preview {
            bytes,
            sampled,
            packed,
            seconds,
        })
    }
}

fn trial(data: &[u8], format: Format, job: &Job) -> Result<usize> {
    let mut out = Vec::new();
    let bytes = data.len() as u64;
    match format {
        Zip => {
            let Some(level) = zip_level(&mut Cursor::new(data), bytes, job)? else {
                return Ok(data.len());
            };
            let mut encoder =
                flate2::write::DeflateEncoder::new(&mut out, flate2::Compression::new(level));
            encoder.write_all(data)?;
            encoder.finish()?;
        }
        Seven => {
            use sevenz_rust2::{ArchiveEntry, ArchiveWriter, encoder_options::Lzma2Options};
            let mut writer = ArchiveWriter::new(Cursor::new(&mut out))?;
            let level = job.options.level_for(Seven)?;
            writer.set_content_methods(vec![Lzma2Options::from_level(level).into()]);
            writer.push_archive_entry(ArchiveEntry::new_file("sample"), Some(data))?;
            writer.finish()?;
        }
        Qf if job.options.qfold_mode != QfoldMode::Legacy => {
            let version = if job.options.qfold_mode == QfoldMode::Indexed {
                5
            } else {
                6
            };
            let level = Qf.compression_level(job.options.preset).unwrap();
            qf::encode(
                &mut out,
                level as i32,
                job.options.qfold_workers(false),
                bytes,
                version,
                |stream| {
                    stream.restore_overhead = job.options.restore_overhead;
                    stream.write_all(data)?;
                    Ok(())
                },
            )?;
        }
        _ => encode(&mut out, format, job.options, bytes, |writer| {
            writer.write_all(data)?;
            Ok(())
        })?,
    }
    Ok(out.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_reflects_frame_count_and_worker_budget() {
        let mut p = Preview {
            bytes: 32 << 10,
            sampled: 0,
            packed: (0, 0),
            seconds: (0, 0),
        };
        let mut opts = Options {
            threads: 8,
            ..Options::default()
        };
        assert_eq!(p.qfold_workspace_mib(opts), 40);
        p.bytes = 1 << 30;
        assert_eq!(p.qfold_workspace_mib(opts), 32 + 8 * 32);
        opts.preset = Preset::Small;
        assert_eq!(p.qfold_workspace_mib(opts), 16 + 3 * 72);
        opts.memory_mib = 128;
        assert_eq!(p.qfold_workspace_mib(opts), 16 + 72);
    }

    #[test]
    fn comparison_uses_the_same_sample_and_ignores_custom_levels() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let inputs = [dir.path().join("input")];
        fs::write(&inputs[0], vec![42; 192 << 10])?;
        let mut job = Job::default();
        job.options.custom_level = Some((Zip, 9));
        let rows = preview_presets(&inputs, Zip, &job)?;
        assert_eq!(job.done.load(Relaxed), 3 * rows[0].sampled);
        assert_eq!(job.total.load(Relaxed), job.done.load(Relaxed));
        assert_eq!(job.options.custom_level, Some((Zip, 9)));
        job.options.custom_level = None;
        for (row, preset) in rows
            .into_iter()
            .zip([Preset::Fast, Preset::Balanced, Preset::Small])
        {
            job.options.preset = preset;
            assert_eq!(row.packed, preview(&inputs, Zip, &job)?.packed);
            assert_eq!(row.sampled, rows[0].sampled);
            assert!(row.seconds.0 <= row.seconds.1);
        }
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        assert!(preview_presets(&inputs, Tar, &job).is_err());
        job.cancel();
        assert!(preview_presets(&inputs, Qf, &job).is_err());
        Ok(())
    }

    #[test]
    fn bounded_preview_runs_each_writer_without_output() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("input");
        fs::write(&file, vec![42; 8192])?;
        let inputs = std::slice::from_ref(&file);
        let job = Job::default();
        for f in Format::ALL {
            let trial = preview(inputs, f, &job);
            if !f.writable() {
                assert!(trial.is_err());
                continue;
            }
            let result = trial?;
            assert_eq!(result.sampled, 8192);
            assert_eq!(result.packed.0 < result.bytes, f != Tar, "{f:?}");
            assert_eq!(result.packed.0, result.packed.1);
            assert!(result.seconds.1 >= result.seconds.0);
        }
        fs::write(&file, vec![27; 5 << 20])?;
        let result = preview(inputs, Qf, &job)?;
        assert_eq!(result.sampled, 2 << 20);
        assert_eq!(result.bytes, 5 << 20);
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        fs::write(&file, [])?;
        assert!(preview(inputs, Zip, &job).is_err());
        job.cancel();
        assert!(preview(inputs, Qf, &job).is_err());
        Ok(())
    }
}
