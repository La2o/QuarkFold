"""Rebuild the paired restore tables. Each row must be a verified fresh process."""
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent


def trials(file, keys, method, methods, rounds):
    groups = defaultdict(lambda: defaultdict(list))
    with (HERE / file).open(encoding="utf8", newline="") as f:
        for r in csv.DictReader(f):
            if r["verified"] != "yes":
                raise ValueError(f"Unverified restore in {file}")
            groups[tuple(r[k] for k in keys)][r[method]].append(r)
    for name, group in groups.items():
        if set(group) != set(methods):
            raise ValueError((file, name, "missing methods"))
        identity = set()
        paired = set()
        for label, records in group.items():
            if sorted(int(r["round"]) for r in records) != list(range(rounds + 1)):
                raise ValueError((file, name, label, "incomplete rotation"))
            for r in records:
                identity.add((r["bytes"], r["sha256"]))
                if label not in ("v6-fast", "7z", "v6-fast-parallel", "7z-parallel"):
                    paired.add((r["archive_bytes"], r["archive_sha256"]))
            if len({(r["archive_sha256"], r["archive_bytes"]) for r in records}) != 1:
                raise ValueError("Archive changed")
            group[label] = [r for r in records if int(r["round"])]
            positions = sorted(int(r["position"]) for r in group[label])
            width = len(methods) if method == "reader" else 4
            if positions != sorted(list(range(1, width + 1)) * (rounds // width)):
                raise ValueError("Unbalanced positions")
        for label in group:
            if label.endswith("-parallel"):
                serial = group[label.removesuffix("-parallel")][0]
                if group[label][0]["archive_sha256"] != serial["archive_sha256"]:
                    raise ValueError((file, name, "different serial and parallel archives"))
        if len(identity) != 1 or len(paired) != 1:
            raise ValueError((file, name, "unmatched inputs or archives"))
    return groups


def mid(records, key):
    return median(float(r[key]) for r in records)


def balanced(host):
    print("### Balanced · one directory archive per workload\n")
    print("| Input | Workers | Bytes packed | Verify ms | Extract ms | Extract MiB/s | Peak MiB |")
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    suffixes = {"windows": ["", "-repeat", "-original"], "linux": ["", "-repeat"],
                "wsl": ["-repeat", "-original"]}
    for suffix in suffixes[host]:
        file = host + suffix + ".csv"
        data = trials(file, ("dataset", "workers"), "reader", ["before", "after"], 24 if suffix else 8)
        if len(data) != (1 if suffix else 8):
            raise ValueError(file)
        for (name, workers), group in data.items():
            a, b = group["before"], group["after"]
            mib = int(a[0]["bytes"]) / 2**20
            packed = int(a[0]["archive_bytes"])
            cells = []
            for key, scale in (("test_ms", 1), ("extract_ms", 1), ("speed", 1), ("extract_peak_kib", 1024)):
                values = [1000 * mib / mid(g, "extract_ms") if key == "speed" else mid(g, key) / scale
                          for g in (a, b)]
                cells.append(" → ".join(f"{n:,.2f}" for n in values))
            label = name + {"": "", "-repeat": " repeat", "-original": " vs original"}[suffix]
            print(f"| [{label}]({file}) | {workers} | {packed:,} | " + " | ".join(cells) + " |")
    print()


def compact(host):
    print("### Compact · one archive per Silesia file\n")
    methods = {"v6-fast": "v6 Fast", "previous": "Previous Compact", "compact": "Compact",
               "7z": "7-Zip LZMA2 level 9"}
    file = host + "-compact.csv"
    data = trials(file, ("input",), "method", list(methods) + [m + "-parallel" for m in methods], 4)
    if len(data) != 12:
        raise ValueError(file)
    print(f"[Raw trials]({file})\n")
    for mode in ("-parallel", ""):
        print("| " + ("Parallel" if mode else "Serial") + " | Bytes packed | Extract ms | MiB/s | Peak MiB |")
        print("| --- | ---: | ---: | ---: | ---: |")
        rows = []
        for m, name in methods.items():
            samples = [g[m + mode] for g in data.values()]
            size = sum(int(s[0]["archive_bytes"]) for s in samples)
            ms = sum(mid(s, "ms") for s in samples)
            speed = sum(int(s[0]["bytes"]) for s in samples) / 2**20 * 1000 / ms
            peak = max(mid(s, "peak_kib") for s in samples) / 1024
            rows.append((name, size, ms, speed, peak))
        best = [op(col) for op, col in zip((min, min, max, min), list(zip(*rows))[1:])]
        for label, *values in rows:
            cells = [("✅ " if v == b else "") + (f"{v:,}" if i == 0 else f"{v:,.2f}")
                     for i, (v, b) in enumerate(zip(values, best))]
            print("| " + label + " | " + " | ".join(cells) + " |")
        print()
    print("| Parallel Compact | Previous ms | Current ms | Change in time | Previous MiB | Current MiB |")
    print("| --- | ---: | ---: | ---: | ---: | ---: |")
    for (name,), g in sorted(data.items()):
        old, new = g["previous-parallel"], g["compact-parallel"]
        a, b = mid(old, "ms"), mid(new, "ms")
        print(f"| {name} | {a:.2f} | {b:.2f} | {b/a-1:+.1%} | "
              f"{mid(old, 'peak_kib')/1024:.2f} | {mid(new, 'peak_kib')/1024:.2f} |")
    if host != "linux":
        print()


if __name__ == "__main__":
    print("# Fixed-archive extraction trials\n")
    print("[Method and limitations](README.md) · Paired columns show previous → current. "
          "Lower time, memory and size are better. Higher throughput is better.\n")
    for host, label in (("windows", "Windows 11"), ("wsl", "Ubuntu 24.04 in WSL 2"),
                        ("linux", "Hosted Ubuntu 24.04")):
        print("## " + label + "\n")
        balanced(host)
        if host != "wsl":
            compact(host)
