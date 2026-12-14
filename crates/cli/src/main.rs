use clap::{Parser, Subcommand, ValueEnum};
use quarkfold_engine::{self as engine, Format, Job, Preset};
use std::{path::PathBuf, sync::Arc, time::Instant};

#[derive(Parser)]
#[command(
    version,
    about = "QuarkFold creates, inspects, verifies and extracts archives"
)]
struct Args {
    #[command(subcommand)]
    action: Action,
    #[arg(long, global = true, value_enum, default_value = "balanced")]
    preset: Level,
    /// Maximum worker count for QuarkFold, ZIP and Zstandard creation
    #[arg(long,global=true,value_parser=clap::value_parser!(u32).range(1..=64))]
    threads: Option<u32>,
}
#[derive(Clone, Copy, ValueEnum)]
enum Level {
    Fast,
    Balanced,
    Small,
}

#[derive(Subcommand)]
enum Action {
    /// Create by output extension, or use --auto with an output base name
    Create {
        /// Sample the inputs and append the chosen format's extension to OUTPUT
        #[arg(long)]
        auto: bool,
        /// Store duplicate files once in .qfold. Checking identical files of 64 KiB or larger
        /// takes extra time. Requires the latest QuarkFold v3 reader.
        #[arg(long, conflicts_with = "auto")]
        deduplicate: bool,
        /// Find matching sections in .qfold archives. Includes --deduplicate.
        /// Slower, uses more memory and requires a QuarkFold v4 reader.
        #[arg(long, conflicts_with = "auto")]
        deep_deduplicate: bool,
        output: PathBuf,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },
    List {
        archive: PathBuf,
    },
    Test {
        archive: PathBuf,
    },
    /// Extract into a new directory
    Extract {
        archive: PathBuf,
        destination: PathBuf,
    },
    /// Compare archive formats using temporary files
    Bench {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },
    Formats,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let mut job = Job::default();
    job.options.preset = match args.preset {
        Level::Balanced => Preset::Balanced,
        Level::Fast => Preset::Fast,
        Level::Small => Preset::Small,
    };
    if let Some(n) = args.threads {
        job.options.threads = n as usize;
    }
    if let Action::Create {
        deduplicate,
        deep_deduplicate,
        output,
        ..
    } = &args.action
        && (*deduplicate || *deep_deduplicate)
    {
        anyhow::ensure!(
            output
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("qfold")),
            "Deduplication requires an explicit .qfold output file."
        );
        job.options.deduplicate = true;
        job.options.deep_deduplicate = *deep_deduplicate;
    }
    let job = Arc::new(job);
    let cancel = job.clone();
    ctrlc::set_handler(move || cancel.cancel())?;
    let start = Instant::now();
    let s = match args.action {
        Action::Create {
            auto,
            mut output,
            inputs,
            ..
        } => {
            if auto {
                anyhow::ensure!(
                    output.file_name().is_some() && Format::detect(&output).is_err(),
                    "With --auto, use a base name without an archive extension, for example 'backup'."
                );
                let choice = engine::recommend(&inputs, &job)?;
                output
                    .as_mut_os_string()
                    .push(format!(".{}", choice.format.ext()));
                println!(
                    "Auto chose {} for {}. {}",
                    choice.method(),
                    output.display(),
                    choice.reason
                );
            }
            engine::create(&output, &inputs, &job)?
        }
        Action::Test { archive } => engine::test(&archive, &job)?,
        Action::Extract {
            archive,
            destination,
        } => engine::extract(&archive, &destination, &job)?,
        Action::List { archive } => {
            for e in engine::list(&archive, &job)? {
                println!("{:>14}  {}{}", e.size, e.name, if e.dir { "/" } else { "" });
            }
            return Ok(());
        }
        Action::Formats => {
            for f in Format::ALL {
                println!("{:<12} {}", f.ext(), f.method());
            }
            return Ok(());
        }
        Action::Bench { inputs } => {
            println!(
                "{:<12} {:>14} {:>10} {:>13} {:>13}",
                "Format", "Bytes", "Packed %", "Pack MiB/s", "Test MiB/s"
            );
            return engine::benchmark(&inputs, &job, |m| {
                let mib = m.summary.bytes as f64 / 1048576.0;
                println!(
                    "{:<12} {:>14} {:>10.1} {:>13.1} {:>13.1}",
                    m.format.ext(),
                    m.summary.packed,
                    m.summary.packed as f64 * 100.0 / m.summary.bytes.max(1) as f64,
                    mib / m.packing.as_secs_f64(),
                    mib / m.testing.as_secs_f64()
                );
            });
        }
    };
    println!(
        "OK  {} entries | {} original bytes | {} archive bytes | {:.3} s",
        s.count,
        s.bytes,
        s.packed,
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
