"""Validate all inputs, archive sizes, checks, sample counts and rotation."""

import csv
from collections import defaultdict
from math import isfinite
from statistics import median

from bench import METHODS
from prepare import HERE, reference

LABELS = ["Compact", "New reader, old archives", "Planned", "7-Zip"]


def read(path):
    with path.open(encoding="utf8", newline="") as stream:
        return list(csv.DictReader(stream))


def require(condition, msg):
    if not condition:
        raise ValueError(msg)


def load(folder):
    refs = reference()
    manifests = read(folder / "plans.csv")
    plans = {(r["group"], r["input"]): r for r in manifests}
    require(
        len(plans) == len(manifests) == 43 and set(plans) == {(g, n) for g, n, _ in refs},
        "incomplete plan",
    )
    for (group, name), r in plans.items():
        base = refs[group, name, "compact"]
        require(
            (r["bytes"], r["sha256"], r["previous"], r["previous_sha256"])
            == tuple(base[k] for k in ("bytes", "sha256", "archive_bytes", "archive_sha256")),
            "baseline changed",
        )
        require(
            0 < int(r["planned"]) <= int(r["previous"])
            and len(bytes.fromhex(r["planned_sha256"])) == 32
            and 0 < float(r["plan_ms"]) < float("inf"),
            "invalid plan",
        )

    if folder == HERE:
        frames = defaultdict(list)
        for r in read(folder / "trials.csv"):
            key = r["group"], r["input"]
            require(
                key in plans
                and int(r["frame"]) == len(frames[key])
                and 0 < int(r["selected_bytes"]) <= int(r["previous_bytes"])
                and int(r["rans_bytes"]) > 0,
                "invalid frame trial",
            )
            frames[key].append(r)
        for key, r in plans.items():
            blocks = frames[key]
            require(
                len(blocks) == (int(r["bytes"]) + (4 << 20) - 1) // (4 << 20)
                and sum(13 + int(b["previous_bytes"]) for b in blocks) + 57 == int(r["previous"]),
                "wrong original frame totals",
            )
            if r["tags"] != "solid":
                require(
                    "+".join(b["selected_tag"] for b in blocks) == r["tags"]
                    and sum(13 + int(b["selected_bytes"]) for b in blocks) + 57
                    == int(r["planned"]),
                    "invalid selected payloads",
                )
    data = defaultdict(list)
    for index, filename in enumerate(("windows", "repeat", "confirm")):
        order = METHODS[::-1] if index else METHODS
        seen = defaultdict(int)
        for r in read(folder / (filename + ".csv")):
            key = r["group"], r["input"]
            m, i = r["method"], int(r["round"])
            plan = plans[key]
            if m == "planned":
                expected = (plan["planned"], plan["planned_sha256"])
            else:
                ref = refs[*key, "7z" if m == "7z" else "compact"]
                expected = (ref["archive_bytes"], ref["archive_sha256"])
            ms, peak = float(r["ms"]), int(r["peak_kib"])
            require(
                expected == (r["archive_bytes"], r["archive_sha256"])
                and r["verified"] == "yes"
                and isfinite(ms)
                and ms > 0
                and peak > 0
                and seen[key, m] == i
                and int(r["position"]) == (order.index(m) - max(0, i - 1)) % 4 + 1,
                "invalid restore",
            )
            seen[key, m] += 1
            if i:
                data[key, m].append((ms, peak / 1024, int(r["archive_bytes"])))
        expected = {(k, m): 9 for k in plans if not index or k[0] == "full" for m in METHODS}
        require(seen == expected, "unexpected measurement counts")
    return plans, data


def report(folder):
    plans, data = load(folder)
    lines = [
        "# V7 planner on one logical CPU",
        "",
        (
            "[Method and limits](README.md) · [Plans](plans.csv) · [Main](windows.csv) · "
            "[Repeat](repeat.csv) · [Confirmation](confirm.csv)"
        ),
        "",
        (
            "Each time sums per-file median extraction times. The pooled row uses all 24 samples "
            "per file. Round wins compare the sums for corresponding round numbers. "
            "Throughput uses the original bytes. A positive change means faster extraction. "
            "Peak memory is the largest per-file median peak working set. "
            "✅ marks the highest throughput and smallest archive in each summary."
        ),
        "",
    ]

    def times(keys, method, span):
        seq = [data[k, method][span] for k in keys]
        med = sum(median(t for t, _, _ in s) for s in seq)
        totals = [sum(item[0] for item in a) for a in zip(*seq, strict=True)]
        return med, totals

    def detail(title, keys, span=slice(None)):
        values = [times(keys, m, span) for m in METHODS]
        cells = [
            title,
            *[f"{ms:,.2f}" for ms, _ in values],
            f"{values[0][0] / values[2][0] - 1:+.2%}",
        ]
        for i in (0, 3):
            pairs = list(zip(values[2][1], values[i][1], strict=True))
            cells.append(f"{sum(a < b for a, b in pairs)}/{len(pairs)}")
        lines.append("| " + " | ".join(cells) + " |")

    def header():
        lines.extend(
            [
                "| Input | Compact ms | New reader, old ms | Planned ms | 7-Zip ms | Planned vs Compact MiB/s | Wins vs Compact | Wins vs 7-Zip |",
                "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
            ]
        )

    full = sorted(k for k in plans if k[0] == "full")
    lines += ["## Full Silesia, repeatability", ""]
    header()
    for i, name in enumerate(("Main", "Repeat", "Confirmation")):
        detail(name, full, slice(i * 8, (i + 1) * 8))
    detail("Pooled", full)
    lines.append("")
    old = times(full, "previous", slice(None))[0]
    planned = times(full, "planned", slice(None))[0]
    lines.extend(
        [
            (
                f"Pooled throughput changed by {old / planned - 1:+.2%}. "
                f"Pooled elapsed time changed by {planned / old - 1:+.2%}. "
                f"All {len(plans)} planned archives met the individual size cap."
            ),
            "",
        ]
    )
    for group, title in [
        ("full", "Full Silesia"),
        ("single", "Single-frame inputs"),
        ("extra", "Additional TARs"),
    ]:
        keys = sorted(k for k in plans if k[0] == group)
        size = sum(int(plans[k]["bytes"]) for k in keys)
        lines += [
            "## " + title,
            "",
            "| Reader | Archive bytes | Extract ms | MiB/s | Peak MiB |",
            "| --- | ---: | ---: | ---: | ---: |",
        ]
        stats = []
        for m in METHODS:
            ms = times(keys, m, slice(None))[0]
            packed = sum(data[k, m][0][2] for k in keys)
            peak = max(median(t[1] for t in data[k, m]) for k in keys)
            stats.append((packed, ms, size * 1000 / (1 << 20) / ms, peak))
        for name, (packed, ms, speed, peak) in zip(LABELS, stats, strict=True):
            s = "✅ " if packed == min(t[0] for t in stats) else ""
            t = "✅ " if ms == min(t[1] for t in stats) else ""
            lines.append(f"| {name} | {s}{packed:,} | {ms:,.2f} | {t}{speed:.2f} | {peak:.2f} |")
        lines.append("")
        header()
        for key in keys:
            detail(key[1], [key])
        lines.append("")
    report_text = "\n".join(lines)
    if folder != HERE:
        return report_text.replace("(README.md)", "(../README.md)").replace(
            "# V7 planner", "# First trial with SHA-256"
        )
    return report_text


if __name__ == "__main__":
    for folder in (HERE / "sha", HERE):
        (folder / "RESULTS.md").write_text(report(folder), encoding="utf8", newline="\n")
