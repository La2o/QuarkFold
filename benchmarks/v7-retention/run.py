"""Measure complete two-version storage and recover every selected file."""
import argparse
import csv
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "v6-followup"))
from versions import fixtures


def measure(v7, current, base, root):
    def run(*params):
        return subprocess.run([v7, *params], check=True, stdout=subprocess.PIPE,
                              text=True, cwd=root).stdout

    first = root / "base.qfold"
    run("retain", base, root / "base")
    report = run("retain", current, root / "new", first)
    match = re.search(r"full_bytes=(\d+) delta_bytes=(\d+)", report)
    if not match:
        raise ValueError(report)
    full, delta = map(int, match.groups())
    selected, = root.glob("new.*")
    size = selected.stat().st_size
    suffix = ".q7lab" if delta < full else ".qfold"
    if selected.suffix != suffix or size != min(full, delta):
        raise ValueError(f"Wrong result for {current.name}: {report}")
    output = root / "restored"
    run("recover", selected, output, *([first] if delta < full else []))
    if current.read_bytes() != output.read_bytes():
        raise ValueError(f"Incorrect recovery for {current.name}")
    before = first.stat().st_size
    return [current.name, hashlib.sha256(base.read_bytes()).hexdigest(),
            hashlib.sha256(current.read_bytes()).hexdigest(), before, full,
            delta, suffix, size, before + size, "yes"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("v7", "cache", "before", "after"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    v7 = args.v7.resolve(strict=True)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("file base_sha256 new_sha256 compressed_base full_bytes "
                    "delta_bytes selected selected_bytes both_bytes verified".split())
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for current, base in fixtures(root, args):
            with tempfile.TemporaryDirectory(dir=root) as pair:
                writer.writerow(measure(v7, current, base, Path(pair)))


if __name__ == "__main__":
    main()
