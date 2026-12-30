use super::*;

const WINDOWS: u64 = 32;
const WINDOW: u64 = 8192;

/// A single standard archive format for the entire selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recommendation {
    pub format: Format,
    pub sampled: usize,
    pub reason: &'static str,
}

impl Recommendation {
    pub fn method(self) -> &'static str {
        if self.format == Zip {
            "Deflate or Store"
        } else {
            self.format.method()
        }
    }
}

/// Inspect the same validated inputs accepted by create, without writing a file.
pub fn recommend(inputs: &[PathBuf], job: &Job) -> Result<Recommendation> {
    job.reset_links();
    job.phase("Scanning", 0);
    let (sources, index) = collect(inputs, None, job)?;
    if job.options.links == LinkPolicy::Preserve {
        return Ok(Recommendation {
            format: Zstd,
            sampled: 0,
            reason: "TAR preserves relative file symlinks.",
        });
    }
    if index.bytes == 0 || (index.bytes < 16 * 1024 && sources.len() <= 16) {
        return Ok(Recommendation {
            format: Zip,
            sampled: 0,
            reason: "ZIP keeps small or empty selections easy to share.",
        });
    }
    job.phase("Sampling files", sources.len());
    let sample = sample(&sources, index.bytes, WINDOW, job)?;
    job.phase("Comparing compression methods", 0);
    choose(&sample, job)
}

// Split the concatenated file contents into equal byte ranges. Read at most
// one window per range, clipped to both the file and range. A large file
// contributes proportionally more data than small neighbors.
pub(super) fn sample(sources: &[Source], total: u64, window: u64, job: &Job) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(total.min(window * WINDOWS) as usize);
    if total <= window * WINDOWS && sources.len() <= WINDOWS as usize {
        for (i, s) in sources.iter().enumerate().filter(|(_, s)| s.entry.size > 0) {
            job.item(i, &s.entry.name);
            job.check()?;
            let from = data.len();
            data.resize(from + s.entry.size as usize, 0);
            File::open(&s.path)?.read_exact(&mut data[from..])?;
        }
        return Ok(data);
    }
    let mut cursor = 0;
    let mut region = 0;
    let width = total.div_ceil(WINDOWS);
    for (i, source) in sources.iter().enumerate() {
        job.check()?;
        let end = cursor + source.entry.size;
        if end == cursor {
            continue;
        }
        let mut file = None;
        while region < total {
            job.item(i, &source.entry.name);
            let next = region.saturating_add(width).min(total);
            let mid = region + (next - region) / 2;
            if mid >= end {
                break;
            }
            job.check()?;
            let left = region.max(cursor);
            let right = next.min(end);
            let len = (right - left).min(window);
            let offset = left + (right - left - len) / 2 - cursor;
            if file.is_none() {
                file = Some(File::open(&source.path)?);
            }
            let input = file.as_mut().unwrap();
            input.seek(SeekFrom::Start(offset))?;
            let from = data.len();
            data.resize(from + len as usize, 0);
            input.read_exact(&mut data[from..])?;
            region = next;
        }
        cursor = end;
        if region == total {
            break;
        }
    }
    Ok(data)
}

fn choose(data: &[u8], job: &Job) -> Result<Recommendation> {
    let pick = |format, reason| Recommendation {
        format,
        sampled: data.len(),
        reason,
    };
    let trial = |format| -> Result<usize> {
        job.check()?;
        let mut encoded = Vec::new();
        encode(
            &mut encoded,
            format,
            job.options,
            job,
            data.len() as u64,
            |out| {
                out.write_all(data)?;
                Ok(())
            },
        )?;
        job.check()?;
        Ok(encoded.len())
    };
    let zstd = trial(Zstd)?;
    // A poor result from one codec is not sufficient evidence for Small.
    if job.options.preset != Preset::Small && zstd * 100 >= data.len() * 99 {
        return Ok(pick(
            Zip,
            "The sample barely compressed. ZIP can store individual files unchanged.",
        ));
    }
    Ok(match job.options.preset {
        Preset::Fast => {
            // Prefer LZ4 within five percentage points of Zstandard.
            if trial(Lz4)? <= zstd + data.len() / 20 {
                pick(Lz4, "LZ4 was close to Zstandard in size and favors speed.")
            } else {
                pick(
                    Zstd,
                    "Fast Zstandard compressed the sample substantially better than LZ4.",
                )
            }
        }
        Preset::Balanced => {
            // Require a meaningful gain before paying for a slower encoder.
            let brotli = trial(Brotli)?;
            let gzip = trial(Gzip)?;
            if gzip < brotli && gzip * 100 <= zstd * 88 {
                pick(
                    Gzip,
                    "Gzip made the smallest Balanced sample, saving at least 12% over Zstandard.",
                )
            } else if brotli * 100 <= zstd * 88 {
                pick(
                    Brotli,
                    "Brotli made the smallest Balanced sample, saving at least 12% over Zstandard.",
                )
            } else {
                pick(
                    Zstd,
                    "Zstandard kept the sample compact with a fast encoder.",
                )
            }
        }
        Preset::Small => {
            let mut best = (Zstd, zstd);
            for format in [Brotli, Gzip, Bzip2, Xz] {
                let len = trial(format)?;
                if len < best.1 {
                    best = (format, len);
                }
            }
            if best.1 * 100 >= data.len() * 99 {
                return Ok(pick(
                    Zip,
                    "All five samples saved less than 1%. ZIP can store data unchanged.",
                ));
            }
            pick(
                best.0,
                "This method produced the smallest sample of five encoders.",
            )
        }
    })
}
