"""Compare retaining two complete backups to a v6 base plus v7 increment."""
import argparse
import csv
import hashlib
from pathlib import Path
import sys
import tempfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "crates/engine/examples/v7_research"))
from compare import timed, versions


def fixtures(root, args):
    yield from versions(root, args.cache)
    for platform in ("windows", "ubuntu", "macos"):
        for stem in ("quarkfold", "quarkfold-desktop"):
            name = stem + (".exe" if platform == "windows" else "")
            base, current = root / "previous" / name, root / "current" / name
            for path, location in [(base, args.before), (current, args.after)]:
                path.parent.mkdir(exist_ok=True)
                with zipfile.ZipFile(location / f"QuarkFold-{platform}-latest.zip") as z:
                    path.write_bytes(z.read(name))
            yield current, base


def measure(args, current, base, root, writer):
    v6, v7 = args.v6.resolve(), args.v7.resolve()
    first, second, patch = (root / p for p in ("first.qfold", "second.qfold", "delta.q7lab"))
    before_bytes = base.read_bytes()
    after_bytes = current.read_bytes()
    timed([v6, "create", first, base], root)
    timed([v6, "create", second, current], root)
    timed([v7, "pack", current, patch, base], root)
    meta = [current.name, hashlib.sha256(before_bytes).hexdigest(),
            hashlib.sha256(after_bytes).hexdigest(), first.stat().st_size,
            second.stat().st_size, patch.stat().st_size]
    for i in range(5):
        for mode in (["full", "delta"] if i % 2 else ["delta", "full"]):
            with tempfile.TemporaryDirectory(dir=root) as folder:
                out = Path(folder)
                if mode == "full":
                    elapsed, peak = timed([v6, "extract", second, out / "all"], out)
                    result = out / "all" / current.name
                else:
                    restored_base = out / "old" / base.name
                    result = out / "new"
                    load, mem1 = timed([v6, "extract", first, out / "old"], out)
                    apply, mem2 = timed([v7, "unpack", patch, result, restored_base], out)
                    elapsed, peak = load + apply, max(mem1, mem2)
                    if restored_base.read_bytes() != before_bytes:
                        raise ValueError("Incorrect base")
                if result.read_bytes() != after_bytes:
                    raise ValueError("Incorrect restored version")
                if i:
                    writer.writerow([*meta, i, mode, round(elapsed, 4), peak, "yes"])
                    sys.stdout.flush()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("v6", "v7", "cache", "before", "after"):
        p.add_argument(key, type=Path)
    args = p.parse_args()
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("file base_sha256 new_sha256 compressed_base full_bytes delta_bytes run mode restore_ms peak_kib verified".split())
    with tempfile.TemporaryDirectory() as d:
        root = Path(d)
        for current, base in fixtures(root, args):
            with tempfile.TemporaryDirectory(dir=root) as folder:
                measure(args, current, base, Path(folder), writer)


if __name__ == "__main__":
    main()
