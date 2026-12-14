"""Render default-versus-default, ZIP/7Z tuning and CPU scaling medians."""
from collections import defaultdict
import csv
from pathlib import Path
import sys

from archive_report import TITLES, mid
from native_defaults import FORMATS

INPUTS = ["calgary", "canterbury", "large"]
LABEL = dict(zip="ZIP", **{"7z": "7Z", "tar": "TAR", "tar.zst": "TAR + Zstd", "tar.br": "TAR + Brotli",
                           "tar.gz": "TAR + Gzip", "tar.xz": "TAR + XZ", "tar.lzma": "TAR + LZMA",
                           "tar.bz2": "TAR + Bzip2"})


def read(path, column, repeats, hashes):
    data = defaultdict(lambda: defaultdict(list))
    with path.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            name = row["dataset"]
            identity = row["input_bytes"], row["input_sha256"]
            if row["verified"] != "yes" or hashes.setdefault(name, identity) != identity:
                raise ValueError(f"{path}: input or verification mismatch")
            if column == "method":
                fmt, mode = row[column].split("/")
            else:
                fmt, mode = row["format"], row[column]
            key = name, fmt, row.get("preset")
            data[key][mode].append(row)
    for key, methods in data.items():
        for method, rows in methods.items():
            if sorted(int(r["run"]) for r in rows) != list(range(1, repeats+1)):
                raise ValueError(f"{path}: missing pass for {key}, {method}")
    return data


def report(root):
    hashes = {}
    native = read(root / "native.csv", "method", 3, hashes)
    cpu = read(root / "cpu.csv", "threads", 4, hashes)
    tune = read(root / "defaults.csv", "mode", 3, hashes)
    if (len(native), len(cpu), len(tune)) != (27, 6, 5):
        raise ValueError("Expected 27 default, six scaling and five tuning comparisons")
    yield "# Creation settings on Windows"
    yield ""
    yield "[Methods and conclusions](README.md) · [Default settings](native.csv) · [CPU scaling](cpu.csv) · [ZIP and 7Z changes](defaults.csv)"
    yield ""
    yield "## Program defaults"
    yield ""
    yield "Three runs per program and format. Each side used its own default compression and thread settings. All times are medians in milliseconds. Smaller byte counts and lower times are better. Percent changes compare QuarkFold with the external program. Negative means QuarkFold was smaller or faster."
    yield ""
    for name in INPUTS:
        yield f"### {TITLES[name]}"
        yield ""
        yield "| Format | QuarkFold B | External B | Size change | QuarkFold create | External create | Time change | QuarkFold extract | External extract |"
        yield "|---|---:|---:|---:|---:|---:|---:|---:|---:|"
        for fmt, external in FORMATS.items():
            cases = native[name, fmt, None]
            cells = [LABEL[fmt]]
            for key, digits in (("packed_bytes", 0), ("create_ms", 2), ("extract_ms", 2)):
                a, b = (mid(cases[app], key) for app in ["quarkfold", external])
                cells.extend([f"{a:,.{digits}f}", f"{b:,.{digits}f}"])
                if key != "extract_ms":
                    cells.append(f"{100*(a/b-1):+.2f}%")
            yield "| " + " | ".join(cells) + " |"
        yield ""
    yield "## Max CPU"
    yield ""
    yield "Four rotated trials on Silesia per setting. The normal request is eight threads and Max CPU requests 16 on this PC. Worker utilization varies. Peak working set is in MiB."
    yield ""
    yield "| Format | Preset | Normal ms | Max ms | Normal MiB | Max MiB | Normal B | Max B |"
    yield "|---|---|---:|---:|---:|---:|---:|---:|"
    for (_, fmt, preset), cases in sorted(cpu.items()):
        cells = [fmt, preset]
        for field, factor, digits in (("create_ms", 1, 2), ("create_peak_kib", 1024, 1), ("packed_bytes", 1, 0)):
            cells.extend(f"{mid(cases[m], field)/factor:,.{digits}f}" for m in ("normal", "max"))
        yield "| " + " | ".join(cells) + " |"
    yield ""
    yield "## New creation defaults"
    yield ""
    yield "Three rotated trials per setting, eight requested threads. Previous is the development build before the default changes. Fast is an explicit override on the new build. Both .bin files are synthetic. The text file is a 64 MiB prefix of enwik9."
    yield ""
    yield "| Input | Format | Previous ms | New ms | Fast ms | Previous B | New B | Fast B |"
    yield "|---|---|---:|---:|---:|---:|---:|---:|"
    for (name, fmt, _), cases in tune.items():
        cells = [TITLES.get(name, name), fmt]
        for field, digits in (("create_ms", 2), ("packed_bytes", 0)):
            cells.extend(f"{mid(cases[m], field):,.{digits}f}" for m in ("baseline", "default", "fast"))
        yield "| " + " | ".join(cells) + " |"


if __name__ == "__main__":
    root = Path(sys.argv[1])
    (root / "TABLES.md").write_text("\n".join(report(root)) + "\n", encoding="utf-8", newline="\n")
