# Compact single-thread extraction

[All results and file times](RESULTS.md) · [Main measurements](windows.csv) · [Repeat](repeat.csv) · [Confirmation](confirm.csv) · [Rust implementation](../../crates/engine/examples/v7_research/bsc.rs)

**Single-thread extraction was effectively tied on full Silesia.** Across 24 timed restores per file, the optional Windows build reached 170.91 MiB/s, 7-Zip reached 170.02 MiB/s and regular Compact reached 169.52 MiB/s. The previous reader reached 163.68 MiB/s. Regular and tuned Compact reduced total time by 3.4% and 4.2% respectively compared with that reader, at a peak memory cost under 0.5 MiB. Each beat 7-Zip on six of twelve files. All 2,844 restores across the final runs matched byte for byte, including warmups.

7-Zip led the first full serial run. Tuned Compact led both the repeat and confirmation, with a 0.6% throughput lead in the confirmation. The pooled difference of 0.5% is smaller than the variation across runs. On Webster the pooled tuned median fell 9.5% from the previous reader, yet remained 131 ms behind 7-Zip. The initial Mozilla slowdown did not persist in the pooled comparison.

## First run

The optional Windows build reached 162.56 MiB/s against 166.61 MiB/s for 7-Zip. It led on the 23 single-frame inputs (135.87 vs 107.64 MiB/s) and eight TARs (64.64 vs 62.56 MiB/s) in aggregate. On those two groups 7-Zip used less peak memory. Compact retained all 45,395,111 compressed bytes across the 12 full files, 6.9% smaller than the corresponding 7-Zip archives.

Webster accounted for the largest improvement and remaining deficit. Its median fell from 335.31 to 308.04 ms with regular Compact and to 305.03 ms with the optional patch. 7-Zip took 171.88 ms. Mozilla went from 335.09 to 350.10 ms with the patch in a noisy rotation where all four readers varied widely. Mozilla uses Zstandard and LZMA frames, outside the patched decoder.

On full Silesia with parallel extraction, regular Compact took 1.7% longer than the previous build. Tuned took 1.2% less time. Both beat 7-Zip on 11 of 12 files. The regular reader also slipped slightly on the single-frame and extra TAR groups. The tables include every input and all three full serial runs.

## What changed

- **Previous** uses the reader from `08209d8`. **Compact** reuses temporary storage across adjacent block-sorted frames. Each frame rebuilds its own inverse Burrows–Wheeler table. LZP expansion can use the same storage once the sort is complete. The reader updates six groups of dictionary entries together and skips updates for a final run of literal bytes.
- **Tuned** adds the optional [Windows entropy patch](../v7-bsc/entropy/README.md). It keeps the first 16 frequently used symbols in a vector register and changes how the decoder updates the arithmetic interval. Both builds keep the original checks, including local fingerprints and the final output digest.
- We rejected an early allocation strategy. Resizing the table as the frame size changed raised peak memory on full Silesia from 27.03 to 41.76 MiB. The revised code reserves room for a full table once for larger frames and reuses its storage.

## Method

Windows 11 x64, Ryzen 7 9800X3D, Rust 1.100.1, 7-Zip 26.06 x64. The [pinned CPU-only library](../v7-bsc/BUILD.md) had SHA-256 `1c99e5841128458b2b0e438110a7b3bd7005fe3a1672d22f357c7e036338983f`. The optional build and its hash are documented [separately](../v7-bsc/entropy/README.md).

We extracted **separate single-file archives** for 12 full Silesia inputs, 23 single-frame inputs and eight additional TARs. Some prefixes overlap full files. The three Compact readers used exactly the same revision 8 archives. The control used existing LZMA2 level 9 archives. The runner checks source and archive hashes against [earlier runs](../readers-010/README.md) and compares every output byte with the source. No files were recompressed to improve a result.

Each method ran once to warm up and eight more times in rotating order, occupying each position twice. The full Silesia serial repeat reverses the initial order. The winner changed in the repeat, during which all four readers slowed sharply on SAO. We ran one additional confirmation in that same order and kept all three runs. The combined table pools all 24 measured samples per method and file before taking each median. Times include process startup, internal checks, extraction to a fresh path and file writes. The extra byte comparison happens outside the timer. Throughput divides original MiB by the sum of per-file median seconds. Memory is the highest per-file median peak working set. Very small differences can reflect background activity.

Serial runs use `unpack` and 7-Zip `x -mmt=1`. Parallel runs use `unpack-parallel` (up to eight workers plus the caller) and `x -mmt=8`. Each 7-Zip run restores a named file in a directory. The v7 lab restores a file's contents to a specified path. Archive sizes exclude the independent local encoder records required by this research reader. The native decoder still requires trusted, locally generated inputs. These results do not measure directory extraction, creation or untrusted archive support.

## Reproduce on Windows

Use the [same locked inputs and local archive caches](../v7-ppmd/README.md#reproduce). Keep the independent fingerprints from local creation. Never use an archive sender's fingerprint file. Build the previous executable at `08209d8` and the regular reader at the revision under test, using the original library for both. Save each executable separately. Follow the [optional build instructions](../v7-bsc/entropy/README.md) for the third executable. From the repository root, set the paths below to your local copies.

```powershell
$work = 'artifacts/compact-next'
$dir = 'benchmarks/v7-compact-serial'
$opts = @('--previous-lab', "$work/old.exe", '--lab', "$work/v7text.exe",
          '--tuned', "$work/compact-entropy.exe", '--work', $work,
          '--seven', 'C:/Program Files/7-Zip/7z.exe')
python -B "$dir/bench.py" @opts --csv "$work/windows.csv"
python -B "$dir/bench.py" @opts --repeat --csv "$work/repeat.csv"
python -B "$dir/bench.py" @opts --repeat --csv "$work/confirm.csv"
```

The runner requires fresh CSV paths. Run `python -B benchmarks/v7-compact-serial/report.py` to check the committed measurements and regenerate the tables.
