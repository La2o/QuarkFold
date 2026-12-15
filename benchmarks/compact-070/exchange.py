"""Exchange QFold archives and lab patches across operating systems in a shared folder."""
import argparse
from hashlib import sha256
from pathlib import Path
import subprocess
import tempfile


def compare(src, dst, selected=None):
    expected = {p.relative_to(src) for p in src.rglob("*") if p.is_file()}
    if selected:
        expected = {selected}
    actual = {p.relative_to(dst) for p in dst.rglob("*") if p.is_file()}
    if not expected or expected != actual:
        raise ValueError("Restored paths differ")
    for path in expected:
        if (src / path).read_bytes() != (dst / path).read_bytes():
            raise ValueError(f"Restored contents differ for {path}")
    print("Verified", len(expected), "file(s)", selected or "in full")


def exchange(cli, lab, source, old, new, folder, create):
    if create:
        folder.mkdir()
    for preset in ("small", "balanced"):
        archive = folder / f"{preset}.qfold"
        if create:
            subprocess.run([cli, "create", archive, source.name, "--preset", preset, "--threads", "8"],
                           cwd=source.parent, check=True)
        else:
            target = max((p for p in source.rglob("*") if p.is_file()), key=lambda p: p.stat().st_size)
            for choice in (None, target.relative_to(source)):
                with tempfile.TemporaryDirectory() as tmp:
                    dst = Path(tmp) / "out"
                    args = ["--select", (Path(source.name) / choice).as_posix()] if choice else []
                    subprocess.run([cli, "extract", archive, dst, *args], check=True)
                    if [p.name for p in dst.iterdir()] != [source.name]:
                        raise ValueError("Unexpected top-level paths")
                    compare(source, dst / source.name, choice)
    base = folder / "previous.qfold"
    patch = folder / "patch.q7lab"
    if create:
        subprocess.run([lab, "retain", old, base.with_suffix("")], check=True)
        subprocess.run([lab, "retain", new, patch.with_suffix(""), base], check=True)
        if not patch.is_file():
            raise ValueError("Choose two versions that produce an incremental patch")
    else:
        with tempfile.TemporaryDirectory() as tmp:
            restored = Path(tmp) / "restored.bin"
            report = subprocess.check_output([lab, "recover", patch, restored, base])
            if b"reader=stream" not in report or restored.read_bytes() != new.read_bytes():
                raise ValueError("Patch did not restore correctly via scheduled recovery")
            print("Verified streamed patch", sha256(restored.read_bytes()).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("create", "check"))
    for name in ("cli", "lab", "source", "old", "new", "folder"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    exchange(args.cli.resolve(), args.lab.resolve(), args.source.resolve(),
             args.old.resolve(), args.new.resolve(), args.folder.resolve(), args.operation == "create")
