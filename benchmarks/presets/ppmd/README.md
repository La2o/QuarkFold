# Where Small spends verification time

In these two QFold v6 archives, PPMd7 processed less than half the input but used about **91% of the combined CPU time** when we verified the two codec groups separately. The best next test is a faster PPMd decoder reading the same bytes. A 10% increase in throughput for the whole PPMd group would imply roughly 9% higher combined throughput if all other costs stayed fixed. This is a projection.

| Input | Original archive bytes | PPMd frames | PPMd input share | PPMd payload share | PPMd CPU ms | LZMA family CPU ms | PPMd CPU share | Original CPU ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [Canterbury](canterbury-1.csv) | 416,848 | 5 / 8 | 43.6% | 75.5% | 104.1 | 9.5 | 91.6% | 114.4 |
| [Silesia](silesia-1.csv) | 46,514,373 | 44 / 106 | 41.0% | 35.3% | 7,630.2 | 762.2 | 90.9% | 8,395.0 |

These results describe **single-thread verification** with the published QuarkFold 0.14.0 Linux x64 CLI, Small, one creation worker. The host was a Ryzen 7 9800X3D running Ubuntu 24.04 under WSL2 with RAM-backed files. Other builds were active, so use the timings only to prioritize work. Creation worker count can change the frame sizes. File timestamps can change directory bytes.

[frames.py](frames.py) keeps the exact header and payload of every frame, in order, within two temporary archives. One contains PPMd7 frames, the other contains LZMA and its filtered variants. Only the footer and index are rebuilt. Before timing, it extracts all three archives and compares the output byte for byte. The profile only accepts the pinned public inputs and these frame types.

The CSVs include one warmup (round 0), then three rounds with rotating order. Each `test` process includes startup, model setup and integrity checks. `test_ms` measures wall time, `cpu_ms` measures child user plus system time including GNU time, and `peak_kib` reports CLI peak RSS. The table uses medians after warmup. CPU share divides the PPMd median by the sum of both group medians. The original runs separately, so the group medians need not add up to it. Payload bytes exclude frame headers and archive metadata.

## Reproduce on Linux

Use the [public benchmark workflow](../../../.github/workflows/preset-benchmark.yml) to stage `canterbury` and `silesia` in a fresh RAM directory. Run from the repository root with Python 3.12, GNU time and `taskset`. Set `SCRATCH` to that directory and `CLI` to the absolute path of the release binary.

```bash
set -eu
export TMPDIR="$SCRATCH"
cpu=$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')
for d in canterbury silesia; do
  taskset -c "$cpu" "$CLI" create "$SCRATCH/$d-1.qfold" "$SCRATCH/$d" --preset small --threads 1
  taskset -c "$cpu" python3 -B benchmarks/presets/ppmd/frames.py \
    --cli "$CLI" --source "$SCRATCH/$d" --archive "$SCRATCH/$d-1.qfold" \
    --create-threads 1 > "$SCRATCH/$d-1.csv"
done
```

For a decoder comparison, pass the second binary to `frames.py` with the original archive and a different CSV path. Check full extraction and idle-host memory separately before adopting a change.

## Paired full extraction

Canterbury’s first **9.9% increase in median peak RSS** did not repeat. The increase was 0.3% on Silesia and 0.9% on a second Canterbury run. The candidate finished sooner in six of eight Silesia pairs. Host load varied substantially, with published Silesia times ranging from 7.9 to 13.1 seconds. The two Canterbury runs favored different builds. Recheck on an idle host before drawing conclusions about speed.

Arrows show **published 0.14.0 → candidate f7db864** on Linux x64. Wins count pairs where the candidate finished sooner. The first two pairs (−1 and 0) warm up each run. We alternate order and report separate medians over pairs 1–8. Paired change is the median percentage change in elapsed time within each pair. Negative values mean faster extraction. All 60 restores passed byte comparison outside the timer, including warmups.

| Input and raw data | CPU | Elapsed ms | MiB/s | CPU ms | Peak RSS KiB | Wins | Paired change |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Canterbury](canterbury-pair.csv) | 6 | 133.14 → 130.25 | 20.15 → 20.58 | 121.28 → 120.50 | 17,440 → 19,158 | 5/8 | -3.3% |
| [Silesia](silesia-pair.csv) | 8 | 10,779.77 → 9,960.93 | 18.75 → 20.29 | 9,848.82 → 8,810.68 | 25,840 → 25,918 | 6/8 | -5.4% |
| [Canterbury repeat](canterbury-repeat.csv) | 8 | 125.37 → 132.45 | 21.38 → 20.25 | 115.29 → 121.33 | 17,138 → 17,288 | 3/8 | +5.0% |

Both readers used the same Small archive in each test, 416,848 bytes for Canterbury and 46,514,373 bytes for Silesia. We recreated Silesia with a local 0.14.0 build. The two decoder hashes match across all three CSVs. Both CLIs report 0.14.0. The candidate predates the compile-time assertions in f7db864.

To repeat the CPU 8 trials, use the archives above and set `CANDIDATE` to the second CLI. Choose an available logical CPU on your machine.

```bash
for d in silesia canterbury; do
  taskset -c 8 python3 -B benchmarks/presets/ppmd/extract_pair.py \
    --source "$SCRATCH/$d" --archive "$SCRATCH/$d-1.qfold" \
    --baseline "$CLI" --candidate "$CANDIDATE" > "$SCRATCH/$d-pair.csv"
done
```
