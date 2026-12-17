"""Measure the common raw Compact pass, or compare the two planners on the same archives."""

import argparse
import csv
import os
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "v7-architecture"))
sys.path.insert(0, str(HERE.parents[1] / "scripts"))
from archive_trials import peak_kib
from prepare import CACHE, TRUST, digest, inputs


def settings():
    p = argparse.ArgumentParser(description=__doc__)
    for a in ("old", "work", "csv"):
        p.add_argument("--" + a, type=Path, required=True)
    p.add_argument("--new", type=Path)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--cache", type=Path, default=CACHE / "v7-r6/evidence")
    p.add_argument("--extra", type=Path, default=CACHE / "dec011/additional")
    return p


def prior():
    with (HERE.parent / "v7-architecture/plans.csv").open(encoding="utf8") as f:
        return {(r["group"], r["input"]): r for r in csv.DictReader(f)}


def run(args):
    if args.jobs < 1:
        raise ValueError("--jobs must be positive")
    refs = prior()
    cases = sorted(inputs(args), key=lambda c: -c[3])
    if args.new and any(out.exists() or out.with_suffix(".log").exists() for *_, out in cases):
        raise FileExistsError("Use a fresh work directory for new plans")
    if len(cases) != 43:
        raise ValueError("incomplete input set")

    def collect(i, case):
        group, name, src, n, _sha, paths, info, out = case
        ref = refs[group, name]
        env = os.environ.copy()
        env.pop(TRUST, None)
        if info["compact"][1]:
            env[TRUST] = info["compact"][1]
        methods = {"compact": args.old} if args.new is None else {"old": args.old, "new": args.new}
        result = []
        for r in [1] if args.new is None else range(4):
            order = list(methods)
            if (i + r) % 2:
                order.reverse()
            for pos, m in enumerate(order, 1):
                with tempfile.TemporaryDirectory(dir=args.work) as d:
                    dest = Path(d) / "out.q7lab"
                    restored = Path(d) / "raw"
                    raw = m == "compact"
                    exe = methods[m]
                    cmd = [
                        exe,
                        "compact" if raw else "plan",
                        src if raw else paths["compact"],
                        dest,
                    ]
                    t = time.perf_counter_ns()
                    with subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE) as proc:
                        log, _ = proc.communicate()
                        ms = (time.perf_counter_ns() - t) / 1e6
                        peak = peak_kib(proc)
                        if proc.returncode:
                            raise RuntimeError((name, m, proc.returncode))
                    size = dest.stat().st_size
                    sig = digest(dest)
                    if not raw and size > int(ref["previous"]):
                        raise ValueError(f"Plan grew for {name}")
                    if raw and sig != ref["previous_sha256"]:
                        raise ValueError(f"Compact changed for {name}")
                    subprocess.run([exe, "unpack", dest, restored], check=True, env=env)
                    if restored.read_bytes() != src.read_bytes():
                        raise ValueError("restore failed")
                    result.append([group, name, n, m, r, pos, size, sig, round(ms, 4), peak, "yes"])
                    if m == "new" and r == 3:
                        out.write_bytes(dest.read_bytes())
                        out.with_suffix(".log").write_bytes(log)
        print(group, name, flush=True)
        return result

    with (
        args.csv.open("x", encoding="utf8", newline="") as f,
        ThreadPoolExecutor(args.jobs) as pool,
    ):
        w = csv.writer(f, lineterminator="\n")
        w.writerow(
            [
                "group",
                "input",
                "bytes",
                "method",
                "round",
                "position",
                "archive_bytes",
                "archive_sha256",
                "ms",
                "peak_kib",
                "verified",
            ]
        )
        jobs = [pool.submit(collect, i, c) for i, c in enumerate(cases)]
        for job in jobs:
            w.writerows(job.result())
            f.flush()


if __name__ == "__main__":
    run(settings().parse_args())
