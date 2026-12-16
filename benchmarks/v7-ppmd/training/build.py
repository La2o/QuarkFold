"""Train only on desktop source and synthetic streams. Keep all builds outside Cargo's normal target."""
import argparse
import hashlib
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ARTIFACTS = ROOT / "artifacts"
NATIVE = ARTIFACTS / "v7text/native"


def training_inputs(folder):
    folder.mkdir()
    files = sorted((ROOT / "crates/app/src").rglob("*.rs"))
    source = b"\n".join(path.read_bytes().replace(b"\r\n", b"\n") for path in files)
    words = sorted({w for w in source.split() if w.isalpha() and 2 <= len(w) <= 9})
    rng = random.Random(2701)
    tokens = [bytes([128 + i]) for i in range(128)]

    def save(index, data):
        (folder / f"{index}.src").write_bytes(data[:2 << 20])

    save(0, source)
    save(1, b" ".join(rng.choice(tokens if rng.random() < .75 else words) for _ in range(500000)))
    save(2, b"".join(f'<sample class="{rng.choice(words)!s}">{rng.randrange(10**5)}</sample>\n'.encode()
                     for _ in range(50000)))
    save(3, b"".join(f"{rng.choice(words)!s} {rng.randrange(1 << 15)} user-{i % 2178} op={i % 20}\n".encode()
                     for i in range(60000)))
    save(4, b"".join(rng.randbytes(256) if i % 4 == 0 else bytes(256) for i in range(8000)))


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def ppmd_lock(folder):
    lock = tomllib.loads((folder / "Cargo.lock").read_text(encoding="utf8"))
    package, = [p for p in lock["package"] if p["name"] == "ppmd-turbo"]
    return package


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", default="training", help="fresh directory name below artifacts/ppmd-next")
    parser.add_argument("--lab", action="store_true", help="also compile the native v7 lab")
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9_-]+", args.out):
        parser.error("--out must be a directory name")
    if args.lab and not any((NATIVE / name).is_file() for name in ("libbsc.lib", "libbsc.a")):
        parser.error("build the native library first, see benchmarks/v7-bsc/BUILD.md")
    for key in ("RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "QF_PGO_GEN", "QF_PGO_USE", "LLVM_PROFILE_FILE"):
        if os.environ.get(key):
            parser.error(f"unset {key} before training")
    host = next(line.split()[1] for line in output("rustc", "-vV").splitlines() if line.startswith("host:"))
    tools = Path(output("rustc", "--print", "sysroot")) / "lib/rustlib" / host / "bin"
    ext = ".exe" if os.name == "nt" else ""
    prof = tools / f"llvm-profdata{ext}"
    nm = tools / f"llvm-nm{ext}"
    if not prof.is_file() or not nm.is_file():
        parser.error("install llvm-tools-preview for this Rust toolchain")
    work = ARTIFACTS / "ppmd-next" / args.out
    if work.exists():
        parser.error("choose a fresh --out name to keep earlier profiles and build caches separate")
    (work / "src").mkdir(parents=True)
    shutil.copyfile(HERE / "train.rs", work / "src/main.rs")
    training_inputs(work / "training")
    (work / "Cargo.toml").write_text("""[workspace]
[package]
name = "profile-ppmd"
version = "0.1.0"
edition = "2024"
[dependencies]
ppmd-turbo = "=0.2.3"
[profile.release]
lto = "thin"
codegen-units = 1
strip = true
""", encoding="utf8")
    wrapper = work / ("wrap" + ext)
    subprocess.run(["rustc", "--edition", "2024", HERE / "wrap.rs", "-o", wrapper], check=True, cwd=work)
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=work, check=True)
    if ppmd_lock(work) != ppmd_lock(ROOT):
        raise RuntimeError("ppmd-turbo version or checksum differs from the workspace lock")
    raw = work / "raw"
    profile = work / "app.profdata"
    gen = dict(os.environ, RUSTC_WRAPPER=str(wrapper), QF_PGO_GEN=str(raw))
    use = dict(os.environ, RUSTC_WRAPPER=str(wrapper), QF_PGO_USE=str(profile))
    flags = ["--release", "--offline", "--locked"]
    for stage, env in [("make", None), ("train", gen)]:
        subprocess.run(["cargo", "run", *flags, "--target-dir", work / stage, "--", stage],
                       cwd=work, env=env, check=True)
    subprocess.run([prof, "merge", "-o", profile, raw], check=True)
    data = output(prof, "show", "--all-functions", "--counts", profile)
    symbol, = re.findall(r"^\s*([^\s:]+13SevenZDecoder6decode):", data, re.M)
    target = work / "applied"
    cmd = ["cargo", "rustc" if args.lab else "build", *flags, "--target-dir", target]
    if args.lab:
        cmd += ["-p", "quarkfold-engine", "--features", "v7-lab", "--example", "v7_research",
                "--", "--cfg", "qfold_bsc", "-L", f"native={NATIVE}"]
    subprocess.run(cmd, cwd=ROOT if args.lab else work, env=use, check=True)

    # LLVM profile keys include the crate disambiguator. A changed Cargo profile
    # can produce a clean build while silently missing all trained symbols.
    library, = target.rglob("libppmd_turbo-*.rlib")
    if symbol not in output(nm, "--no-demangle", library).split():
        raise RuntimeError("decoder symbol differs from training, discard the build")
    print(f"Verified {symbol} in {library.name}")
    print(f"Profile SHA-256 {hashlib.sha256(profile.read_bytes()).hexdigest()}")
    if args.lab:
        print(target / "release/examples" / ("v7_research" + ext))


if __name__ == "__main__":
    main()
