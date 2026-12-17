"""Check creation and restore logs against the published Compact and planner measurements."""

import argparse
import csv
import math
from collections import defaultdict
from pathlib import Path
from statistics import median

from create import HERE, prior
from prepare import reference
from read import METHODS

RESULTS = HERE


def rows(file):
    with (RESULTS / (file + ".csv")).open(encoding="utf8", newline="") as stream:
        return list(csv.DictReader(stream))


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def stats(r):
    ms, peak = float(r["ms"]), int(r["peak_kib"])
    require(math.isfinite(ms) and ms > 0 and peak > 0 and r["verified"] == "yes", "bad measurement")
    return ms, peak / 1024


def check():
    refs = prior()
    old = reference()
    cases = sorted(refs, key=lambda k: -int(refs[k]["bytes"]))
    base = {}
    for r in rows("compact"):
        k = r["group"], r["input"]
        ref = refs[k]
        require(
            k not in base
            and r["method"] == "compact"
            and r["bytes"] == ref["bytes"]
            and r["archive_bytes"] == ref["previous"]
            and r["archive_sha256"] == ref["previous_sha256"],
            "bad Compact pass",
        )
        base[k] = stats(r)
    require(len(base) == len(refs) == 43, "missing Compact passes")
    plans = defaultdict(list)
    final = {}
    for r in rows("plan"):
        k = r["group"], r["input"]
        m = r["method"]
        ref = refs[k]
        seq = plans[k, m]
        count = len(seq)
        order = ("old", "new") if (cases.index(k) + count) % 2 == 0 else ("new", "old")
        require(
            int(r["round"]) == count
            and int(r["position"]) == order.index(m) + 1
            and r["bytes"] == ref["bytes"]
            and 0 < int(r["archive_bytes"]) <= int(ref["previous"])
            and len(bytes.fromhex(r["archive_sha256"])) == 32,
            "bad planning pass",
        )
        seq.append((*stats(r), int(r["archive_bytes"]), r["archive_sha256"]))
        if m == "new":
            require(
                (r["archive_bytes"], r["archive_sha256"])
                == (ref["planned"], ref["planned_sha256"]),
                "revised plan differs from pinned output",
            )
        if m == "new" and count == 3:
            final[k] = r["archive_bytes"], r["archive_sha256"]
    require(
        len(plans) == 86 and all(len(plans[k, m]) == 4 for k in refs for m in ("old", "new")),
        "missing planner trials",
    )
    data = defaultdict(list)
    for i, file in enumerate(("windows", "repeat", "confirm", "other", "other-confirm")):
        seen = defaultdict(int)
        order = METHODS[::-1] if i else METHODS
        for r in rows(file):
            k = r["group"], r["input"]
            m = r["method"]
            n = seen[k, m]
            ref = refs[k]
            sz = old[*k, "7z"]
            expected = {
                "new": final[k],
                "previous": (ref["planned"], ref["planned_sha256"]),
                "7z": (sz["archive_bytes"], sz["archive_sha256"]),
            }
            require(
                (r["archive_bytes"], r["archive_sha256"]) == expected[m]
                and int(r["round"]) == n
                and int(r["position"]) == (order.index(m) - max(0, n - 1)) % 3 + 1,
                "bad extraction",
            )
            seen[k, m] += 1
            ms, peak = stats(r)
            if n:
                data[k, m].append((ms, peak, int(r["archive_bytes"])))
        require(
            seen
            == {(k, m): 7 for k in refs if not i or (k[0] == "full") == (i <= 2) for m in METHODS},
            "missing extraction samples",
        )
    require(all(int(final[k][0]) <= int(refs[k]["planned"]) for k in refs), "planned archive grew")
    return refs, base, plans, data


def report():
    refs, base, plans, data = check()
    lines = [
        "# V7 creation and single-thread extraction",
        "",
        "[Method](README.md) · [Compact](compact.csv) · [Planning](plan.csv) · [Main](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv) · [Other groups](other.csv) · [Other confirmation](other-confirm.csv)",
        "",
        "Creation estimates add one measured Compact pass and the median of three planning passes per file. Each time is the sum of individual elapsed times. Four files can overlap. Peak MiB is the maximum per-file median peak working set across stages. Extraction uses one logical CPU. Each archive contains one file. The extra TARs restore as single files.",
        "",
    ]
    for group, label in [
        ("full", "Full Silesia"),
        ("single", "Single-frame inputs"),
        ("extra", "Additional TARs"),
    ]:
        keys = sorted(k for k in refs if k[0] == group)
        total = sum(int(refs[k]["bytes"]) for k in keys)

        def metric(k, m, j):
            return median(t[j] for t in plans[k, m][1:])

        first = sum(base[k][0] for k in keys)
        lines.extend(
            [
                "## " + label,
                "",
                f"The common initial compression pass took {first / 1000:.3f} s summed across files.",
                "",
                "| Planner | Plan s | Estimated total s | Plan peak MiB | Overall peak MiB |",
                "| --- | ---: | ---: | ---: | ---: |",
            ]
        )
        for m in ("old", "new"):
            run = sum(metric(k, m, 0) for k in keys)
            peak = max(metric(k, m, 1) for k in keys)
            lines.append(
                f"| {m} | {run / 1000:.3f} | {(first + run) / 1000:.3f} | {peak:.2f} | {max(peak, max(base[k][1] for k in keys)):.2f} |"
            )
        lines.extend(
            [
                "",
                "| Reader | Archive bytes | Extraction ms | MiB/s | Peak MiB |",
                "| --- | ---: | ---: | ---: | ---: |",
            ]
        )

        def time(k, m, span=slice(None)):
            return median(t[0] for t in data[k, m][span])

        sizes = [sum(data[k, m][0][2] for k in keys) for m in METHODS]
        times = [sum(time(k, m) for k in keys) for m in METHODS]
        for m, size, ms in zip(METHODS, sizes, times, strict=True):
            peak = max(median(t[1] for t in data[k, m]) for k in keys)
            s = "✅ " if size == min(sizes) else ""
            t = "✅ " if ms == min(times) else ""
            lines.append(
                f"| {m} | {s}{size:,} | {ms:,.2f} | {t}{total * 1000 / ms / (1 << 20):.2f} | {peak:.2f} |"
            )
        lines.extend(
            [
                "",
                "| Run | Previous ms | New ms | 7-Zip ms | Throughput change |",
                "| --- | ---: | ---: | ---: | ---: |",
            ]
        )
        for i in range(3):
            a, b, c = (sum(time(k, m, slice(6 * i, 6 * i + 6)) for k in keys) for m in METHODS)
            lines.append(f"| {i + 1} | {a:.2f} | {b:.2f} | {c:.2f} | {a / b - 1:+.2%} |")
        lines.extend(
            [
                "",
                "| Input | Old plan ms | New plan ms | Old extract ms | New extract ms | 7-Zip ms | Throughput change |",
                "| --- | ---: | ---: | ---: | ---: | ---: | ---: |",
            ]
        )
        for k in keys:
            a, b, c = (time(k, m) for m in METHODS)
            lines.append(
                f"| {k[1]} | {metric(k, 'old', 0):.2f} | {metric(k, 'new', 0):.2f} | {a:.2f} | {b:.2f} | {c:.2f} | {a / b - 1:+.2%} |"
            )
        lines.append("")
    return "\n".join(lines)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--data", type=Path, default=HERE, help="directory containing all seven CSVs")
    RESULTS = p.parse_args().data
    (RESULTS / "RESULTS.md").write_text(report(), encoding="utf8", newline="\n")
