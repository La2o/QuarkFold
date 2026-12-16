"""Check full-070 sample identity and print the one-frame timing breakdown."""
from csv import DictReader
from hashlib import sha256
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
METHODS = ["prior", "current", "reset"]


def controls():
    expected = {}
    for source in ("samples-repeat", "package-one-repeat"):
        with (HERE.parent / "full-070" / (source + ".csv")).open() as f:
            for r in DictReader(f):
                if r["frames"] == "PPMd" and (source.startswith("package") or r["input"] == "xml"):
                    expected[r["input"]] = r["input_bytes"], r["input_sha256"]
    if len(expected) != 8:
        raise ValueError("Expected XML and seven PPMd source TARs")
    return expected


def report(path):
    expected = controls()
    rows = {}
    sizes = {}
    with path.open(encoding="utf-8-sig") as f:
        for r in DictReader(f):
            name, run, method = r["input"], int(r["run"]), r["method"]
            key = name, run, method
            if key in rows or r["verified"] != "yes" or run not in range(7):
                raise ValueError(key)
            if (METHODS.index(method) - run) % 3 + 1 != int(r["position"]):
                raise ValueError(f"Unexpected order {key}")
            # full-070 uses scripts/archive_trials.py's path + raw SHA-256 identity.
            filename = name if name == "xml" else name + ".tar"
            digest = sha256(f"{name}/{filename}\0".encode() + bytes.fromhex(r["sha256"]))
            if expected[name] != (r["input_bytes"], digest.hexdigest()):
                raise ValueError(f"Changed input {name}")
            size = int(r["payload_bytes"])
            if size <= 0 or sizes.setdefault(name, size) != size:
                raise ValueError(f"Inconsistent payload {name}")
            times = [int(r[k + "_ns"]) for k in ("setup", "decode", "release", "total")]
            if min(times) < 0 or sum(times[:3]) != times[3] or not times[3]:
                raise ValueError(f"Invalid times {key}")
            rows[key] = times
    if len(rows) != len(expected) * 7 * len(METHODS):
        raise ValueError("Missing runs")

    print("| Input | Prior total ms | Current total ms | Setup µs | Decode ms | Release µs | Decode share | Reset total ms |")
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for name in expected:
        prior, current, reset = [
            [rows[name, run, method] for run in range(1, 7)] for method in METHODS
        ]
        setup, decode, release, total = map(median, zip(*current))
        share = median(t[1] / t[-1] for t in current)
        print(f"| {name} | {median(t[-1] for t in prior)/1e6:.2f} | {total/1e6:.2f} | "
              f"{setup/1e3:.1f} | {decode/1e6:.2f} | {release/1e3:.1f} | {share:.2%} | "
              f"{median(t[-1] for t in reset)/1e6:.2f} |")


if __name__ == "__main__":
    report(Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "trials.csv")
