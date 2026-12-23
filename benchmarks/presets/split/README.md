# Zstandard block splitting on public data

[Raw frames and timings](runs.csv) · [Benchmark](split.c) · [Input checks](run.py) · [Summary](report.py)

**Question.** Can the level 3 encoder recover the size benefit of a deeper search by splitting blocks after it has selected matches?

## Results

| Input | Profile | Bytes | Encode MiB/s | Decode MiB/s | CPU ms encode / decode | Context MiB encode / decode |
|---|---|---:|---:|---:|---:|---:|
| canterbury | level3 | 633,508 | 363.07 | 1,803.17 | 7.22 / 1.45 | 1.24 / 0.09 |
| canterbury | split | 605,255 | 83.39 | 1,238.48 | 31.44 / 2.12 | 1.24 / 0.09 |
| canterbury | deep | 530,709 | 12.56 | 1,042.98 | 207.25 / 2.37 | 6.64 / 0.09 |
| silesia | level3 | 66,487,586 | 252.61 | 1,079.67 | 744.42 / 174.21 | 1.24 / 0.09 |
| silesia | split | 66,337,616 | 161.29 | 1,036.26 | 1,161.59 / 181.38 | 1.24 / 0.09 |
| silesia | deep | 57,530,854 | 7.25 | 1,085.22 | 25,983.25 / 173.82 | 6.64 / 0.09 |

- On Canterbury, the splitter saved 28,253 bytes. Frames smaller / unchanged / larger = 1 / 0 / 0. Picking the smaller of level 3 and split per frame saves 28,253 bytes. With deep selection already in use, an extra split trial saves 0 bytes.
- On Silesia, the splitter saved 149,970 bytes. Frames smaller / unchanged / larger = 45 / 5 / 1. Picking the smaller of level 3 and split per frame saves 150,220 bytes. With deep selection already in use, an extra split trial saves 12,302 bytes.

**Keep this out of the default writer.** Forced splitting cut the level 3 payload by 0.23% on Silesia and 4.46% on Canterbury. Creation and decoding slowed on both. Even when the split candidate is evaluated on every frame for free in a size-only replay, it barely helps after applying the existing deep selection rule.

The size-only replay starts from the measured level 3 payload and selects deep when a frame is at least 256 KiB, is already packed to over 1% and at most 50% of its original size, and deep saves at least one fifteenth of that payload. It then measures how much more the split candidate can remove if only smaller replacements are accepted. The per-profile timings in the table measure each encoder separately.

## Scope

Each input is a verified public corpus. The runner concatenates files in sorted path order, then processes independent 4 MiB frames including the last short frame. `level3` uses Zstandard level 3. `split` changes only `ZSTD_c_splitAfterSequences` to `ZSTD_ps_enable`. `deep` uses the [0.14.0 search settings](../../../crates/engine/src/qf/hybrid.rs) on every frame. All three omit the embedded content size. The locked 1.6.0 library automatically enables the post-sequence splitter at `btopt` and above with a window log of at least 17, so the deep profile already uses it here.

We measured standalone Zstandard payloads. The production writer can select other transforms, copy data across frames, reject a deep trial or store raw bytes. The deeper search here has no eligibility filter or output cap. A complete QFold archive can therefore perform differently.

One warmup per frame precedes three measured runs in rotating order. Each profile occupies each timing position once per frame. Contexts are reused. The table uses the median of three summed wall times for throughput, the median of summed thread CPU times, and the maximum Zstandard context sizes reported by the library. The context sizes exclude input, output and working buffers and do not describe peak process memory. Decoding follows compression on warm data. Byte comparisons after each decode and output repeatability checks run outside the timer.

This test used Ubuntu 24.04 on WSL 2 and one logical CPU of an AMD Ryzen 7 9800X3D. Other work ran on the host. Small timing differences are inconclusive.

## Reproduction

Use the [pinned public inputs](../../../.github/workflows/preset-benchmark.yml) as unpacked `canterbury/` and `silesia/` folders in `$corpora`. Use Python 3.11+, a C11 compiler and Linux. Point `$include` to `zstd/lib` inside the locked `zstd-sys-2.2.0+zstd.1.6.0` source and `$library` to its matching release `libzstd.a` from a locked QuarkFold build. The static library is required for the experimental API. From the repository root, select an available CPU and an unused output path.

```sh
path=benchmarks/presets/split
TMPDIR=/dev/shm nice -n 15 taskset -c 15 python3 -B "$path/run.py" \
  --include "$include" --lib "$library" --input "$corpora" --csv /dev/shm/split-run.csv
python3 -B "$path/report.py" /dev/shm/split-run.csv
```

Running `report.py` without an argument validates and summarizes the checked-in CSV.
