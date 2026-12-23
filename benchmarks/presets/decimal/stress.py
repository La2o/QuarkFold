"""Compare v6 writers on repeat distances that can favor unshuffled decimals."""

import argparse
import csv
from pathlib import Path
import random
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "v6-serial" / "balanced"))
from frames import audit


def run(args):
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("width", "period_records", "workers", "before_bytes", "after_bytes",
                     "frames", "smaller_frames", "verified"))
    size = 10 << 20
    for width in (6, 7, 8, 10, 12, 16):
        rng = random.Random(width)
        records = b"".join(
            f"{4:0{width - 5}}.{rng.randrange(1000):03} ".encode("ascii")
            for _ in range(300_000)
        )
        for period in (100, 1000, 5000, 10_000, 20_000, 60_000, 300_000):
            chunk = records[:period * width]
            data = (chunk * (size // len(chunk) + 1))[:size]
            with tempfile.TemporaryDirectory(dir=args.work) as temp:
                root = Path(temp)
                source = root / "numbers"
                source.write_bytes(data)
                before, after = root / "old.qfold", root / "new.qfold"
                flags = ["--threads", str(args.threads)]
                for cli, dest in ((args.before, before), (args.after, after)):
                    subprocess.run([cli, "create", dest, source, "--preset", "balanced", *flags],
                                   check=True, stdout=subprocess.DEVNULL)
                counts = audit(before, after)
                out = root / "out"
                subprocess.run([args.before, "extract", after, out, *flags],
                               check=True, stdout=subprocess.DEVNULL)
                if (out / source.name).read_bytes() != data:
                    raise ValueError(f"Incorrect restore for {width=}, {period=}")
                writer.writerow((width, period, args.threads, before.stat().st_size,
                                 after.stat().st_size, counts["frames"],
                                 counts["smaller_frames"], "yes"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("before", "after", "work"):
        parser.add_argument(f"--{name}", type=lambda p: Path(p).resolve(strict=True), required=True)
    parser.add_argument("--threads", type=int, default=1)
    run(parser.parse_args())
