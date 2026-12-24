"""Validate the full measurement matrix, rebuild both summaries and print the results."""
import csv
import io
from pathlib import Path
import sys

BASE = Path(__file__).resolve().parent
TOOLS = BASE.parent / "unique-v6"
sys.path.insert(0, str(TOOLS))
import details
import summary

SHORT = set("qfold-old qfold 7z-type rar zstd lz4 zip snappy".split())
REPEAT = set("qfold-old qfold snappy".split())
CASES = {("backup", 8), ("mixed", 8), ("silesia", 8)}
CASES.update((k, 1) for k in details.LABEL.keys() - {"backup", "silesia"})


def validate(directory, rounds, sizes):
    with (TOOLS / "inventory.csv").open(encoding="utf-8") as stream:
        inventory = {r["dataset"]: (int(r["files"]), int(r["bytes"])) for r in csv.DictReader(stream)}
    cases = set()
    all_rows = []
    for path in sorted(directory.glob("*.csv")):
        rows = list(summary.read([path]))
        first = rows[0]
        label, cpu = first["dataset"], first["cpus"]
        case = (label, cpu)
        if case in cases or case not in CASES:
            raise ValueError(f"Unexpected or duplicate case {case}")
        cases.add(case)
        methods = SHORT if label in {"silesia", "backup"} else set(details.NAME)
        if rounds == 6:
            methods = REPEAT
        if len(rows) != (rounds + 1) * len(methods):
            raise ValueError(f"{path.name} has the wrong number of measurements")
        initial_order = []
        for trial in range(rounds + 1):
            group = [r for r in rows if r["round"] == trial]
            names = [r["method"] for r in group]
            if set(names) != methods or len(names) != len(methods):
                raise ValueError(f"{path.name} has unexpected methods in round {trial}")
            if not trial:
                initial_order = names
            offset = max(0, trial - 1) // 2
            expected = initial_order[offset:] + initial_order[:offset]
            if trial and trial % 2 == 0:
                expected.reverse()
            if names != expected:
                raise ValueError(f"{path.name} has the wrong order in round {trial}")
            for i, r in enumerate(group, 1):
                if (r["dataset"], r["cpus"]) != case or r["position"] != i:
                    raise ValueError(f"{path.name} has inconsistent trial order")
                if (r["files"], r["input_bytes"]) != inventory[label]:
                    raise ValueError(f"{path.name} does not match the input inventory")
                if r["method"] in ("qfold", "qfold-old"):
                    key = (label, cpu, r["method"])
                    if sizes.setdefault(key, r["archive_bytes"]) != r["archive_bytes"]:
                        raise ValueError(f"Inconsistent archive length for {key}")
        all_rows.extend(rows)
    if cases != CASES:
        raise ValueError(f"Missing cases {CASES - cases}")
    return all_rows


def main():
    sizes = {}
    outputs = {}
    for folder, rounds, output in [("local", 2, "summary.csv"), ("recheck", 6, "repeats.csv")]:
        rows = validate(BASE / folder, rounds, sizes)
        result = io.StringIO()
        summary.write(result, list(summary.summarize(rows)))
        outputs[output] = result.getvalue()
        print(f"{folder} verified {len(rows)} trials including warmups")
    for filename, text in outputs.items():
        (BASE / filename).write_text(text, encoding="utf-8", newline="\n")
    report = details.render(details.groups(BASE / "summary.csv"))
    (BASE / "RESULTS.md").write_text(report, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
