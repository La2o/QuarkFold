"""Rebuild the comparison from the captured CSV files."""
from collections import defaultdict
import csv
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent
MEMBERS = "dickens mozilla mr nci ooffice osdb reymont samba sao webster x-ray xml".split()
MODES = [("immediate", "auto"), ("existing", "auto"), ("existing", "64")]
READERS = ["reference", "candidate"]


def read(path, rounds):
    groups = defaultdict(dict)
    identities = {}
    with path.open(encoding="utf-8-sig", newline="") as src:
        for row in csv.DictReader(src):
            key = row["input"], row["mode"], row["budget"]
            meta = tuple(row[field] for field in
                         ("input_sha256", "archive_sha256", "archive_bytes", "frames", "ppmd_frames"))
            if row["verified"] != "yes" or identities.setdefault(key[0], meta) != meta:
                raise ValueError(f"Verification or identity mismatch for {key}")
            run, reader = int(row["run"]), row["reader"]
            if reader not in READERS or (run, reader) in groups[key]:
                raise ValueError(f"Duplicate or unknown reader for {key}")
            expected = READERS if run % 2 else READERS[::-1]
            if int(row["position"]) != expected.index(reader) + 1:
                raise ValueError("Run order changed")
            groups[key][run, reader] = row
    expected = {(member, *mode) for member in MEMBERS for mode in MODES}
    pairs = {(i, reader) for i in range(1, rounds + 1) for reader in READERS}
    if groups.keys() != expected or any(rows.keys() != pairs for rows in groups.values()):
        raise ValueError(f"Missing rows in {path}")
    return identities, groups


def pair(rows, metric):
    values = [median(float(row[metric]) for (_, name), row in rows.items() if reader == name)
              for reader in READERS]
    if metric.endswith("_kib"):
        values = [v / 1024 for v in values]
    return values


def table(host, link, data):
    metadata, groups = data
    lines = [f"## {host}", "", f"[Raw measurements]({link})", ""]
    for mode, budget in MODES:
        title = "Immediately after creation" if mode == "immediate" else "Existing archive"
        target = "automatic" if budget == "auto" else "64 MiB"
        lines += [f"### {title}, {target}", ""]
        metrics = ["restore_ms", "restore_kib"]
        labels = ["Restore ms", "Restore MiB"]
        if mode == "immediate":
            labels += ["Create ms", "Create MiB"]
            metrics += ["create_ms", "create_kib"]
        lines += ["| Input | PPMd / frames | Archive bytes | " + " | ".join(labels) + " |",
                  "| --- | ---: | ---: |" + " ---: |" * len(metrics)]
        for member in MEMBERS:
            _, _, size, frames, models = metadata[member]
            cells = [member, f"{models} / {frames}", f"{int(size):,}"]
            for metric in metrics:
                values = [round(v, 2) for v in pair(groups[member, mode, budget], metric)]
                cells.append(" → ".join(("✅ " if v == min(values) else "") + f"{v:,.2f}" for v in values))
            lines.append("| " + " | ".join(cells) + " |")
        lines.append("")
    return lines


def controls(filename, title, rounds, readers, names):
    fields = ["extract_ms", "extract_peak_kib"]
    with (ROOT / filename).open(encoding="utf-8-sig", newline="") as src:
        groups = defaultdict(list)
        for row in csv.DictReader(src):
            if row["verified"] != "yes" or row["preset"] != "small" or row["selection"]:
                raise ValueError(f"Unexpected comparison in {filename}")
            groups[row["input"], row["memory_mib"]].append(row)
    lines = [f"## {title}", "", f"{rounds} rotated rounds after warmup. [Raw rows]({filename})", ""]
    header = ["Input", "MiB target"] + [f"{label} {unit}" for unit in ("ms", "peak MiB")
                                         for label in readers.values()]
    lines += ["| " + " | ".join(header) + " |", "| --- |" + " ---: |" * (len(header) - 1)]
    if groups.keys() != {(name, limit) for name in names for limit in ("64", "auto", "256")}:
        raise ValueError(f"Unexpected coverage in {filename}")
    for (name, limit), rows in groups.items():
        if len({r["input_sha256"] for r in rows}) != 1:
            raise ValueError("Source changed")
        if {r["method"] for r in rows} != set(readers):
            raise ValueError("Reader mismatch")
        if len({r["archive_bytes"] for r in rows if r["method"] != "7z"}) != 1:
            raise ValueError("QFold archive sizes differ")
        values = [name, limit]
        for field in fields:
            results = []
            for method in readers:
                samples = [r for r in rows if r["method"] == method]
                if sorted(int(r["run"]) for r in samples) != list(range(1, rounds + 1)):
                    raise ValueError("Incomplete or duplicated rounds")
                scale = 1024 if field.endswith("kib") else 1
                results.append(round(median(float(r[field]) for r in samples) / scale, 2))
            if filename in ("hosted-small.csv", "repeat-small.csv") and field == "extract_peak_kib":
                # Only the process directly launched by the script was sampled.
                values.extend([f"{x:,.2f}" for x in results[:-1]] + ["—"])
            else:
                values.extend(("✅ " if x == min(results) else "") + f"{x:,.2f}" for x in results)
        lines.append("| " + " | ".join(values) + " |")
    return lines + [""]


def paired():
    groups = defaultdict(list)
    with (ROOT / "immediate.csv").open(encoding="utf-8-sig", newline="") as src:
        for row in csv.DictReader(src):
            if row["verified"] != "yes":
                raise ValueError("Unverified immediate restore")
            groups[row["dataset"], row["preset"]].append(row)
    if len(groups) != 11:
        raise ValueError("Unexpected input count")
    lines = ["## Local immediate restores on whole collections", "",
             "Six alternating rounds. Cells show 0.6.0 → candidate. [Raw rows](immediate.csv)", "",
             "| Input | Preset | Bytes | Create ms | Restore ms | Create MiB | Restore MiB |",
             "| --- | --- | ---: | ---: | ---: | ---: | ---: |"]
    for (name, preset), rows in groups.items():
        if len({(r["sha256"], r["archive_bytes"]) for r in rows}) != 1:
            raise ValueError("Input identity or archive length changed")
        values = [name, preset, f"{int(rows[0]['archive_bytes']):,}"]
        for field in ("create_ms", "extract_ms", "create_peak_kib", "extract_peak_kib"):
            results = []
            for build in ("release", "current"):
                samples = [row for row in rows if row["build"] == build]
                if sorted(int(row["iteration"]) for row in samples) != list(range(1, 7)):
                    raise ValueError("Missing or repeated round")
                scale = 1024 if field.endswith("_kib") else 1
                results.append(round(median(float(row[field]) for row in samples) / scale, 2))
            values.append(" → ".join(("✅ " if v == min(results) else "") + f"{v:,.2f}" for v in results))
        lines.append("| " + " | ".join(values) + " |")
    return lines + [""]


def packages():
    from packages import PACKAGES
    lines = ["## Locked dependency archives", "",
             "Twelve rotated rounds per comparison after warmup on local Windows, automatic reader memory. "
             "Each preset was measured alongside its own solid 7z control. "
             "The 0.6.0 and candidate readers used the same QFold archive for each row. "
             "✅ marks the smallest archive, fastest restore and lowest process peak within a row. "
             "The selection row reports the entire archive size.", ""]
    names = {(name, "") for name in PACKAGES} | {("bundle", ""), ("bundle", "bundle/naga-27.0.3.tar")}
    identities = {}
    for preset, suffix in (("small", ""), ("balanced", "-balanced")):
        groups = defaultdict(list)
        for file in ("packages", "bundle"):
            with (ROOT / f"{file}{suffix}.csv").open(encoding="utf-8-sig", newline="") as src:
                for row in csv.DictReader(src):
                    name = row["input"]
                    meta = row["input_bytes"], row["input_sha256"]
                    if (row["verified"] != "yes" or row["preset"] != preset or
                            row["memory_mib"] != "auto" or identities.setdefault(name, meta) != meta):
                        raise ValueError("Unexpected package measurement")
                    groups[name, row["selection"]].append(row)
        if set(groups) != names:
            raise ValueError("Package coverage changed")
        lines += [f"### {preset.title()} on packages", "",
                  f"[Individual files](packages{suffix}.csv) · [Bundle](bundle{suffix}.csv)", "",
                  "| Input | QFold bytes | 7z bytes | 0.6 ms | Candidate ms | 7z ms | 0.6 MiB | Candidate MiB | 7z MiB |",
                  "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"]
        for key in [(n, "") for n in sorted(PACKAGES)] + sorted(k for k in names if k[0] == "bundle"):
            group = groups[key]
            methods = ("reference", "candidate", "7z")
            if len(group) != 36 or {r["method"] for r in group} != set(methods):
                raise ValueError("Unexpected method or round count")
            arms = [[r for r in group if r["method"] == m] for m in methods]
            for arm in arms:
                if (sorted(int(r["run"]) for r in arm) != list(range(1, 13)) or
                        sorted(int(r["position"]) for r in arm) != [1]*4 + [2]*4 + [3]*4 or
                        len({r["archive_bytes"] for r in arm}) != 1):
                    raise ValueError("Unexpected rotation or archive")
            if arms[0][0]["archive_bytes"] != arms[1][0]["archive_bytes"]:
                raise ValueError("Reader size mismatch")
            cells = [key[0] if not key[1] else "bundle → naga only"]
            sizes = [int(a[0]["archive_bytes"]) for a in arms[1:]]
            cells.extend(("✅ " if v == min(sizes) else "") + f"{v:,}" for v in sizes)
            for field, divisor in (("extract_ms", 1), ("extract_peak_kib", 1024)):
                values = [round(median(float(r[field]) for r in a) / divisor, 2) for a in arms]
                cells.extend(("✅ " if v == min(values) else "") + f"{v:,.2f}" for v in values)
            lines.append("| " + " | ".join(cells) + " |")
        lines.append("")
    return lines


def main():
    local = read(ROOT / "local.csv", 6)
    hosted = read(ROOT / "hosted.csv", 4)
    repeat = read(ROOT / "repeat.csv", 4)
    if not local[0] == hosted[0] == repeat[0]:
        raise ValueError("Different archives across machines")
    lines = ["# Compact Small archives", "",
             "[Method and interpretation](README.md) · [Generator](report.py)", "",
             "Paired cells show **0.6.0 → candidate**. ✅ marks the lower median at the displayed precision. "
             "Times include process startup and disk I/O. MiB columns show process peak working sets. "
             "The reader memory target applies only to extraction. Small gaps can be timing noise.", ""]
    lines += table("Local Windows", "local.csv", local)
    lines += table("Hosted Windows", "hosted.csv", hosted)
    lines += table("Hosted Windows repeat", "repeat.csv", repeat)
    readers = {"reference": "0.6", "candidate": "Candidate", "7z": "7z"}
    lines += controls("corpora.csv", "Local original collections", 12, readers,
                      ["canterbury", "calgary", "large"])
    lines += controls("silesia.csv", "Local office and Silesia", 3, readers, ["office", "silesia"])
    lines += controls("hosted-small.csv", "Hosted office and Silesia", 3, readers, ["office", "silesia"])
    lines += controls("repeat-small.csv", "Hosted office and Silesia repeat", 3, readers, ["office", "silesia"])
    lines += ["The hosted 7z process reported about 15 MiB even on the full Silesia archive. "
              "The counter only tracks the launched process and may miss memory used by child processes. "
              "The raw values are preserved. We omit that memory comparison here.", ""]
    lines += controls("schedule.csv", "Local comparison with the earlier development reader", 20,
                      {"reference": "e8d463a", "candidate": "Candidate"}, ["canterbury", "calgary"])
    lines += paired()
    lines += packages()
    (ROOT / "RESULTS.md").write_text("\n".join(lines), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
