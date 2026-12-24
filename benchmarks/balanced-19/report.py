"""Rebuild the Balanced comparison from verified, path-free trial rows."""

import csv
from pathlib import Path
from statistics import median
import sys

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT.parent / "unique-v6"))
import details
import summary

PREVIOUS = "qfold-old"
CANDIDATE = "qfold"
SORTED = "7z-type"
LABELS = {"backup": "Backup", "mixed": "Mixed files", "holdout": "Held-out data",
          "mozilla": "Mozilla", "webster": "Webster", **details.LABEL}
EIGHT = {"backup", "mixed", "silesia", "holdout"}
CASES = {(d, 1) for d in LABELS if d != "holdout"} | {(d, 8) for d in EIGHT}
REPEATS = {(d, 1) for d in ("mozilla", "webster", "mixed")} | {(d, 8) for d in EIGHT}
EXTENDED = REPEATS | {("backup", 1), ("silesia", 1)}


def check(ok, context):
    if not ok:
        raise ValueError(f"Inconsistent trial data for {context}")


def load_csv(path):
    with path.open(encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, strict=True))


def write_csv(name, rows):
    with (ROOT / name).open("w", encoding="utf-8", newline="") as f:
        summary.write(f, rows)


def aggregate(folder, cases, rounds, methods, inventory, sizes):
    records = []
    for dataset, n in sorted(cases):
        path = ROOT / folder / f"{dataset}-{n}.csv"
        trials = list(summary.read([path]))
        check(len(trials) == (1 + rounds) * len(methods), path)
        initial = [row["method"] for row in trials if row["round"] == 0]
        check(set(initial) == methods, path)
        for i in range(rounds + 1):
            group = [r for r in trials if r["round"] == i]
            shift = max(0, i - 1) // 2
            order = initial[shift:] + initial[:shift]
            if i and i % 2 == 0:
                order.reverse()
            check([r["method"] for r in group] == order, path)
            for pos, row in enumerate(group, 1):
                check((row["dataset"], row["cpus"], row["position"]) == (dataset, n, pos), path)
                check((row["files"], row["input_bytes"]) == inventory[dataset], path)
                if row["method"] in (PREVIOUS, CANDIDATE):
                    key = dataset, n, row["method"]
                    check(sizes.setdefault(key, row["archive_bytes"]) == row["archive_bytes"], path)
        records.extend(trials)
    write_csv(f"{'summary' if folder == 'main' else folder}.csv", list(summary.summarize(records)))
    print(folder, len(records), "verified,", rounds * len(methods) * len(cases), "timed")


def restore_results(inventory, sizes):
    results = {}
    for dataset, n in sorted(CASES):
        results.update(restore_pair(inventory, sizes, dataset, n, "fixed", 10))
    write_csv("fixed.csv", list(results.values()))
    print("fixed", len(CASES) * 22, "verified,", len(CASES) * 20, "timed")
    for dataset, n in sorted(EXTENDED):
        results.update(restore_pair(inventory, sizes, dataset, n, "confirm", 30))
    write_csv("restore.csv", list(results.values()))
    print("confirm", len(EXTENDED) * 62, "verified,", len(EXTENDED) * 60, "timed")
    return results


def restore_pair(inventory, sizes, dataset, n, folder, rounds):
    path = ROOT / folder / f"{dataset}-{n}.csv"
    results = []
    rows = load_csv(path)
    check(len(rows) == 2 * (rounds + 1), path)
    for reader, method in (("balanced-old", PREVIOUS), ("balanced-new", CANDIDATE)):
        trials = [r for r in rows if r["reader"] == reader]
        check([int(r["round"]) for r in trials] == list(range(rounds + 1)), path)
        for r in trials:
            check(int(r["position"]) == 1 + (int(r["round"]) + (method == CANDIDATE)) % 2, path)
            check((int(r["files"]), int(r["input_bytes"])) == inventory[dataset], path)
            check(r["verified"] == "yes" and int(r["threads"]) == n, path)
            check(int(r["archive_bytes"]) == sizes[dataset, n, method], path)
            check(all(float(r[k]) > 0 for k in ("restore_ms", "cpu_ms", "peak_kib")), path)
        stats = {k: median(float(r[k]) for r in trials[1:])
                 for k in ("restore_ms", "cpu_ms", "peak_kib")}
        results.append(dict(dataset=dataset, cpus=n, method=method, verified="yes", runs=rounds, **stats,
                            mib_s=inventory[dataset][1] * 1000 / 2**20 / stats["restore_ms"]))
    return {(dataset, n, r["method"]): r for r in results}


def cross_reads(inventory, sizes):
    # Hold one writer fixed to isolate reader differences, and vice versa.
    results = []
    for d, n in sorted(EXTENDED):
        path = ROOT / "cross" / f"{d}-{n}.csv"
        rows = load_csv(path)
        check(len(rows) == 36, path)
        for reader in ("old", "new"):
            for writer in ("old", "new"):
                name = f"balanced-{reader}"
                if writer != reader:
                    name += f"-on-{writer}"
                trials = [row for row in rows if row["reader"] == name]
                check([int(r["round"]) for r in trials] == list(range(9)), path)
                method = PREVIOUS if writer == "old" else CANDIDATE
                for r in trials:
                    check(r["verified"] == "yes" and int(r["threads"]) == n, path)
                    check((int(r["files"]), int(r["input_bytes"])) == inventory[d], path)
                    check(int(r["archive_bytes"]) == sizes[d, n, method], path)
                    check(all(float(r[k]) > 0 for k in ("restore_ms", "cpu_ms", "peak_kib")), path)
                check(sorted(int(r["position"]) for r in trials[1:]) == [1, 1, 2, 2, 3, 3, 4, 4], path)
                stats = {k: median(float(r[k]) for r in trials[1:])
                         for k in ("restore_ms", "cpu_ms", "peak_kib")}
                results.append(dict(dataset=d, cpus=n, writer=writer, reader=reader, runs=8, **stats))
    write_csv("cross.csv", results)
    print("cross", len(results) * 9, "verified,", len(results) * 8, "timed")


def report():
    inventory = {r["dataset"]: (int(r["files"]), int(r["bytes"]))
                 for r in load_csv(ROOT / "inventory.csv")}
    check(len(inventory) == 11 and sum(c for c, _ in inventory.values()) == 782
          and sum(s for _, s in inventory.values()) == 897059856, "inventory")
    inventory.update(mozilla=(1, 51220480), webster=(1, 41458703))
    sizes = {}
    methods = {PREVIOUS, CANDIDATE, SORTED, "7z", "rar", "zstd", "lz4", "zip", "snappy"}
    aggregate("main", CASES, 2, methods, inventory, sizes)
    aggregate("repeats", REPEATS, 6, {PREVIOUS, CANDIDATE, "snappy"}, inventory, sizes)
    fixed = restore_results(inventory, sizes)
    cross_reads(inventory, sizes)
    details.LABEL.update(LABELS)
    details.NAME[PREVIOUS] = "QFold 0.15.0"
    details.NAME[CANDIDATE] = "QFold candidate"
    cases = dict(details.groups(ROOT / "summary.csv"))
    repeats = dict(details.groups(ROOT / "repeats.csv"))
    top = [
        "# Balanced compared with 0.15.0",
        "[Study notes](README.md) · [Two-run medians](summary.csv) · [Six-run medians](repeats.csv) · [Fixed restores](restore.csv)",
        "Archive change is candidate minus release. Positive speed changes mean faster. "
        "Creation uses six timed runs where available and two elsewhere. "
        "Extraction uses 30 timed full restores per archive on the nine extended cases and ten on the rest. "
        "All times below are medians. Peak memory is the median of process peaks.",
        "| Dataset | CPUs | Archive change (bytes) | Create MiB/s | Change | Restore ms, old → new | Restore MiB/s | Change | Peak MiB, create / restore |\n"
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    rows = []
    for (d, n), case in cases.items():
        group = repeats.get((d, n), case)
        new, old = group[CANDIDATE], group[PREVIOUS]
        a, b = fixed[d, n, PREVIOUS], fixed[d, n, CANDIDATE]
        folder = "confirm" if (d, n) in EXTENDED else "fixed"
        rows.append(
            f"| [{LABELS[d]}]({folder}/{d}-{n}.csv) | {n} | {new['archive_bytes']-old['archive_bytes']:+,.0f} "
            f"| {new['create_mib_s']:.2f} | {new['create_mib_s']/old['create_mib_s']-1:+.1%} "
            f"| {a['restore_ms']:.2f} → {b['restore_ms']:.2f} | {b['mib_s']:.2f} "
            f"| {b['mib_s']/a['mib_s']-1:+.1%} | {new['create_kib']/1024:.1f} / {b['peak_kib']/1024:.1f} |"
        )
    top[-1] += "\n" + "\n".join(rows)
    top.extend(["## All methods",
                "These tables use the same two timed runs per setting, after warmup. "
                "✅ marks the best score in each column among current methods. The release is a reference. "
                "One-CPU tests shared the host with other datasets. Close timing differences can reverse on repeat. "
                "TAR filter memory can omit other processes in the pipeline."])
    for (d, n), case in cases.items():
        count, size = inventory[d]
        top.extend([f"### {LABELS[d]} · {n} CPU{'s' if n > 1 else ''}",
                    f"{count} file{'s' if count > 1 else ''} · {size:,} bytes · [Raw runs](main/{d}-{n}.csv)",
                    details.table(case)])
    (ROOT / "RESULTS.md").write_text("\n\n".join(top) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    report()
