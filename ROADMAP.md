# QuarkFold roadmap

**QuarkFold 0.5.0** defaults to indexed v6 Balanced in the desktop app and CLI. Select v5 to share with 0.4.0 users. Keep this checklist in execution order. Record evidence and open targets after each pass. A completed investigation can still have an unmet performance goal.

## 0.6.0 development

Keep v6 as the default. Use the published 0.5.0 binaries for comparisons. Only count a restore after checking all paths and bytes. Report creation time, extraction time, peak memory and size together.

| Priority | Work | Acceptance check | Status |
| --- | --- | --- | --- |
| 1 | V6 extraction | Compare identical Small and Balanced archives against 0.5.0. Include 7-Zip for Small. | Measured, [Silesia faster, Calgary slower](benchmarks/v6-restore-060/README.md). 7-Zip remains faster on Small. |
| 2 | Memory | Measure peak working set at multiple budgets and avoid regressions on large archives. | Measured at 64, automatic and 256 MiB. Reduced raw buffer use. Some Balanced peaks rose. |
| 3 | Adaptive compression | Evaluate block encodings on measured inputs and preserve the v6 wire format. | Small now stops losing encoders early. Same sizes on all nine paired cases. |
| 4 | Large files | Check sustained throughput, bounded memory and exact restores on sparse and mixed data. | Byte checks passed on mixed data, 1 GiB sparse and a [50 GiB interrupted backup](benchmarks/v6-development/README.md#restart-after-forced-interruption). The separate 50 GiB sparse test passed integrity. |
| 5 | Pause and resume | Park active jobs, cancel while paused and resume interrupted creation safely. | Implemented pause, cancel and restart with opt-in unencrypted v6 checkpoints. Source files are reread. |
| 6 | Archive editing | Add, remove and rename members, preserving the original on failure. | Implemented for ZIP, 7z and QFold. Rebuild to a new verified archive. Protected edits use the CLI. |
| 7 | Background jobs | Queue multiple jobs and control each job without losing errors. | Implemented a session queue for creation, with per-job results and delayed password entry. |
| 8 | Desktop | Expose progress and queue controls in both themes at compact sizes. | Compact layout tests passed in both themes. Manual multi-display checks remain. |
| 9 | Independent benchmarks | Compare the release and new code with rotated run order and held-out data. | [Local paired trials](benchmarks/v6-development/README.md) include held-out Python source. External replication remains open. |

### Validation so far

- [x] Windows x64 and Ubuntu 24.04 under WSL 2 each passed the release workspace suite (171 tests), 6 v6 lab tests and 12 v7 lab tests. Both passed Clippy with warnings denied. Windows also passed the three optional engine tests, formatting and the Zarr crate build check. The live update service check was skipped.
- [x] Run the CLI compatibility script on Windows and Linux. Windows additionally checked the previous readers. Version 0.4.0 reads v2/v5 and rejects v6 as expected. Version 0.5.0 extracted checkpointed and edited v6 archives byte for byte.
- [x] Preserve both [initial and isolated paired results](benchmarks/v6-development/README.md). Small creation on the held-out Python sources was essentially tied in the isolated run. All nine archive sizes matched across versions.

### Before releasing 0.6.0

- [x] Interrupt a 50 GiB non-sparse synthetic backup, restart with verified frames, compare all 51 restored files byte for byte and check scratch space.
- [ ] Investigate cleanup of temporary outputs after a forced process exit. Avoid touching files owned by other jobs.
- [ ] Repeat Small restores on Calgary and Silesia under controlled load. Track 7-Zip and v6 at each memory target.
- [ ] Exercise the desktop on mixed-DPI displays, close with pending jobs, and check cancellation during editing.
- [ ] Run macOS and hosted CI, then validate Windows installation, Explorer integration and upgrades separately from the installed 0.5.0.

## V7 research

Keep prototypes isolated from the archive writer and from private research. Check exact restoration before evaluating savings. Include all required dictionary bytes and identify any base file needed for a restore.

- [x] [Test distant reuse and base-dependent incremental changes](QFOLD-V7.md). A synthetic distant repeat shrank by 15.9%. The incremental example needs its original 8 MiB base.
- [x] Measure trained dictionaries and executable, SQLite and 16-bit raster filters. Revision 2 improved the lab results. V6 still won size and creation on all three profile inputs.
- [x] [Compare the zero-page compactor including transfers](benchmarks/v6-development/README.md#gpu-decision). CPU won on the test machine.
- [ ] Measure dictionary reuse and incremental deltas across independent real-world backup versions, including storage for retained bases.
- [ ] Consider a format change only after independent measurements and review of the reader and recovery plan.

## 0.5.0 history

| Order | Work | Acceptance check | Status |
| --- | --- | --- | --- |
| 1 | Extraction speed | Compare Small on identical archives, aim to beat solid 7z level 9 while retaining the size advantage. | Faster, 7z goal open |
| 2 | Memory | Bound decoder work by the memory setting and measure peak memory at multiple budgets. | Worker limits measured |
| 3 | Independent benchmarks | Freeze inputs outside the tuning set. Rotate run order, verify restores and report losses alongside wins. | Measured locally |
| 4 | Adaptive compression | Choose codecs by block content. Check speed, archive size and reversibility on varied inputs. | Verified on four inputs |
| 5 | Large files | Improve the 50–200 GB path. Measure throughput and check memory scaling. | Sparse 1–200 GiB measured |
| 6 | Reliability | Test damaged data and interruptions. Preserve original data and allow a clean retry. | Recovery and retry verified |
| 7 | GPU | Measure end-to-end costs including transfers. Keep CPU fallback unless acceleration pays off. | CPU retained for sparse pages |
| 8 | Interface | Improve progress and operation feedback in both themes. | Both themes checked |

## 0.5.0 release checks

- [x] Assign v6 the `QFAR` version 6 header. Keep indexed preview archives readable. Offer v5 explicitly in Add, Compare and the CLI.
- [x] Verify v1 through v6 fixtures on Windows. Confirm that 0.4.0 restores the candidate's v5 outputs and rejects v6.
- [x] Build the desktop and CLI from `1ef76f8` on Ubuntu 24.04 LTS x86-64 under WSL 2. All 153 standard workspace tests and six codec example tests passed, along with formatting, Clippy and the CLI compatibility script. Four optional workspace tests were skipped.
- [x] Exchange v5, v6 Balanced and v6 Small archives between Windows and Ubuntu under WSL 2. All six full restores matched the original paths and bytes, including an Arabic filename and an empty directory. Each selective restore returned just the requested copy and its parent directories.
- [x] [Windows, Linux, macOS and Zarr passed](https://github.com/La2o/QuarkFold/actions/runs/49441542281), including installation and uninstallation on Windows.
- [x] Check encrypted and selective restores, malformed archives and failed writes on Windows. [Reader compatibility results](benchmarks/v6-roadmap/README.md#reader-compatibility).
- [x] [Hosted comparisons](https://github.com/La2o/QuarkFold/actions/runs/49441542255) verified 432 restores. [Release 0.5.0](https://github.com/La2o/QuarkFold/releases/tag/v0.5.0) shipped from `dcb5ca4`.

## Work log

Starting point on 2026-12-15 is `26d95f0`. [Previous measurements](benchmarks/v6-tuning/README.md) show four Small size wins and four extraction losses against 7-Zip and RAR. These inputs were used for tuning.

### 1–3. Decode speed, memory and held-out inputs

- [x] Replaced the fixed three-frame Small queue. Verified full extraction with four rotated runs per method. At 256 MiB, median time fell 20–44% on four corpora. The wider queue raised peak RAM. 7-Zip still extracted faster on all four.
- [x] Budgeted model and frame allocations. At 64 MiB the largest measured median peak was 56.05 MiB. Silesia took 4.62 s versus 1.27 s at 256 MiB. Process memory is a separate measurement.
- [x] Froze CPython release notes, a Windows DLL, a pip wheel and SQLite C source before changing encoder selection. [Tables and raw results](benchmarks/v6-roadmap/README.md).
- [ ] Close the remaining extraction gap without giving up the size wins. Evaluate PPMd cost on the critical path and try more even frame sizes. Repeat on a separate machine.

### 4–6. Encoding, large files and resilience

- [x] Compare numeric rows, compressed rows and four-symbol runs against LZMA, PPMd and their transforms in Small. Existing v6 tags suffice. The reader remains compatible with earlier indexed streams.
- [x] For long uniform runs, reuse a worker slot's verified fill result when length and every byte match. Test changed tails, changed fills and different lengths.
- [x] Extend QFR recovery to restore hash-confirmed all-zero chunks without using up stripe parity. One additional unknown chunk per stripe is still the maximum. Preserve the source and reject two unknown losses.
- [x] Verify cancellation while draining output and cleanup after a partial staged extraction. Check a retry to the same path. Hard power-loss recovery remains separate.
- [x] [Encoder checks](benchmarks/v6-roadmap/TABLES.md#small-encoder-regression-checks) covered numeric telemetry, a four-symbol file, a mixed archive and a constant file. The updated writer reduced size by 13.3% on telemetry and 2.6% on the four-symbol file. Creation was slightly slower on telemetry and Canterbury.
- [x] [Sparse scale checks](benchmarks/v6-roadmap/TABLES.md#balanced-on-synthetic-sparse-files) included byte comparisons at 1 and 50 GiB. The 200 GiB archives matched the baseline byte for byte and passed integrity testing. Peak creation memory stayed around 62–64 MiB. Throughput at 200 GiB was effectively unchanged.
- [ ] Broaden the large-file test beyond sparse files and repeat with full output comparison at 200 GiB. Benchmark encrypted jobs separately.

### 7–8. Hardware and desktop feedback

- [x] Rebuilt and reran the [D3D11 probe](benchmarks/v6-roadmap/gpu/README.md) with nine measured rounds on a GeForce RTX 4090. The CPU won all four page-compaction comparisons with transfers included. Keep the CPU path. Reconsider GPU offload for workloads with much more computation per byte or data already in GPU memory.
- [x] Show remaining bytes in the current phase, elapsed time since the last progress change after five seconds, cancellation status and worker-memory guidance. File changes and archive writes reset the inactivity timer.
- [x] Check the progress panel at 830 × 480 in both themes and the activity timer with synthetic progress events.

## Windows validation before switching the default

- [x] Run 152 hybrid tests plus the optional in-memory, solid 7z and password interoperability tests. Confirm that the new Small archives still open with the previous Small reader. The live update service check was outside this pass.
- [x] Regenerate tables from the raw measurements and run all nine benchmark checks. Include the [CPU-only probe](benchmarks/v6-roadmap/gpu/README.md) as a fallback check.
- [x] Build both configurations in release mode. Pass 136 standard tests, including restoration of v1 through v5 archives, both Clippy checks and formatting.

## Windows 0.5.0 candidate

- [x] Run 153 workspace tests, three additional engine tests, six single-stream example tests, and nine benchmark tests. Check formatting, workspace and Zarr Clippy, and the portable CLI. The live update check was skipped.
- [x] Run `python -B scripts/qfold_compat.py --previous PATH_TO_0.4.0_CLI`. Verify default, Small, v5, --indexed and legacy output. Restore four older indexed preview archives and compare paths and bytes. Check a 1 GiB sparse restore. Verify all 125 trials in the v5 regression suite against 0.4.0. Adaptive v5 matched the previous writer's size on all five datasets.
- [x] Compare Balanced on the same four inputs with four alternating runs per version. The Windows x64 CLI used default settings, adding only `--v5` for compatibility. Each of the 32 restores matched all original file paths and bytes. [Raw measurements](benchmarks/v6-roadmap/candidate-balanced.csv) include process startup and disk I/O. These are local checks on familiar inputs. Small timing differences may be noise.

| Corpus | v5 bytes | v6 bytes | v5 create / restore (ms) | v6 create / restore (ms) |
|---|---:|---:|---:|---:|
| Canterbury | 630,019 | 630,019 | 12.52 / 9.73 | 12.00 / 9.88 |
| Calgary | 1,045,720 | 1,045,720 | 14.11 / 12.19 | 14.23 / 12.13 |
| Large Corpus | 3,111,675 | 2,888,853 | 22.70 / 12.65 | 21.38 / 10.85 |
| Silesia | 63,591,101 | 62,961,387 | 123.78 / 83.50 | 120.06 / 73.71 |

Times are medians. Silesia restored faster with v6, while median peak working set during extraction rose from 39.7 to 50.9 MiB. Check memory on other machines before release.

## Follow-up from 0.5.0

Begin with item 1. Revisit Small extraction on freshly created archives now that numeric and four-symbol frames can avoid the more expensive models. Compare equal memory targets as well as the faster 256 MiB setting. Preserve the separate results for old archives.
