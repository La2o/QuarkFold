"""Replan only locally produced Compact archives with independent encoder records."""

import argparse
import csv
import os
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-ppmd"))
from extract import CACHE, TRUST, archive_info, digest, reference, sources


def settings():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("lab", "work", "csv"):
        p.add_argument("--" + arg, type=Path, required=True)
    p.add_argument("--cache", type=Path, default=CACHE / "v7-r6/evidence")
    p.add_argument("--extra", type=Path, default=CACHE / "dec011/additional")
    return p


def inputs(a):
    refs = reference()
    for group, name, src, n, sha, paths in sources(a, refs):
        info = archive_info(group, name, n, sha, paths, refs)
        if digest(src) != sha:
            raise ValueError("source hash changed")
        yield group, name, src, n, sha, paths, info, a.work / f"{group}-{name}.q7lab"


def prepare(a, case):
    group, name, _src, n, sha, paths, info, out = case
    fields, trust = info["compact"]
    env = os.environ.copy()
    env.pop(TRUST, None)
    if trust:
        env[TRUST] = trust
    start = time.perf_counter_ns()
    r = subprocess.run(
        [a.lab, "plan-sha" if a.sha else "plan-deep", paths["compact"], out],
        env=env,
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    )
    ms = (time.perf_counter_ns() - start) / 1e6
    if out.stat().st_size > fields[0] or digest(paths["compact"]) != fields[1]:
        raise ValueError("archive grew or baseline changed")
    out.with_suffix(".log").write_text(r.stdout, encoding="utf8")
    lines = [s for s in r.stdout.splitlines() if s.startswith("selection=")]
    if len(lines) != (n + (4 << 20) - 1) // (4 << 20):
        raise ValueError("missing frame plans")
    choices = "+".join(s.split()[0].split("=")[1] for s in lines)
    with out.open("rb") as f:
        magic = f.read(8)
    if magic == b"Q7SOL\r\n\x09":
        choices = "solid"
    elif magic != b"Q7LAB\r\n\x09":
        raise ValueError("unknown plan")
    print(group, name, choices, fields[0] - out.stat().st_size, flush=True)
    return [
        group,
        name,
        n,
        sha,
        fields[0],
        fields[1],
        out.stat().st_size,
        digest(out),
        choices,
        round(ms, 3),
    ]


if __name__ == "__main__":
    p = settings()
    p.add_argument("--jobs", type=int, choices=(1, 2, 3), default=1)
    p.add_argument("--sha", action="store_true", help="use original SHA trial")
    args = p.parse_args()
    cases = sorted(inputs(args), key=lambda x: (x[0] != "full", -x[3]))
    if len(cases) != 43:
        raise ValueError("incomplete input set")
    with (
        args.csv.open("x", newline="", encoding="utf8") as f,
        ThreadPoolExecutor(args.jobs) as pool,
    ):
        w = csv.writer(f, lineterminator="\n")
        w.writerow(
            [
                "group",
                "input",
                "bytes",
                "sha256",
                "previous",
                "previous_sha256",
                "planned",
                "planned_sha256",
                "tags",
                "plan_ms",
            ]
        )
        for row in pool.map(lambda case: prepare(args, case), cases):
            w.writerow(row)
            f.flush()
