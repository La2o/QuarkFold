"""Check the paired restore CSVs and print the Markdown tables for this report."""

import csv
from pathlib import Path
from statistics import median

NAMES = {"balanced-old": "Previous Balanced", "balanced-new": "Balanced",
         "small-old": "Previous Small", "small-new": "Small", "7z-ultra": "7-Zip Ultra"}


def read(stem):
    with Path(__file__).with_name(stem + ".csv").open(encoding="utf8") as f:
        rows = list(csv.DictReader(f))
    assert all(r["verified"] == "yes" and r.get("threads", "1") == "1" for r in rows)
    return rows


def summarize(rows, order, rounds, column):
    assert len(rows) == (rounds + 1) * len(order)
    assert {r[column] for r in rows} == set(order)
    assert len({(r["input_bytes"], r["files"]) for r in rows}) == 1
    for i in range(rounds + 1):
        positions = [int(r["position"]) for r in rows if int(r["round"]) == i]
        assert sorted(positions) == list(range(1, len(order) + 1))
    data = {}
    for key in order:
        group = [r for r in rows if r[column] == key]
        assert sorted(int(r["round"]) for r in group) == list(range(rounds + 1))
        assert len({r["archive_bytes"] for r in group}) == 1
        measured = [r for r in group if int(r["round"]) > 0]
        ms = median(float(r["restore_ms"]) for r in measured)
        rss = median(int(r["peak_kib"]) for r in measured) / 1024
        data[key] = (int(group[0]["archive_bytes"]), ms, rss)
    return data


def check(value, lowest):
    return "✅ " if value == lowest else ""


def full(stem, rounds):
    rows = read(stem)
    data = summarize(rows, NAMES, rounds, "reader")
    assert data["balanced-new"][0] == data["balanced-old"][0]
    assert data["small-new"][0] <= data["small-old"][0]
    current = [v for k, v in data.items() if not k.endswith("-old")]
    smallest = min(v[0] for v in current)
    fastest = min(v[1] for v in current)
    print("| Reader | Archive bytes | Restore ms | MiB/s | Peak MiB |")
    print("|---|---:|---:|---:|---:|")
    for key, (size, ms, rss) in data.items():
        speed = int(rows[0]["input_bytes"]) / 1048.576 / ms
        s = check(size, smallest) if not key.endswith("-old") else ""
        t = check(ms, fastest) if not key.endswith("-old") else ""
        print(f"| {NAMES[key]} | {s}{size:,} | {ms:,.2f} | {t}{speed:,.2f} | {rss:.2f} |")
    print()


def groups():
    rows = read("group")
    order = ["previous", "small", "balanced", "ultra"]
    total = files = 0
    print("| Folder | Previous Small MB | Small MB | Balanced MB | Ultra MB | Previous Small ms | Small ms | Balanced ms | Ultra ms |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for name in sorted({r["group"] for r in rows}):
        subset = [r for r in rows if r["group"] == name]
        stats = summarize(subset, order, 4, "method")
        assert stats["small"][0] <= stats["previous"][0]
        total += int(subset[0]["input_bytes"])
        files += int(subset[0]["files"])
        cols = [name]
        for i, scale in [(0, 1_000_000), (1, 1)]:
            best = min(stats[k][i] for k in order[1:])
            for k in order:
                value = stats[k][i]
                mark = check(value, best) if k != "previous" else ""
                cols.append(f"{mark}{value / scale:,.2f}")
        print("| " + " | ".join(cols) + " |")
    mix = read("mix")[0]
    assert total == int(mix["input_bytes"]) and files == int(mix["files"])


def repeat(stem, opponent):
    rows = read(stem)
    methods = ["small", opponent]
    stats = summarize(rows, methods, 10, "method")
    for name, values in stats.items():
        print(name, "median ms", round(values[1], 3))
    times = {(r["method"], int(r["round"])): float(r["restore_ms"]) for r in rows}
    print("Small won", sum(times["small", i] < times[opponent, i] for i in range(1, 11)),
          "of ten pairs")


if __name__ == "__main__":
    full("mix", 3)
    full("silesia", 5)
    groups()
    repeat("notes", "ultra")
    repeat("numpy", "previous")
