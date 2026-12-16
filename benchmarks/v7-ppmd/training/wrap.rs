use std::env;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let mut cmd = Command::new(args.next().expect("expected rustc"));
    let args = args.collect::<Vec<_>>();
    cmd.args(&args);
    let name = args
        .windows(2)
        .find(|a| a[0] == "--crate-name")
        .and_then(|a| a[1].to_str())
        .unwrap_or_default();
    if let Ok(dir) = env::var("QF_PGO_GEN") {
        // Also link the profiling runtime into the training program.
        if matches!(name, "ppmd_turbo" | "profile_ppmd") {
            cmd.arg(format!("-Cprofile-generate={dir}"));
        }
    } else if name == "ppmd_turbo" {
        let path = env::var("QF_PGO_USE").expect("expected a profile");
        cmd.arg(format!("-Cprofile-use={path}"))
            .arg("-Cllvm-args=-pgo-warn-missing-function");
    }
    ExitCode::from(cmd.status().unwrap().code().unwrap_or(1) as u8)
}
