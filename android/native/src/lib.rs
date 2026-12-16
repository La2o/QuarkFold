use anyhow::{Context, Result, ensure};
use jni::{
    JNIEnv,
    objects::{GlobalRef, JClass, JObject, JString},
    sys::{jlong, jstring},
};
use quarkfold_engine::{self as engine, Job, QfoldMode};
use std::{
    fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::{Arc, Mutex, atomic::Ordering},
};

// MainActivity serializes operations across activity instances. A token belongs
// to one request only, even if a late Cancel races with the next request.
static ACTIVE: Mutex<Option<(GlobalRef, Arc<Job>)>> = Mutex::new(None);
struct Registration;
impl Drop for Registration {
    fn drop(&mut self) {
        ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_la2o_quarkfold_MainActivity_cancelNative(
    env: JNIEnv,
    _: JClass,
    token: JObject,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((current, job)) = active.as_ref()
            && env.is_same_object(current.as_obj(), token).unwrap_or(false)
        {
            job.cancel();
        }
    }));
}

fn count_label(count: usize) -> String {
    if count == 1 {
        "1 entry".into()
    } else {
        format!("{count} entries")
    }
}

fn mobile_job(op: &str, output: &Path, available: u64) -> Job {
    let mut job = Job::default();
    job.options.threads = 2;
    job.options.memory_mib = 64;
    if op == "create" && output.extension().is_some_and(|e| e == "qfold") {
        job.options.qfold_mode = QfoldMode::V6;
    }
    if op == "extract" {
        job.options.max_bytes = job.options.max_bytes.min(available);
    }
    job
}

fn run(op: &str, input: &Path, output: &Path, job: &Job) -> Result<String> {
    ensure!(!job.cancelled.load(Ordering::Relaxed), "Cancelled");
    match op {
        "create" => {
            let mut paths: Vec<_> = fs::read_dir(input)?
                .map(|item| item.map(|f| f.path()))
                .collect::<std::io::Result<_>>()?;
            for path in &paths {
                ensure!(!job.cancelled.load(Ordering::Relaxed), "Cancelled");
                ensure!(
                    path.symlink_metadata()?.is_file(),
                    "Only regular files can be added"
                );
            }
            paths.sort();
            ensure!(!paths.is_empty(), "Select at least one file");
            let s = engine::create(output, &paths, job)?;
            engine::test(output, job)?;
            Ok(format!(
                "Created and tested {} · {} bytes",
                count_label(s.count),
                s.packed
            ))
        }
        "extract" => {
            let s = engine::extract(input, output, job).with_context(|| {
                format!(
                    "Extraction failed (temporary limit {} MiB)",
                    job.options.max_bytes >> 20
                )
            })?;
            Ok(format!(
                "Extracted {} · {} bytes",
                count_label(s.count),
                s.bytes
            ))
        }
        "test" => {
            let s = engine::test(input, job)?;
            Ok(format!(
                "Test passed · {} · {} bytes",
                count_label(s.count),
                s.bytes
            ))
        }
        "list" => {
            let entries = engine::list(input, job)?;
            let mut result = count_label(entries.len());
            for e in entries.iter().take(200) {
                let mut name = e.name.chars();
                let visible: String = name
                    .by_ref()
                    .take(256)
                    .map(|ch| if ch.is_control() { '�' } else { ch })
                    .collect();
                let more = if name.next().is_some() { "…" } else { "" };
                result.push_str(&format!("\n{visible}{more}    {} B", e.size));
            }
            if entries.len() > 200 {
                result.push_str("\nShowing first 200 entries");
            }
            Ok(result)
        }
        _ => anyhow::bail!("Unknown operation"),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_la2o_quarkfold_MainActivity_runNative(
    mut env: JNIEnv,
    _: JClass,
    operation: JString,
    source: JString,
    target: JString,
    token: JObject,
    available: jlong,
) -> jstring {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<_> {
        let op: String = env.get_string(&operation)?.into();
        let input: String = env.get_string(&source)?.into();
        let output: String = env.get_string(&target)?.into();
        let job = Arc::new(mobile_job(&op, Path::new(&output), available.try_into()?));
        let request = env.new_global_ref(&token)?;
        {
            let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
            ensure!(active.is_none(), "Another job is active");
            *active = Some((request, Arc::clone(&job)));
        }
        let _registration = Registration;
        // Close the race with a cancellation issued before registration.
        ensure!(
            !env.call_method(token, "get", "()Z", &[])?.z()?,
            "Cancelled"
        );
        Ok(env
            .new_string(run(&op, Path::new(&input), Path::new(&output), &job)?)?
            .into_raw())
    }));
    match result {
        Ok(Ok(value)) => value,
        other => {
            let msg = match other {
                Ok(Err(e)) => format!("{e:#}"),
                _ => "Archive operation stopped".to_string(),
            };
            let _ = env.throw_new("java/io/IOException", msg);
            std::ptr::null_mut()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn execute(op: &str, input: &Path, output: &Path) -> Result<String> {
        run(op, input, output, &mobile_job(op, output, u64::MAX))
    }

    #[test]
    fn cancelled_request_stops_before_opening_input() {
        let path = Path::new("unused");
        for op in ["create", "list", "test", "extract"] {
            let job = mobile_job(op, path, 42);
            job.cancel();
            assert_eq!(
                run(op, path, path, &job).unwrap_err().to_string(),
                "Cancelled"
            );
        }
    }

    #[test]
    fn mobile_archive_round_trips() -> Result<()> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("quarkfold-android-{}-{stamp}", std::process::id()));
        fs::create_dir(&root)?;
        let input = root.join("input");
        fs::create_dir(&input)?;
        assert!(execute("create", &input, &root.join("empty.qfold")).is_err());
        let data = "مرحبا QuarkFold\n".repeat(8192).into_bytes();
        fs::write(input.join("notes.txt"), &data)?;
        fs::write(input.join("empty.bin"), [])?;
        for format in ["qfold", "zip", "7z"] {
            let archive = root.join(format!("archive.{format}"));
            let restored = root.join(format!("restored-{format}"));
            execute("create", &input, &archive)?;
            let encoded = fs::read(&archive)?;
            if format == "qfold" {
                assert!(encoded.starts_with(b"QFAR\r\n\x1a\x06"));
            }
            let entries = execute("list", &archive, &restored)?;
            assert!(entries.contains("notes.txt") && entries.contains("empty.bin"));
            execute("test", &archive, &restored)?;
            let limited = mobile_job("extract", &restored, data.len() as u64 - 1);
            assert!(run("extract", &archive, &restored, &limited).is_err());
            assert!(!restored.join("notes.txt").exists());
            execute("extract", &archive, &restored)?;
            assert_eq!(fs::read(restored.join("notes.txt"))?, data);
            assert!(fs::read(restored.join("empty.bin"))?.is_empty());
            fs::write(&archive, &encoded[..encoded.len() / 2])?;
            assert!(execute("test", &archive, &restored).is_err(), "{format}");
        }
        assert_eq!(fs::read(input.join("notes.txt"))?, data);
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
