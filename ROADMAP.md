# QuarkFold roadmap

Target milestone **0.5.0**. The current public format stays on v5 while indexed v6 runs in the opt-in build. Keep this checklist in execution order. Record evidence and open targets after each pass. A completed investigation can still have an unmet performance goal.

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

## Release checks

- [ ] Freeze the v6 format and test older archives and new readers across Windows, Linux and macOS.
- [x] Check encrypted and selective restores, malformed archives and failed writes on Windows. [Reader compatibility results](benchmarks/v6-roadmap/README.md#reader-compatibility).
- [ ] Repeat comparisons on the final candidate and get independent validation before changing defaults.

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

## Windows validation

- [x] Run 152 hybrid tests plus the optional in-memory, solid 7z and password interoperability tests. Confirm that the new Small archives still open with the previous Small reader. The live update service check was outside this pass.
- [x] Regenerate tables from the raw measurements and run all nine benchmark checks. Include the [CPU-only probe](benchmarks/v6-roadmap/gpu/README.md) as a fallback check.
- [x] Build both configurations in release mode. Pass 136 standard tests, including restoration of v1 through v5 archives, both Clippy checks and formatting.

## Next pass

Begin with item 1. Revisit Small extraction on freshly created archives now that numeric and four-symbol frames can avoid the more expensive models. Compare equal memory targets as well as the faster 256 MiB setting. Preserve the separate results for old archives.
