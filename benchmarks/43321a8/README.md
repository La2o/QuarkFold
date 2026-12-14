# How the defaults compare

[All medians](TABLES.md) · [QuarkFold and external programs](native.csv) · [CPU scaling](cpu.csv) · [ZIP and 7Z changes](defaults.csv)

Across three public inputs and **eight compressed formats**, QuarkFold had a lower median creation time in **17 of 24** comparisons and made smaller archives in **5 of 24**. It did both in two cases, Gzip on Large Corpus and Bzip2 on Canterbury. These counts omit uncompressed TAR and give each input/format combination equal weight. Small differences can be timing noise.

- **ZIP** took 69–80% less time to create archives than 7-Zip here, but they were 4.6–9.4% larger.
- **7Z** produced 0.09–0.64% smaller archives than 7-Zip and took about twice as long. Solid groups reduced size compared with the previous QuarkFold default on both Calgary and Canterbury.
- **Brotli** showed the largest size tradeoff. Its standalone defaults took substantially longer and gave smaller output. Our archives were 14.8–29.4% larger.
- **Max CPU** cut QFold Balanced creation on Silesia from 104.37 to 85.77 ms at the same size, while peak memory rose from 83.3 to 145.1 MiB. Fast with Max CPU took 66.19 ms and added 5,336,025 bytes. Both ZIP presets were slightly slower with Max CPU here.

### Follow-up on large ZIP entries

The 512 KiB ZIP level comparison added about 11 ms on a 64 MiB pseudorandom file. [5a61704](https://github.com/La2o/QuarkFold/commit/5a61704) now tries the quick 24 KiB Store check first. In a new three-pass comparison, the dense file took 31.45 ms versus 31.35 ms for the earlier 3b886d9 baseline. The sparse case took 124.85 versus 131.45 ms and added 2,142 bytes. The text prefix took 732.91 versus 714.19 ms at the same size. The two trial series were run separately, so compare each against its own baseline. The initial results remain in [defaults.csv](defaults.csv). Repeat the tuning command below with the newer binary to produce [refined.csv](refined.csv).

The revised Windows CLI SHA-256 is `7700998a33ff24141743f0acbcad14a6eb02aec7e89cdbbbc704033404e0363c`. In a separate ZIP64 check a synthetic 4,294,979,641-byte input with markers around the 4 GiB boundary passed QuarkFold and 7-Zip integrity checks and a byte comparison with Python's ZIP reader. This highly compressible file tests large offsets and lengths. It does not represent a typical memory capture.

## Method

Windows x64, Ryzen 7 9800X3D, 16 logical processors, 64 GiB memory. See the [host and input details](../../BENCHMARKS.md#how-we-measured). This build is [43321a8](https://github.com/La2o/QuarkFold/tree/43321a8) with Windows CLI SHA-256 `5edff430ffbf96bb01381bf5088c80f89fff5780e6f8abf7b83f8bd27718430f`. It includes changes to ZIP sampling, the 7Z creation preset, progress tracking and the optional CPU limit. The [wider archive matrix](../3b886d9/RESULTS.md) is a separate, earlier development build.

**Defaults.** Each tool used its own level and thread defaults. The 162 trials cover Calgary, Canterbury and Large Corpus with three runs each for nine formats and two programs. The script shuffles the first pass and rotates the order for each subsequent pass. Each timing includes process launch and filesystem work. After testing and restoring each archive, we also extracted it with the other program. Both restores had to match every file path and byte. Cross-extraction is outside the timed results.

| Format | External program | What the comparison includes |
|---|---|---|
| ZIP, 7Z | 7-Zip Extra 26.06 | `7za a -tzip` or `7za a -t7z` with no level or thread switches. |
| TAR | GNU tar 1.35 | Uncompressed packaging. GNU tar testing lists entries. |
| TAR + Zstandard | Zstandard 1.5.7 | GNU tar piped to the standalone compressor. |
| TAR + Gzip | Gzip 1.15 | Same pipeline. |
| TAR + Bzip2 | Bzip2 1.0.8 | Same pipeline. |
| TAR + Brotli | Brotli 1.2.1 | Same pipeline. |
| TAR + XZ, TAR + LZMA | XZ Utils 5.8.4 | Same pipeline, with `--format=lzma` for the LZMA stream. |

A pipeline pays for two processes and a Windows pipe. Different TAR implementations can encode different headers for the same files. The results measure complete archive operations. They cannot show which codec library is intrinsically faster. The test commands also check different things. Standalone codec tests check the compressed stream. The full restore is the common correctness check. The comparison omits LZ4, Lzip and Snappy because standalone CLIs were unavailable. QFold has no independent reference program.

**ZIP and 7Z defaults.** The [previous development build](../3b886d9/RESULTS.md) and current CLI both requested eight threads. A third trial used the new build's explicit Fast preset. The isolated ZIP cases are 64 MiB each. The first uses 4 KiB pages with about 80% zeros and the remainder pseudorandom. The second is pseudorandom. The third uses the first 64 MiB of enwik9. The 7Z cases use Calgary and Canterbury. Each archive passed QuarkFold restore, a byte check and 7-Zip's integrity test. Python's zipfile module independently read and compared every ZIP. Sampling cannot guarantee a specific size on unsampled data.

**Max CPU.** Four passes per format and preset on Silesia rotate all four configurations through every position. QuarkFold checked and restored all 48 archives. The CSV contains requested modes. Actual worker counts depend on file sizes, available parallelism and codec limits. Serial ZIP entries stay serial.

## Reproduce

Prepare [the original downloads](../../BENCHMARKS.md#reproduce) and expand Calgary and Large Corpus [as in the paired comparison](../3b886d9/RESULTS.md#reproduce). Use the two indicated release-profile builds and place the external programs on PATH, or supply explicit executable paths with `--7za`, `--tar`, `--gzip`, `--brotli`, `--bzip2`, `--zstd` and `--xz`. For plain TAR keep the temporary folder and inputs on the same drive. Run serially in PowerShell 7.4 or later.

```powershell
$cli = 'target/release/quarkfold.exe'
$previous = 'artifacts/3b886d9/quarkfold.exe'
$out = New-Item -ItemType Directory artifacts/settings
python scripts/native_defaults.py $cli artifacts/data/calgary artifacts/canterbury artifacts/data/large > "$out/native.csv"
python scripts/creation_defaults.py $previous $cli artifacts/enwik9 artifacts/data/calgary artifacts/canterbury --seven (Get-Command 7za.exe).Source > "$out/defaults.csv"
python scripts/cpu_scaling.py $cli artifacts/silesia > "$out/cpu.csv"
python scripts/settings_report.py $out
```
