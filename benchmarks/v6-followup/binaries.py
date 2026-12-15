"""V7 update tests on the 0.4 and 0.5 release build artifacts, treated as data."""
import argparse
import csv
import hashlib
from pathlib import Path
import sys
import tempfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "crates/engine/examples/v7_research"))
from compare import trial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("v6", "v7", "before", "after"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("platform file base_sha256 sha256 base_bytes input_bytes mode run position "
                     "archive_bytes create_ms restore_ms create_peak_kib restore_peak_kib "
                     "dictionary_bytes trained_raw exact_raw patch_raw retained_bytes verified").split())
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for platform in ("windows", "ubuntu", "macos"):
            for stem in ("quarkfold", "quarkfold-desktop"):
                name = stem + (".exe" if platform == "windows" else "")
                base, current = root / "base.bin", root / name
                for path, location in [(base, args.before), (current, args.after)]:
                    with zipfile.ZipFile(location / f"QuarkFold-{platform}-latest.zip") as z:
                        path.write_bytes(z.read(name))
                info = [platform, name, hashlib.sha256(base.read_bytes()).hexdigest(),
                        hashlib.sha256(current.read_bytes()).hexdigest(),
                        base.stat().st_size, current.stat().st_size]
                modes = ["v6", "v7", "exact", "incremental"]
                for i in range(5):
                    for pos, mode in enumerate(modes, 1):
                        with tempfile.TemporaryDirectory(dir=root) as tmp:
                            row = trial(args.v6.resolve(), args.v7.resolve(), current, base,
                                        mode, Path(tmp), False, True)
                        if i:
                            extra = info[4] if mode in ("exact", "incremental") else 0
                            writer.writerow([*info, mode, i, pos, *row, row[0] + extra, "yes"])
                    modes = modes[1:] + modes[:1]


if __name__ == "__main__":
    main()
