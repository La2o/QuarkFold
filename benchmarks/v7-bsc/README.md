# Can v7 match Fast extraction at Small's size?

[Webster and Mozilla follow-up](../v7-restore/README.md) · [Per-file results](RESULTS.md) · [Raw restores](read.csv) · [Creation checks](creation.csv) · [Format](../../QFOLD-V7.md) · [Native build and notices](BUILD.md)

**Compact took 555 ms to extract the 23 one-frame inputs, down from 1,504 ms for v7 Small.** It also saved 165,404 archive bytes. The released Fast preset still led at 197 ms. Compact beat 7-Zip on time for 12 of 23 inputs and on both size and time for 10.

On the complete Silesia files, serial Compact took 1,422 ms against 4,102 ms for Small, 1,173 ms for 7-Zip and 255 ms for Fast. Its archives used 499,280 fewer bytes than Small and 3,246,239 fewer than 7-Zip. Compact beat 7-Zip on time for five of twelve files and on both size and time for four. **Fast still won every serial timing across both suites.**

Parallel Compact reduced the full-suite total to 640 ms on the same archives. The highest median peak working set rose from 27.04 to 90.61 MiB. The two most expensive serial restores were Webster at 410 ms and Mozilla at 313 ms. Together they accounted for 51% of total serial time.

## What changed

Each frame starts with the exact v7 Small choice. A new representation can replace it only if the entire payload fits, including any transform parameters. Compact kept 16 archives unchanged in size and shrank 19. No frame grew in either set.

- For spatially correlated 16-bit data, the [Rust predictor](../../crates/engine/src/qf/v7_predict.rs) separates residuals into two byte planes and compresses them with Zstandard. This helped both MR and X-ray images.
- For PPMd frames the optional [native trial](../../crates/engine/examples/v7_research/bsc.rs) tries libbsc BWT with LZP and fast, static or adaptive QLFC coding. A [reversible line-wrap predictor](../../crates/engine/examples/v7_research/wrap.rs) let all ten Webster frames use the fast coder. The encoder inferred the wrap column from each frame.
- The one-frame suite retained PPMd on one of twelve original PPMd frames. The complete files retained it on two of twenty-two. Existing Small archives can use the parallel reader directly. Codec changes require a new archive.

## How to read these results

These are local Windows x64 lab measurements on a Ryzen 7 9800X3D with warm caches. The 23 one-frame inputs are 12 Silesia prefixes of up to 4 MiB plus 11 complete dependency TARs. The second set contains the 12 full Silesia files. They overlap, so their totals stay separate. Development used these same inputs. Test on independent data before generalizing.

The comparison uses the released format's **v6 Fast** preset and the v7 lab's **pack** speed control separately. V6 and 7-Zip store file metadata and restore into a directory. V7 stores one file's bytes and writes directly to a new output path. It lacks directory handling, passwords and selective extraction. The 7-Zip control uses 7za 26.06 x64, level 9, solid, with eight requested creation threads. V6 Fast requests eight creation threads too. The 7-Zip, v7 pack and v7 Small archives match the previous recorded SHA-256 values. All restore times were measured again.

Each method ran once as a warmup, then once per position in a cyclic rotation. Each timed extraction included a fresh process and real output writes. Serial controls use one extraction thread. Parallel Small and Compact run up to four frame decoders plus a caller for ordered writes and hashing. Each shares its exact archive with the corresponding serial control. All 1,163 measured extractions and 199 warmups were compared byte for byte after timing. The summary adds per-file median times and reports the largest per-file median peak working set. Near ties can change between runs.

The [creation check](check_creation.py) separately rebuilt all 35 Compact archives from raw inputs. Each was byte-identical to the corresponding refinement of the cached Small archive. Six jobs ran concurrently and compilation overlapped part of that check, so its recorded durations are unsuitable for comparing encoder speed. Extraction ran separately after the builds finished. Compact still pays for Small's full search plus extra trials.

**Trusted research data only.** The native decoder assumes valid entropy data. This build checks each compressed block against a SHA-256 fingerprint emitted separately by the local encoder. Using sender-provided fingerprints would defeat the check. The timing includes verification inside the process. Archive sizes exclude the harness's local text files containing the archive and block hashes. Those files add 2,178 bytes across the one-frame suite and 2,046 across the full files. The ordinary Cargo build omits the native codec. The production app cannot open these research files.

## Reproduce on Windows

Use 64-bit Python 3.11 or newer. Follow the [input setup](../single-restore/README.md#reproduce) with Silesia in `artifacts/silesia` and the locked packages in `artifacts/round071/locked`. Prepare the [one-frame cache](../v7-small/README.md#reproduce-on-windows) with `trial.py pack` using `--work artifacts/no-loss/trial`, and the [complete file cache](../v7-small/SILESIA.md) using `--work artifacts/release090/whole`. Use matching 7-Zip and input timestamps. The runner refuses mismatched cached hashes.

Follow the [native prerequisites](BUILD.md), then run from the repository root with fresh output paths.

```powershell
.\benchmarks\v7-bsc\build-bsc.ps1
cargo build --locked --release -p quarkfold
$native = (Resolve-Path artifacts/v7text/native).Path
cargo rustc --locked --release -p quarkfold-engine --example v7_research --features v7-lab -- --cfg qfold_bsc -L "native=$native"
$lab = 'target/release/examples/v7_research.exe'
$work = 'artifacts/compact-run'
$opts = @('--lab',$lab,'--work',$work,'--cli','target/release/quarkfold.exe','--seven','artifacts/x64/7za.exe')
python -B benchmarks/v7-bsc/measure.py @opts --prepare-only
python -B benchmarks/v7-bsc/check_creation.py --lab $lab --work $work --jobs 6 --csv artifacts/compact-creation.csv
python -B benchmarks/v7-bsc/measure.py @opts --read-only --csv artifacts/compact-read.csv
```

Run `python -B benchmarks/v7-bsc/report.py` to regenerate the tables from the checked-in CSV. For a new run, append `--csv artifacts/compact-read.csv --output artifacts/compact-results.md`.

| Windows executable or library | SHA-256 |
| --- | --- |
| v7 native lab | `3237a0e409bb4792f0a52815ba9c895b3e9f898950c4bb88843226221b83453d` |
| v6 CLI 0.9.0 | `0737b66271d259736ffd8f0a03b2a1da70802ceb1745fdab3c68a54be6789ae4` |
| 7za | `dd3757f31c97e33776f2590317d4fb12f2da075db3dbb1e3f94d0f2a01d84ffa` |
| libbsc static library | `1c99e5841128458b2b0e438110a7b3bd7005fe3a1672d22f357c7e036338983f` |
