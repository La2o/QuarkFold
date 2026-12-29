use anyhow::{Context, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use quarkfold_engine::{
    self as engine, Format, Job, Preset,
    recovery::{self, Verdict},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    version,
    about = "QuarkFold creates, inspects, verifies and extracts archives",
    after_help = "QuarkFold and QFold were created by La2o. https://github.com/La2o/QuarkFold"
)]
struct Args {
    #[command(subcommand)]
    action: Action,
    /// Creation and editing default to solid Small for 7Z and Balanced elsewhere. Bench defaults to Balanced.
    #[arg(long, global = true, value_enum)]
    preset: Option<Level>,
    /// Maximum worker count for QuarkFold, ZIP and Zstandard creation
    #[arg(long,global=true,value_parser=clap::value_parser!(u32).range(1..=64))]
    threads: Option<u32>,
    /// Request all available CPU threads (up to 64) for create, edit, update, repack and bench.
    /// Codec, input size and QFold memory limits still apply.
    #[arg(long, global = true, conflicts_with = "threads")]
    max_threads: bool,
    /// QFold worker memory target in MiB (64-65536). Total process memory can be higher.
    #[arg(long, global=true, value_parser=clap::value_parser!(u32).range(64..=65536))]
    memory_mib: Option<u32>,
    /// Prompt privately for a ZIP, 7Z or QFold password on create, edit, update, repack, list, test, extract or repair,
    /// or for a RAR password on list, test and extract.
    /// ZIP filenames remain visible. Never put the password on the command line.
    #[arg(long, global = true)]
    password: bool,
    /// Link handling for create, update, extract and repack. Preserve supports relative TAR symlinks to regular files.
    #[arg(long, global = true, value_enum)]
    links: Option<Links>,
}
#[derive(Clone, Copy, ValueEnum)]
enum Links {
    Reject,
    Skip,
    Preserve,
}
#[derive(Clone, Copy, ValueEnum)]
enum Level {
    Fast,
    Balanced,
    Small,
}

#[derive(Clone, Copy, ValueEnum)]
enum Amount {
    Normal,
    Strong,
}

#[derive(Subcommand)]
enum Action {
    /// Create by output extension, or use --auto with an output base name. QFold writes v6.
    Create {
        /// Sample the inputs and append the chosen format's extension to OUTPUT
        #[arg(long, conflicts_with = "password")]
        auto: bool,
        /// Reuse verified frames from this private directory. Keeps unencrypted cache files after exit.
        #[arg(long, value_name="DIR", conflicts_with_all=["auto","password"])]
        resume: Option<PathBuf>,
        /// Scan all eligible files for matching sections in QFold v6.
        #[arg(long, conflicts_with = "auto")]
        thorough: bool,
        /// Prefer faster decoding within PERCENT extra payload per QFold v6 Small frame.
        /// Adds compression work. Zero keeps the smallest encoding. Requires --preset small.
        #[arg(long, value_name="PERCENT", value_parser=clap::value_parser!(u8).range(0..=100), conflicts_with = "auto")]
        restore_overhead: Option<u8>,
        output: PathBuf,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },
    /// Edit ZIP, 7Z or QFold into a new archive, or in place.
    /// Edits of a QFold v6 archive copy unchanged compressed data and compress only what is new.
    /// Other archives need temporary space for all unpacked files, also if they are password-protected.
    /// So does --preset, which compresses everything again.
    Edit {
        archive: PathBuf,
        #[arg(required_unless_present = "in_place")]
        output: Option<PathBuf>,
        /// Change the archive itself. The previous one stays beside it under a new name.
        #[arg(long, conflicts_with = "output")]
        in_place: bool,
        /// Add a file or folder at the archive root. Repeat for more.
        #[arg(long)]
        add: Vec<PathBuf>,
        /// Add a file or folder under an exact archive path, using forward slashes.
        #[arg(long,num_args=2,value_names=["PATH","NAME"],action=clap::ArgAction::Append)]
        add_as: Vec<String>,
        /// Remove an archive path and its descendants.
        #[arg(long)]
        remove: Vec<String>,
        /// Rename a file or directory by archive path, using forward slashes.
        #[arg(long,num_args=2,value_names=["FROM","TO"],action=clap::ArgAction::Append)]
        rename: Vec<String>,
    },
    /// Update a QFold v6 archive with the new and changed files of the folder it was made from.
    /// Files of the same size and date count as unchanged and are not compressed again.
    /// The previous archive stays beside the new one under a new name.
    Update {
        archive: PathBuf,
        /// The folder, or everything that the archive was made from
        #[arg(required = true, value_name = "FOLDER")]
        sources: Vec<PathBuf>,
        /// Also delete files from the archive that are gone from the folder
        #[arg(long)]
        delete: bool,
        /// Only show what would change
        #[arg(long)]
        dry_run: bool,
        /// Also compare the content of files with the same size and date
        #[arg(long)]
        exact: bool,
    },
    /// Convert an archive to a new one with another format or --preset, and compare the sizes.
    /// Needs temporary space for all unpacked files, also if they are password-protected.
    /// Reports what the new format does not keep. The old archive stays as it is.
    Repack {
        archive: PathBuf,
        output: PathBuf,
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
        /// Restore an indexed QFold file or folder by its full archive path. Repeat for more entries.
        #[arg(long)]
        select: Vec<String>,
    },
    /// Write a separate file of recovery records for an existing archive
    Recovery {
        /// Normal repairs a stretch of 2.5% and adds 3 to 4%, at least 21 KB.
        /// Strong repairs a stretch of 9% and adds 10 to 11%, at least 37 KB.
        #[arg(long, value_enum, default_value = "normal")]
        amount: Amount,
        archive: PathBuf,
        records: PathBuf,
    },
    /// Reconstruct a damaged file using its recovery records and a new output
    Repair {
        /// Only read, and say whether the file is damaged and can be repaired
        #[arg(long, conflicts_with = "output")]
        check: bool,
        archive: PathBuf,
        records: PathBuf,
        #[arg(required_unless_present = "check")]
        output: Option<PathBuf>,
    },
    /// Compare archive formats using temporary files
    Bench {
        /// Also test 7Z, XZ and Bzip2. These can take much longer.
        #[arg(long)]
        extended: bool,
        /// Scan all eligible files for matching sections in the QFold v6 trial.
        #[arg(long)]
        thorough: bool,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },
    /// Split a file into numbered parts and a SHA256SUMS manifest in a new folder
    Split {
        archive: PathBuf,
        destination: PathBuf,
        /// Maximum part size in MiB
        #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u64).range(1..=262144))]
        size_mib: u64,
    },
    /// Verify all parts in a QuarkFold split folder and restore the original file
    Join {
        folder: PathBuf,
        output: PathBuf,
    },
    Formats,
}

fn prompt_password(
    action: &Action,
    job: &mut Job,
    mut read: impl FnMut(&'static str) -> std::io::Result<String>,
) -> anyhow::Result<()> {
    let (path, creating) = match action {
        Action::Create { auto, output, .. } => {
            ensure!(
                !auto,
                "Choose an explicit .zip, .7z or .qfold output with --password."
            );
            (output, true)
        }
        Action::Edit { archive, .. } | Action::Update { archive, .. } => (archive, true),
        Action::Repack { output, .. } => (output, true),
        Action::List { archive }
        | Action::Test { archive }
        | Action::Extract { archive, .. }
        | Action::Repair { archive, .. } => (archive, false),
        Action::Recovery { .. }
        | Action::Formats
        | Action::Bench { .. }
        | Action::Split { .. }
        | Action::Join { .. } => {
            anyhow::bail!(
                "Use --password only with create, edit, update, repack, list, test, extract or repair."
            )
        }
    };
    let format = if creating {
        Format::for_creation(path)?
    } else {
        Format::detect(path)?
    };
    ensure!(
        format.supports_password() || !creating && format.reads_password(),
        "Password protection supports ZIP, 7Z and QFold archives. RAR archives can be read."
    );
    if creating && format == Format::Zip {
        eprintln!("ZIP encrypts file contents. Filenames remain visible.");
    }
    let mut prompt = |label: &'static str| {
        read(label)
            .map(Zeroizing::new)
            .context("Could not read the password. Use an interactive terminal.")
    };
    let mut password = prompt("Password (hidden): ")?;
    ensure!(!password.is_empty(), "Enter a nonempty password.");
    if creating {
        let confirmation = prompt("Confirm password (hidden): ")?;
        ensure!(
            password == confirmation,
            "Passwords do not match. No archive was created."
        );
    }
    job.set_password(std::mem::take(&mut *password))
}

const REPACK_NOTICE: &str = "Repacking writes all unpacked files to temporary storage without encryption. The new archive gets the same password.";

/// What to know before entering the password for an edit.
fn edit_notice(format: Format, recompress: bool) -> &'static str {
    if format != Format::Qf || recompress {
        "This edit writes all unpacked files to temporary storage without encryption. The new archive gets the same password."
    } else {
        "QFold v6 archives are normally edited without unpacked temporary files. Older versions are unpacked to temporary storage without encryption. The new archive gets the same password."
    }
}

fn size_change(before: u64, after: u64) -> String {
    let percent = after.abs_diff(before) as f64 * 100.0 / before.max(1) as f64;
    let change = if after > before { "larger" } else { "smaller" };
    format!("Before {before} bytes | After {after} bytes | {percent:.1}% {change}")
}

impl Args {
    fn effective_preset(&self) -> anyhow::Result<Preset> {
        Ok(match self.preset {
            Some(Level::Balanced) => Preset::Balanced,
            Some(Level::Fast) => Preset::Fast,
            Some(Level::Small) => Preset::Small,
            None => match &self.action {
                Action::Edit {
                    output: Some(output),
                    ..
                }
                | Action::Edit {
                    archive: output, ..
                }
                | Action::Update {
                    archive: output, ..
                }
                | Action::Repack { output, .. }
                | Action::Create {
                    auto: false,
                    output,
                    ..
                } => Format::for_creation(output)?.default_preset(),
                _ => Preset::Balanced,
            },
        })
    }
}

fn main() -> anyhow::Result<()> {
    // Reject attached values before clap can repeat a secret in its error text.
    if std::env::args_os()
        .skip(1)
        .take_while(|arg| arg != "--")
        .any(|arg| arg.as_encoded_bytes().starts_with(b"--password="))
    {
        anyhow::bail!("Use --password alone and enter the password at the hidden prompt.");
    }
    let args = Args::parse();
    let mut job = Job::default();
    job.options.preset = args.effective_preset()?;
    // Asking for a preset asks for new compression.
    let recompress = args.preset.is_some();
    if let Some(links) = args.links {
        ensure!(
            matches!(
                args.action,
                Action::Create { .. }
                    | Action::Update { .. }
                    | Action::Extract { .. }
                    | Action::Repack { .. }
            ),
            "--links applies to create, update, extract and repack."
        );
        job.options.links = match links {
            Links::Reject => engine::LinkPolicy::Reject,
            Links::Skip => engine::LinkPolicy::Skip,
            Links::Preserve => engine::LinkPolicy::Preserve,
        };
    }
    if let Action::Create {
        restore_overhead: Some(pct),
        output,
        ..
    } = &args.action
    {
        ensure!(
            job.options.preset == Preset::Small && Format::for_creation(output)? == Format::Qf,
            "--restore-overhead requires --preset small and .qfold output"
        );
        job.options.restore_overhead = *pct;
    }
    if args.max_threads {
        ensure!(
            matches!(
                &args.action,
                Action::Create { .. }
                    | Action::Edit { .. }
                    | Action::Update { .. }
                    | Action::Repack { .. }
                    | Action::Bench { .. }
            ),
            "--max-threads applies to create, edit, update, repack and bench."
        );
        job.options.threads = engine::Options::max_threads();
    } else if let Some(n) = args.threads {
        job.options.threads = n as usize;
    }
    job.options.memory_mib = args.memory_mib.unwrap_or_default() as usize;
    job.options.thorough = match &args.action {
        Action::Create {
            thorough: true,
            output,
            ..
        } => {
            ensure!(
                Format::for_creation(output)? == Format::Qf,
                "--thorough requires .qfold output."
            );
            true
        }
        Action::Bench { thorough, .. } => *thorough,
        _ => false,
    };
    if let Action::Bench { extended, .. } = &args.action {
        job.options.extended_benchmark = *extended;
    }
    if let Action::Update { exact, .. } = &args.action {
        job.options.compare_contents = *exact;
    }
    if let Action::Create {
        resume: Some(path),
        output,
        ..
    } = &args.action
    {
        ensure!(
            Format::for_creation(output)? == Format::Qf,
            "--resume requires .qfold output"
        );
        job.use_checkpoints(path)?;
    }
    if args.password {
        if let Action::Edit { archive, .. } | Action::Update { archive, .. } = &args.action {
            eprintln!(
                "{}",
                edit_notice(Format::for_creation(archive)?, recompress)
            );
        }
        if let Action::Repack { .. } = &args.action {
            eprintln!("{REPACK_NOTICE}");
        }
        prompt_password(&args.action, &mut job, rpassword::prompt_password)?;
    }
    let job = Arc::new(job);
    // The process-wide signal handler must not keep the password alive.
    let cancel = Arc::downgrade(&job);
    ctrlc::set_handler(move || {
        if let Some(job) = cancel.upgrade() {
            job.cancel();
        }
    })?;
    let result = run(args.action, recompress, &job);
    for path in job.skipped_links() {
        eprintln!("Skipped link {}", path.display());
    }
    if job.unpacked() {
        eprintln!("This edit used temporary storage for all unpacked files.");
    }
    result.map_err(|error| {
        if !job.has_password() && error.is::<engine::PasswordRequired>() {
            error.context("Run the command again with --password to enter the password privately.")
        } else {
            error
        }
    })
}

/// Follows the archive's own name in the names of the previous ones.
const BEFORE_EDIT: &str = " - before edit";

/// A free name beside the archive for the one that an edit replaces.
fn backup_name(archive: &Path) -> anyhow::Result<PathBuf> {
    let stem = archive.file_stem().context("Missing archive name")?;
    let extension = archive.extension().unwrap_or_default().to_string_lossy();
    // Windows counts UTF-16 units, other systems count bytes.
    let length = |name: &str| {
        if cfg!(windows) {
            name.encode_utf16().count()
        } else {
            name.len()
        }
    };
    Ok((1..)
        .map(|n| {
            let mut end = BEFORE_EDIT.to_owned();
            if n > 1 {
                end += &format!(" {n}");
            }
            end += &format!(".{extension}");
            let mut name = stem.to_string_lossy().into_owned();
            while length(&name) + length(&end) > 255 && name.pop().is_some() {}
            archive.with_file_name(name + &end)
        })
        .find(|path| path.symlink_metadata().is_err())
        .expect("an unused number"))
}

fn edit_in_place(
    archive: &Path,
    changes: &engine::Edits,
    expected: &engine::FileStamp,
    job: &Job,
) -> anyhow::Result<engine::Summary> {
    let backup = backup_name(archive)?;
    let summary = engine::edit_in_place(archive, &backup, changes, expected, job)?;
    println!("The previous archive is now {}", backup.display());
    Ok(summary)
}

fn run(action: Action, recompress: bool, job: &Job) -> anyhow::Result<()> {
    let start = Instant::now();
    let s = match action {
        Action::Create {
            auto,
            mut output,
            inputs,
            resume,
            ..
        } => {
            if auto {
                anyhow::ensure!(
                    output.file_name().is_some() && Format::detect(&output).is_err(),
                    "With --auto, use a base name without an archive extension, for example 'backup'."
                );
                let choice = engine::recommend(&inputs, job)?;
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
            let summary = engine::create(&output, &inputs, job)?;
            if let Some(dir) = resume {
                eprintln!(
                    "Reused {} bytes from verified frames. Unencrypted checkpoints retained in {}",
                    job.reused_bytes(),
                    dir.display()
                );
            }
            summary
        }
        Action::Edit {
            archive,
            output,
            in_place: _,
            add,
            add_as,
            remove,
            rename,
        } => {
            let pairs = |list: Vec<String>| list.as_chunks::<2>().0.to_vec().into_iter();
            let changes = engine::Edits {
                add,
                add_as: pairs(add_as)
                    .map(|[path, name]| (path.into(), name))
                    .collect(),
                remove,
                recompress,
                rename: pairs(rename).map(|[from, to]| (from, to)).collect(),
                ..engine::Edits::default()
            };
            if let Some(output) = output {
                engine::edit(&archive, &output, &changes, job)?
            } else {
                let stamp = engine::FileStamp::of(&archive)
                    .with_context(|| archive.display().to_string())?;
                edit_in_place(&archive, &changes, &stamp, job)?
            }
        }
        Action::Update {
            archive,
            sources,
            delete,
            dry_run,
            ..
        } => {
            let stamp =
                engine::FileStamp::of(&archive).with_context(|| archive.display().to_string())?;
            let changes = engine::changes(&archive, &sources, job)?;
            if dry_run {
                let lists = [
                    ('+', &changes.added),
                    ('*', &changes.changed),
                    ('-', &changes.removed),
                ];
                for (mark, names) in lists {
                    for name in names {
                        println!("{mark} {name}");
                    }
                }
            }
            println!(
                "{} new | {} changed | {} gone from the folder | {} unchanged",
                changes.added.len(),
                changes.changed.len(),
                changes.removed.len(),
                changes.unchanged
            );
            let stem = archive.file_stem().unwrap_or_default().to_string_lossy();
            let previous = format!("{stem}{BEFORE_EDIT}");
            let others = changes.not_compared.iter();
            let others: Vec<_> = others.filter(|n| !n.starts_with(&previous)).collect();
            for name in &others {
                println!("Not in the archive: {name}");
            }
            if !delete && !changes.removed.is_empty() {
                println!("What is gone from the folder stays in the archive without --delete.");
            }
            if dry_run {
                return Ok(());
            }
            if changes.is_empty(delete) {
                println!(
                    "{}",
                    if others.is_empty() {
                        "The archive is up to date."
                    } else {
                        "What the archive holds is up to date. Add the rest with edit --add."
                    }
                );
                return Ok(());
            }
            // The edit starts a new list.
            for path in &changes.skipped_links {
                eprintln!("Skipped link {}", path.display());
            }
            let edits = engine::Edits {
                recompress,
                ..changes.edits(delete)
            };
            edit_in_place(&archive, &edits, &stamp, job)?
        }
        Action::Repack { archive, output } => {
            let format = Format::for_creation(&output)?;
            // Saving checks this again, but only after all the work.
            ensure!(
                output.symlink_metadata().is_err(),
                "Destination already exists: {}",
                output.display()
            );
            let folder = output.parent().filter(|p| !p.as_os_str().is_empty());
            ensure!(
                folder.is_none_or(|p| p.is_dir()),
                "Destination folder must exist"
            );
            let new = engine::repack(&archive, format, job)?;
            new.save(&output, job)?;
            println!("{}", size_change(new.before, new.summary.packed));
            for lost in &new.lost {
                eprintln!("Not kept: {lost}");
            }
            new.summary
        }
        Action::Test { archive } => engine::test(&archive, job)?,
        Action::Extract {
            archive,
            destination,
            select,
        } => {
            if select.is_empty() {
                engine::extract(&archive, &destination, job)?
            } else {
                engine::extract_selected(&archive, &destination, &select, job)?
            }
        }
        Action::Recovery {
            amount,
            archive,
            records,
        } => {
            let amount = match amount {
                Amount::Normal => recovery::Amount::Normal,
                Amount::Strong => recovery::Amount::Strong,
            };
            recovery::create_with(&archive, &records, amount, job)?;
            println!(
                "Recovery records created in {:.3} s",
                start.elapsed().as_secs_f64()
            );
            return Ok(());
        }
        Action::Repair {
            check: _,
            archive,
            records,
            output,
        } => {
            let verdict = match &output {
                Some(output) => recovery::repair_copy(&archive, &records, output, job)?,
                None => recovery::check(&archive, &records, job)?,
            };
            match verdict {
                Verdict::Undamaged { records_damaged } => {
                    if records_damaged {
                        eprintln!("The recovery records are damaged. Create them again.");
                    }
                    ensure!(output.is_none(), "{verdict} No copy was saved.");
                    println!("{verdict}");
                }
                Verdict::Repairable { pieces, unsure, .. } => {
                    if unsure {
                        eprintln!(
                            "QuarkFold cannot rule out that this file was changed after the records were made. A repaired copy has the earlier content."
                        );
                    }
                    ensure!(output.is_some(), "{verdict}");
                    println!(
                        "Repaired {pieces} chunks in {:.3} s",
                        start.elapsed().as_secs_f64()
                    );
                }
                _ => anyhow::bail!("{verdict}"),
            }
            return Ok(());
        }
        Action::List { archive } => {
            for e in engine::list(&archive, job)? {
                println!("{:>14}  {}{}", e.size, e.name, if e.dir { "/" } else { "" });
            }
            return Ok(());
        }
        Action::Split {
            archive,
            destination,
            size_mib,
        } => {
            let count = engine::volumes::split(&archive, &destination, size_mib << 20, job)?;
            println!(
                "Saved {count} parts and SHA256SUMS in {}",
                destination.display()
            );
            return Ok(());
        }
        Action::Join { folder, output } => {
            let count = engine::volumes::join(&folder, &output, job)?;
            println!("Verified {count} parts and restored {}", output.display());
            return Ok(());
        }
        Action::Formats => {
            for f in Format::ALL {
                if f.writable() {
                    let preset = f.default_preset();
                    let label = if f.tunable() {
                        format!("{preset:?}")
                    } else {
                        "Fixed".into()
                    };
                    println!(
                        "{:<12} {}  |  {label}  |  {}",
                        f.ext(),
                        f.method(),
                        f.setting(preset)
                    );
                } else {
                    println!("{:<12} {}", f.ext(), f.method());
                }
            }
            for &(ext, format) in Format::PACKAGES {
                println!("{ext:<12} {} container (read only)", format.ext());
            }
            return Ok(());
        }
        Action::Bench { inputs, .. } => {
            println!(
                "{:<12} {:>14} {:>10} {:>13} {:>13} {:>13}",
                "Format", "Bytes", "Packed %", "Pack MiB/s", "Test MiB/s", "Saved MiB/s"
            );
            return engine::benchmark(&inputs, job, |m| {
                let rate = |r: Option<f64>| r.map_or_else(|| "-".into(), |v| format!("{v:.1}"));
                println!(
                    "{:<12} {:>14} {:>10.1} {:>13} {:>13} {:>13}",
                    m.format.ext(),
                    m.summary.packed,
                    m.summary.packed as f64 * 100.0 / m.summary.bytes.max(1) as f64,
                    rate(m.create_mib_per_sec()),
                    rate(m.test_mib_per_sec()),
                    m.saved_mib_per_sec()
                        .map_or_else(|| "-".into(), |r| format!("{r:.2}"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximum_cpu_is_optional_and_conflicts_with_explicit_counts() {
        let default = Args::try_parse_from(["qf", "bench", "a"]).unwrap();
        assert!(!default.max_threads);
        let max = Args::try_parse_from(["qf", "create", "a.zip", "a", "--max-threads"]).unwrap();
        assert!(max.max_threads);
        assert!(
            Args::try_parse_from(["qf", "bench", "a", "--threads", "2", "--max-threads"]).is_err()
        );
        assert!((1..=64).contains(&engine::Options::max_threads()));
    }

    #[test]
    fn format_defaults_respect_explicit_overrides_and_fair_benchmarks() -> anyhow::Result<()> {
        for format in Format::ALL.into_iter().filter(|f| f.writable()) {
            let path = format!("demo.{}", format.ext());
            let args = Args::try_parse_from(["qf", "create", &path, "input"])?;
            assert_eq!(
                args.effective_preset()?,
                if format == Format::Seven {
                    Preset::Small
                } else {
                    Preset::Balanced
                }
            );
            for (label, preset) in [
                ("fast", Preset::Fast),
                ("balanced", Preset::Balanced),
                ("small", Preset::Small),
            ] {
                let args =
                    Args::try_parse_from(["qf", "create", &path, "input", "--preset", label])?;
                assert_eq!(args.effective_preset()?, preset);
                assert!(!format.setting(preset).is_empty());
            }
        }
        for args in [
            vec!["qf", "bench", "--extended", "input"],
            vec!["qf", "create", "--auto", "base", "input"],
        ] {
            assert_eq!(
                Args::try_parse_from(args)?.effective_preset()?,
                Preset::Balanced
            );
        }
        Ok(())
    }

    #[test]
    fn top_level_help_credits_the_creator() {
        for flag in ["-h", "--help"] {
            let help = Args::try_parse_from(["quarkfold", flag]).err().unwrap();
            assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
            assert!(
                help.to_string()
                    .contains("QuarkFold and QFold were created by La2o")
            );
            assert!(
                help.to_string()
                    .contains("https://github.com/La2o/QuarkFold")
            );
        }
    }

    #[test]
    fn repair_needs_an_output_unless_it_only_checks() -> anyhow::Result<()> {
        let parse = |args: &[&str]| Args::try_parse_from([&["qf"], args].concat());
        assert!(parse(&["repair", "a.zip", "a.qfr"]).is_err());
        assert!(parse(&["repair", "a.zip", "a.qfr", "b.zip", "--check"]).is_err());
        parse(&["repair", "a.zip", "a.qfr", "b.zip"])?;
        parse(&["repair", "--check", "a.zip", "a.qfr"])?;
        let strong = parse(&["recovery", "a.zip", "a.qfr", "--amount", "strong"])?;
        assert!(matches!(
            strong.action,
            Action::Recovery {
                amount: Amount::Strong,
                ..
            }
        ));
        Ok(())
    }

    #[test]
    fn extended_is_opt_in_for_bench_only() -> anyhow::Result<()> {
        let default = Args::try_parse_from(["qf", "bench", "folder"])?;
        assert!(matches!(
            default.action,
            Action::Bench {
                extended: false,
                ..
            }
        ));
        let extended = Args::try_parse_from(["qf", "bench", "--extended", "folder"])?;
        assert!(matches!(
            extended.action,
            Action::Bench { extended: true, .. }
        ));
        assert!(Args::try_parse_from(["qf", "create", "--extended", "a.zip", "file"]).is_err());
        Ok(())
    }

    #[test]
    fn qfold_commands_use_the_current_writer() {
        for args in [
            vec!["create", "--password", "--thorough", "a.qfold", "file"],
            vec![
                "extract",
                "--password",
                "a.qfold",
                "out",
                "--select",
                "file",
            ],
            vec!["create", "--resume", "frames", "a.qfold", "file"],
            vec!["bench", "--thorough", "file"],
        ] {
            Args::try_parse_from(std::iter::once("qf").chain(args)).unwrap();
        }
        for flag in [
            "--legacy",
            "--v5",
            "--indexed",
            "--deduplicate",
            "--deep-deduplicate",
        ] {
            for command in ["create", "bench"] {
                let err = Args::try_parse_from(["qf", command, flag, "a.qfold", "file"])
                    .err()
                    .unwrap();
                assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument);
            }
        }
        assert!(
            Args::try_parse_from(["qf", "create", "--thorough", "--auto", "a", "file"]).is_err()
        );
    }

    #[test]
    fn edits_need_an_output_or_the_choice_to_edit_in_place() {
        let edit = |more: &[&str]| {
            let start = ["qf", "edit", "a.zip", "--remove", "x"];
            Args::try_parse_from(start.iter().chain(more))
        };
        assert!(edit(&[]).is_err());
        assert!(edit(&["b.zip"]).is_ok());
        assert!(edit(&["--in-place"]).is_ok());
        assert!(edit(&["b.zip", "--in-place"]).is_err());
        assert!(Args::try_parse_from(["qf", "update", "a.qfold"]).is_err());
    }

    #[test]
    fn updates_and_edits_in_place_keep_each_previous_archive() -> anyhow::Result<()> {
        use std::fs;
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("data");
        fs::create_dir(&folder)?;
        fs::write(folder.join("old.txt"), b"old")?;
        fs::write(folder.join("same.txt"), b"same")?;
        let archive = dir.path().join("a.b.qfold");
        let paths = [&archive, &folder].map(|p| p.to_str().unwrap());
        let start = |argv: &[&str]| -> anyhow::Result<()> {
            let args = Args::try_parse_from(std::iter::once(&"qf").chain(argv))?;
            run(args.action, false, &Job::default())
        };
        start(&["create", paths[0], paths[1]])?;
        let first = fs::read(&archive)?;
        let update = ["update", paths[0], paths[1]];
        start(&update)?;
        fs::remove_file(folder.join("old.txt"))?;
        fs::write(folder.join("new.txt"), b"new")?;
        start(&[&update[..], &["--dry-run"]].concat())?;
        assert_eq!(fs::read(&archive)?, first);
        assert_eq!(fs::read_dir(dir.path())?.count(), 2);

        let names = || -> anyhow::Result<Vec<String>> {
            let list = engine::list(&archive, &Job::default())?.into_iter();
            let mut names: Vec<_> = list.map(|entry| entry.name).collect();
            names.sort();
            Ok(names)
        };
        start(&update)?;
        let all = ["data", "data/new.txt", "data/old.txt", "data/same.txt"];
        assert_eq!(names()?, all);
        let backup = dir.path().join("a.b - before edit.qfold");
        assert_eq!(fs::read(&backup)?, first);
        let second = fs::read(&archive)?;
        start(&[&update[..], &["--delete"]].concat())?;
        assert_eq!(names()?, ["data", "data/new.txt", "data/same.txt"]);
        assert_eq!(fs::read(&backup)?, first);
        let backup = dir.path().join("a.b - before edit 2.qfold");
        assert_eq!(fs::read(backup)?, second);

        let new = folder.join("new.txt");
        let new = new.to_str().unwrap();
        start(&[
            "edit",
            paths[0],
            "--in-place",
            "--add-as",
            new,
            "data/two/copy",
        ])?;
        let all = ["data", "data/new.txt", "data/same.txt", "data/two/copy"];
        assert_eq!(names()?, all);
        assert!(dir.path().join("a.b - before edit 3.qfold").is_file());
        Ok(())
    }

    #[test]
    fn long_names_leave_room_for_the_name_of_the_previous_archive() -> anyhow::Result<()> {
        for n in [10, 235, 240, 249] {
            let dir = tempfile::tempdir()?;
            let archive = dir.path().join(format!("{}.qfold", "x".repeat(n)));
            for end in [" - before edit.qfold", " - before edit 2.qfold"] {
                let backup = backup_name(&archive)?;
                let name = backup.file_name().unwrap().to_str().unwrap();
                assert_eq!(name.len(), 255.min(n + end.len()));
                assert!(name.ends_with(end), "{name}");
                std::fs::write(&backup, b"previous")?;
            }
        }
        Ok(())
    }

    #[test]
    fn password_is_an_opt_in_flag_without_a_value() {
        assert!(
            !Args::try_parse_from(["qf", "list", "a.zip"])
                .unwrap()
                .password
        );
        assert!(Args::try_parse_from(["qf", "list", "--password=value", "a.zip"]).is_err());
        assert!(
            Args::try_parse_from(["qf", "create", "--auto", "--password", "out", "file"]).is_err()
        );
    }

    #[test]
    fn supported_actions_prompt_once_and_create_confirms() -> anyhow::Result<()> {
        for (argv, count) in [
            (vec!["qf", "create", "--password", "a.zip", "file"], 2),
            (vec!["qf", "--password", "create", "a.7z", "file"], 2),
            (
                vec![
                    "qf",
                    "create",
                    "a.qfold",
                    "file",
                    "--password",
                    "--thorough",
                ],
                2,
            ),
            (vec!["qf", "--password", "list", "a.7z"], 1),
            (
                vec![
                    "qf",
                    "edit",
                    "--password",
                    "a.qfold",
                    "b.qfold",
                    "--add",
                    "c",
                ],
                2,
            ),
            (vec!["qf", "repack", "--password", "a.zip", "b.qfold"], 2),
            (vec!["qf", "update", "--password", "a.qfold", "c"], 2),
            (vec!["qf", "test", "a.qfold", "--password"], 1),
            (vec!["qf", "test", "demo.cb7", "--password"], 1),
            (vec!["qf", "extract", "--password", "a.zip", "out"], 1),
        ] {
            let args = Args::try_parse_from(argv)?;
            assert!(args.password);
            let mut job = Job::default();
            let mut prompts = 0;
            prompt_password(&args.action, &mut job, |_| {
                prompts += 1;
                Ok("example for tests".to_owned())
            })?;
            assert_eq!(prompts, count);
            assert!(job.has_password());
        }
        Ok(())
    }

    #[test]
    fn edits_say_when_they_unpack_an_archive() {
        let always = edit_notice(Format::Zip, false);
        assert_eq!(edit_notice(Format::Seven, false), always);
        assert_eq!(edit_notice(Format::Qf, true), always);
        assert!(always.contains("all unpacked files to temporary storage"));
        assert!(edit_notice(Format::Qf, false).contains("without unpacked temporary files"));
    }

    #[test]
    fn repack_uses_the_new_format_and_states_the_sizes() -> anyhow::Result<()> {
        let args = Args::try_parse_from(["qf", "repack", "a.rar", "b.7z", "--links", "skip"])?;
        assert_eq!(args.effective_preset()?, Preset::Small);
        assert!(Args::try_parse_from(["qf", "repack", "a.rar"]).is_err());
        for (before, after, expected) in [
            (
                200,
                150,
                "Before 200 bytes | After 150 bytes | 25.0% smaller",
            ),
            (200, 210, "Before 200 bytes | After 210 bytes | 5.0% larger"),
        ] {
            assert_eq!(size_change(before, after), expected);
        }
        // A missing folder is noticed before the old archive is even opened.
        let action = Action::Repack {
            archive: "missing.zip".into(),
            output: PathBuf::from("missing folder").join("b.7z"),
        };
        let error = run(action, false, &Job::default()).unwrap_err();
        assert_eq!(error.to_string(), "Destination folder must exist");
        Ok(())
    }

    #[test]
    fn unsupported_actions_fail_before_requesting_input() -> anyhow::Result<()> {
        for argv in [
            vec!["qf", "create", "a.tar.gz", "file", "--password"],
            vec!["qf", "create", "demo.jar", "file", "--password"],
            vec!["qf", "create", "demo.cb7", "file", "--password"],
            vec!["qf", "repack", "a.zip", "b.tar.gz", "--password"],
            vec!["qf", "test", "a.tar", "--password"],
            vec!["qf", "bench", "--password", "file"],
            vec!["qf", "formats", "--password"],
        ] {
            let args = Args::try_parse_from(argv)?;
            let mut job = Job::default();
            assert!(
                prompt_password(&args.action, &mut job, |_| panic!("unexpected prompt")).is_err()
            );
            assert!(!job.has_password());
        }
        Ok(())
    }

    #[test]
    fn rar_archives_take_a_password_only_to_read_them() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("a.rar");
        std::fs::write(&archive, b"Rar!\x1a\x07\x01\0")?;
        let archive = archive.to_str().unwrap();
        let cases = [
            (vec!["list", archive], true),
            (vec!["test", archive], true),
            (vec!["extract", archive, "out"], true),
            (vec!["edit", archive, "new.rar"], false),
        ];
        for (words, allowed) in cases {
            let words = ["qf", "--password"].into_iter().chain(words);
            let args = Args::try_parse_from(words)?;
            let mut job = Job::default();
            let result = prompt_password(&args.action, &mut job, |_| Ok("secret".into()));
            assert_eq!((result.is_ok(), job.has_password()), (allowed, allowed));
        }
        Ok(())
    }

    #[test]
    fn failed_or_mismatched_input_leaves_no_password() -> anyhow::Result<()> {
        let args = Args::try_parse_from(["qf", "create", "--password", "a.zip", "file"])?;
        let mut job = Job::default();
        for answers in [vec![""], vec!["first", "second"], vec!["interrupted"]] {
            let mut answers = answers.into_iter();
            let result = prompt_password(&args.action, &mut job, |_| {
                answers
                    .next()
                    .map(String::from)
                    .ok_or_else(|| std::io::ErrorKind::Interrupted.into())
            });
            assert!(result.is_err());
            assert!(!job.has_password());
        }
        Ok(())
    }
}
