# v7 lab · byte-pair trial

The revised encoder took **40–49% of the original time** on three accepted 4 MiB frames. Each produced exactly the same compressed bytes as the original and restored every input byte. The fourth frame, Mozilla, exceeded the 5% escape threshold and both versions skipped it.

This measures an optional text transform and its PPMd coder in isolation. It excludes Compact's other trials, archive overhead, disk I/O and extraction to files. **These results do not predict overall v7 speed or change the stable v6 writer.**

## Results

Each cell shows the baseline followed by the revision. Times and peak resident memory are medians of six measured runs per variant. Payload sizes include the pair header.

| Silesia prefix | Payload bytes | Encode ms | Speedup | Decode ms | Encode peak KiB | Run peak KiB |
|---|---:|---:|---:|---:|---:|---:|
| dickens | 1,038,183 | 705.44 → 344.36 | 2.05× | 299.36 → 298.82 | 20,828 → 19,542 | 20,828 → 20,188 |
| webster | 772,686 | 622.27 → 280.78 | 2.22× | 238.79 → 222.13 | 20,342 → 19,358 | 20,342 → 19,926 |
| samba | 716,646 | 703.83 → 280.38 | 2.51× | 232.96 → 226.44 | 20,280 → 19,386 | 20,280 → 19,868 |
| mozilla | skipped | 1.369 → 1.374 | — | — | 6,384 → 6,368 | — |

The encoder counts adjacent pairs once and updates only affected counts after each substitution. It preserves the existing tie order and overlapping-match behavior. The decoder shares one buffer for word expansions. Decode times varied between runs, so the main finding is faster encoding.

An [intermediate run](eager.csv) against the same baseline exposed a memory regression. Resizing a vector eagerly touched the full output allowance. The [final run](runs.csv) uses a zeroed allocation and shrinks the result after encoding. Median peak RSS through encoding fell by 4.4–6.2% on accepted frames. The allocator and OS can affect this result. Compare variants within each run because other work was active on the host.

## Reproduce the trial

Run [measure.py](measure.py) from a Git checkout containing `6f9d8d5`. Use Linux or WSL, Python 3.9+, Git and Rust with Cargo. Supply a directory containing the unpacked Silesia files `dickens`, `webster`, `samba` and `mozilla`. The script checks each 4 MiB prefix against its pinned SHA-256 before using it.

```sh
# Set this to the directory containing the original files.
SILESIA=/path/to/silesia
python3 benchmarks/presets/pairs/measure.py "$SILESIA" > repeat.csv

# Short check on one frame with the Rust dependencies already cached.
python3 benchmarks/presets/pairs/measure.py "$SILESIA" \
    --samples dickens --rounds 2 --offline > smoke.csv
```

The script extracts the baseline with `git show` and builds it alongside the current working copy of `v7_pairs.rs`. It runs `cargo build --release --target-dir <temporary-directory>/target` in an isolated project and removes the temporary files on exit. Set `TMPDIR=/dev/shm` for memory-backed scratch if it permits execution. The default CPU is 4 when available, otherwise the lowest permitted CPU. Override it with `--cpu N`.

Median encode times go to stderr. Compare the payload sizes and SHA-256 values in `repeat.csv` with [runs.csv](runs.csv). The script stops on any changed payload between variants or a failed restore. Timing and memory results depend on the machine.

## Checks and measurement procedure

From the repository root, run the pair tests and then the wider lab tests.

```sh
cargo test -p quarkfold-engine --lib --features v7-lab v7_lab::pairs
cargo test -p quarkfold-engine --lib --features v7-lab v7_lab
```

The timing run used an isolated Rust 2024 release wrapper on Ubuntu 24.04 under WSL, AMD Ryzen 7 9800X3D, Rust 1.100.1, `memchr` 2.8.4 and `ppmd-turbo` 0.2.3.

1. Take `crates/engine/src/qf/v7_pairs.rs` from `6f9d8d5` as the baseline. Use `f7db864` for the intermediate measurement or the revised file for the final one (SHA-256 `a7cdd17483e4166291acdd82271beb4a815ee39c9d601e6737d1ad26b2eea59e`). Compile both as sibling modules with their parent’s `FRAME` set to `4 << 20`.
2. Start a fresh single-threaded process for each sample and variant, pinned to logical CPU 4 with `taskset -c 4`. Read exactly the first 4,194,304 bytes of the original Silesia file into memory before timing. Pass the full frame length as the output limit.
3. Time `encode` and, only on acceptance, `decode` separately with `Instant`. Decode only locally generated output. Sample the process high-water mark (`VmHWM` in `/proc/self/status`) after each stage. The second measurement covers the whole process to that point, including encoding.
4. Outside the timers, compare the restored bytes with the raw input and compare each payload byte for byte with the first payload for that sample. The CSV records payload SHA-256 for auditing. A zero payload and blank decode fields mean the trial declined the input.
5. Exclude warmup round 0. For rounds 1–6, rotate the sample list by one place each round and run the revision first on odd rounds. Report each metric’s median and divide baseline median encode time by revised median encode time for speedup.
