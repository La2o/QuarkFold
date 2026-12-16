"""Validate the fixed archives and compare the same round numbers across readers."""
import csv
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-compact-serial"))
from report import METHODS, metrics, pooled, read, report


def load_run(name, repeat):
    path = HERE / (name + ".csv")
    data = read(path, repeat)
    seen = {}
    with path.open(newline="", encoding="utf8") as stream:
        for row in csv.DictReader(stream):
            key = row["group"], row["input"], row["method"]
            if int(row["round"]) != seen.get(key, 0):
                raise ValueError(f"out of order for {key}")
            seen[key] = int(row["round"]) + 1
    return data


def row(label, data, keys, readers, controls):
    times = [metrics(data, keys, m)[1] for m in readers]
    cells = [("✅ " if t == min(times) else "") + f"{t:,.2f}" for t in times]
    for method in controls:
        rounds = len(data[keys[0]]["tuned"][3])
        wins = sum(sum(data[k]["tuned"][3][i] for k in keys)
                   < sum(data[k][method][3][i] for k in keys) for i in range(rounds))
        cells.append(f"{wins}/{rounds}")
    return "| " + " | ".join([label, *cells]) + " |"


def consistency(runs):
    lines = [
        "## Repeatability on one thread", "",
        "Previous uses the prior tuned build. Compact uses the unmodified native library. "
        "Tuned uses the new Windows patches. All times are in milliseconds.", "",
        "| Full Silesia | Previous | Compact | Tuned | 7-Zip | Tuned faster than 7-Zip |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    combined = pooled(*runs)
    for label, data in zip(("Main", "Repeat", "Confirmation", "Pooled"),
                           (*runs, combined), strict=True):
        keys = [k for k in data if k[0] == "full" and not k[2]]
        lines.append(row(label, data, keys, METHODS, ["7z"]))
    lines += ["", "The final column compares summed times for each round number across the "
              "12 files. Runs are grouped by file, so these are descriptive counts. "
              "The four time columns sum per-file medians.", "",
              "| File | Previous ms | Tuned ms | 7-Zip ms | Tuned faster than previous | Tuned faster than 7-Zip |",
              "| --- | ---: | ---: | ---: | ---: | ---: |"]
    for key in combined:
        lines.append(row(key[1], combined, [key], ["previous", "tuned", "7z"], ["previous", "7z"]))
    return "\n".join(lines) + "\n\n"


if __name__ == "__main__":
    runs = (load_run("windows", False), load_run("repeat", True), load_run("confirm", True))
    headline, body = report(*runs).split("## ", 1)
    tables = headline + consistency(runs) + "## " + body
    (HERE / "RESULTS.md").write_text(tables, encoding="utf8", newline="\n")
