"""Exercise the release CLI and optionally test its output with QuarkFold 0.4.0."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile


def run(cli, work, *args, reject=False):
    result = subprocess.run([cli, *args], cwd=work, capture_output=True)
    if (result.returncode != 0) != reject:
        raise RuntimeError(f"{cli} {args} exited {result.returncode}: {result.stderr!r}")


def check_restore(cli, work, archive, name, expected, member=None):
    dest = work / name
    flags = ["--select", member] if member else []
    run(cli, work, "extract", archive, dest, *flags)
    actual = {p.relative_to(dest).as_posix(): p.read_bytes()
              for p in dest.rglob("*") if p.is_file()}
    if actual != expected:
        raise ValueError(f"{archive} failed path or content comparison in {dest}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=Path("target/release") /
                        ("quarkfold.exe" if os.name == "nt" else "quarkfold"))
    parser.add_argument("--previous", type=Path, help="QuarkFold 0.4.0 CLI")
    args = parser.parse_args()
    cli = args.cli.resolve(strict=True)
    previous = args.previous.resolve(strict=True) if args.previous else None
    shared = hashlib.shake_256(b"QuarkFold").digest(131072)
    member = "sample/copy.bin"
    files = {"sample/base.bin": shared, member: shared, "sample/empty": b"",
             "sample/data.txt": b"ACGTTACA" * 16384}
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "sample").mkdir()
        for path, data in files.items():
            (work / path).write_bytes(data)
        for name, flags, version in [
            ("default", [], 6), ("small", ["--preset", "small"], 6),
            ("v5", ["--v5"], 5), ("indexed", ["--indexed"], 5),
            ("legacy", ["--legacy"], 2),
        ]:
            archive = name + ".qfold"
            run(cli, work, "create", archive, "sample", *flags)
            if (work / archive).read_bytes()[:8] != b"QFAR\r\n\x1a" + bytes([version]):
                raise ValueError(f"Expected QFold v{version} in {archive}")
            run(cli, work, "test", archive)
            check_restore(cli, work, archive, name, files)
            if version >= 5:
                check_restore(cli, work, archive, name + "-selected", {member: shared}, member)
            if name == "default":
                # Indexed previews share the v6 payload layout and use a distinct magic.
                preview = "preview.q6lab"
                (work / preview).write_bytes(b"Q6LAB\r\n\x02" + (work / archive).read_bytes()[8:])
                run(cli, work, "test", preview)
                check_restore(cli, work, preview, "preview", files)
            if previous:
                run(previous, work, "test", archive, reject=version == 6)
                if version < 6:
                    check_restore(previous, work, archive, name + "-previous", files)
            print(f"Verified {archive} (v{version})")
        run(cli, work, "create", "invalid.qfold", "sample", "--v5", "--legacy", reject=True)
        run(cli, work, "create", "invalid.q6lab", "sample", reject=True)
        if any(work.glob("invalid.*")):
            raise ValueError("Rejected creation left an archive")


if __name__ == "__main__":
    main()
