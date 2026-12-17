# V7 Compact creation and restore costs

[Full results and all regressions](RESULTS.md) · [Previous design](../v7-architecture/README.md) · [Lab commands](../../QFOLD-V7.md)

On the 12 full Silesia files, the revised planner took **39.8 s** in total, down from **84.8 s**. The first compression pass still dominated at 292.6 s. Adding those stages gives an estimated 11.9% drop in creation time. The highest median working set during planning fell 27% to 303.2 MiB.

The two readers restored identical archives totaling 45,333,445 bytes at 188.14 and 190.62 MiB/s. Throughput changed by −1.37%, +2.34% and +1.08% over three runs. Peak extraction memory fell 31% to 26.74 MiB. NCI and Samba benefited most. Dickens slowed 2.47%. 7-Zip reached 163.63 MiB/s overall and remained faster on five files, including Webster and OSDB.

The first pass on the smaller groups had large time swings across all readers, so we kept it and repeated both groups twice after other workloads finished. All **2,709** restores matched, including warmups. Across the 23 single-frame inputs the revised reader lost **1.15%** throughput to the previous build. It was effectively tied on the eight additional TARs (+0.08%). On these groups the first compression pass still set peak memory, and 7-Zip extracted with less memory. The goal of preserving speed across every group remains open.

## What changed

- A lower bound based on symbol frequencies can rule out a byte rANS candidate before coding. The encoder also stops when the actual output exceeds the budget.
- On dense frames the planner skips a second high-effort Zstandard search when a level 3 probe misses the existing payload budget by over 10%. A level 22 solid trial uses a smaller hash table. Both are heuristics that can miss an improvement on other data. The output must still fit the original Compact archive. Use `plan-deep` to keep the old search.
- The solid reader checks the decoded length, stream boundary and digests as it writes to private staging. It uses 128 KiB input and 256 KiB output buffers with a maximum 32 MiB history window.

## How to interpret the numbers

Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1, 7-Zip 26.06 x64. Both lab builds used the same [CPU-only native library](../v7-bsc/replacement/README.md), SHA-256 `723ee28039abfa20340c7e388c72069f43182906a8089c537c41e3071cc869c9`. The previous build was from `9393303`. Only use locally generated native inputs with independent encoder fingerprints. The tables omit those separate records. These measurements cover single files. The [portable folder bundle](../../QFOLD-V7.md#indexed-bundles) uses a different encoder.

**Creation.** The shared revision 8 writer ran once per input. All 43 archives matched the original hashes. Both planners received the same checked revision 8 files. We alternated the starting order across files and rounds, discarded round zero for timings and took the median of three timed trials. Up to four independent files ran concurrently. The totals sum individual elapsed times and do not measure batch wall time. Each estimate uses the same initial pass, so end-to-end repetitions are still needed. The timers include process startup and writes, with a separate restore and byte comparison afterward. All 387 creation checks passed.

Every revised output across all four rounds matched the [previous revision 9 hashes](../v7-architecture/plans.csv). The old planner chose a framed layout for NCI in all four new trials, adding 49,888 bytes compared with its earlier solid choice. Local timings affect that decision. We used the original pinned archives for previous-reader extraction and the final revised outputs for new-reader extraction to keep the bytes identical.

**Extraction.** CPU 12, serial `unpack` and 7-Zip `x -mmt=1` on fixed LZMA2 level 9 archives. One excluded warmup and six rotating measurements per input and reader per pass. The two repeat passes reverse the initial order. Each restore writes to a fresh destination, with a separate byte comparison outside the timer. Throughput divides original MiB by the sum of per-file median seconds across all 18 timed samples. Peak memory is the largest per-file median peak working set. Some prefixes overlap full files. TARs restore as files. Keep the three groups separate.

## Reproduce

Prepare the [local source and archive caches](../v7-compact-serial/README.md#method) and the [previous pinned plans](../v7-architecture/README.md#reproduce). Keep the old executable and its plans together in the baseline directory. The reader checks their hashes. If a plan differs due to local timings, keep that result separate. Use an x64 Visual Studio developer PowerShell at the repository root and an available logical CPU.

```powershell
$work = 'artifacts/cost-rerun'
$base = 'artifacts/arch9b'
$dir = 'benchmarks/v7-cost'
New-Item -ItemType Directory $work -ErrorAction Stop
$lib = (Resolve-Path artifacts/entropy-rebuilt/native).Path
cargo rustc --release --locked -p quarkfold-engine --features v7-lab --example v7_research -- --cfg qfold_bsc -L "native=$lib"
if ($LASTEXITCODE) { throw 'Build failed' }
Copy-Item target/release/examples/v7_research.exe "$work/planner.exe"
$common = @('--old', "$base/planner.exe", '--work', $work)
python -B "$dir/create.py" @common --jobs 4 --csv "$work/compact.csv"
if ($LASTEXITCODE) { throw 'Initial compression failed' }
$common += @('--new', "$work/planner.exe")
python -B "$dir/create.py" @common --jobs 4 --csv "$work/plan.csv"
if ($LASTEXITCODE) { throw 'Planning failed' }
$common += @('--cpu', '12', '--baseline', $base, '--seven', 'C:/Program Files/7-Zip/7z.exe', '--plans', "$work/plan.csv")
foreach ($name in 'windows', 'repeat', 'confirm', 'other', 'other-confirm') {
    $opts = @()
    if ($name -in 'repeat', 'confirm') { $opts = @('--repeat') }
    if ($name -like 'other*') { $opts = @('--other') }
    python -B "$dir/read.py" @common @opts --csv "$work/$name.csv"
    if ($LASTEXITCODE) { throw "Restore failed in $name" }
}
python -B "$dir/report.py" --data $work
```

Run `python -B benchmarks/v7-cost/report.py` to validate the checked-in measurements and regenerate the tables.
