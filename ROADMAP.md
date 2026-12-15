# QuarkFold roadmap

Target milestone **0.5.0**. The current public format stays on v5 while indexed v6 runs in the opt-in build. Keep this checklist in execution order. Record evidence and open targets after each pass. A completed investigation can still have an unmet performance goal.

| Order | Work | Acceptance check | Status |
| --- | --- | --- | --- |
| 1 | Extraction speed | Compare Small on identical archives, aim to beat solid 7z level 9 while retaining the size advantage. | Faster, 7z goal open |
| 2 | Memory | Bound decoder work by the memory setting and measure peak memory at multiple budgets. | Worker limits measured |
| 3 | Independent benchmarks | Freeze inputs outside the tuning set. Rotate run order, verify restores and publish losses alongside wins. | Measured locally |
| 4 | Adaptive compression | Choose codecs by block content. Check speed, archive size and reversibility on varied inputs. | Pending |
| 5 | Large files | Improve the 50–200 GB path. Measure throughput and check memory scaling. | Pending |
| 6 | Reliability | Test damaged data and interruptions. Preserve original data and allow a clean retry. | Pending |
| 7 | GPU | Measure end-to-end costs including transfers. Keep CPU fallback unless acceleration pays off. | Pending |
| 8 | Interface | Improve progress and operation feedback in both themes. | Pending |

## Release checks

- [ ] Freeze the v6 format and test older archives and new readers across Windows, Linux and macOS.
- [ ] Check encrypted and selective restores, malformed archives and failed writes.
- [ ] Repeat comparisons on the final candidate and get independent validation before changing defaults.

## Work log

Starting point on 2026-12-15 is `26d95f0`. [Previous measurements](benchmarks/v6-tuning/README.md) show four Small size wins and four extraction losses against 7-Zip and RAR. These inputs were used for tuning.


### 1–3. Decode speed, memory and held-out inputs

- [x] Replaced the fixed three-frame Small queue. Verified full extraction with four rotated runs per method. At 256 MiB, median time fell 20–44% on four corpora. The wider queue raised peak RAM. 7-Zip still extracted faster on all four.
- [x] Budgeted model and frame allocations. At 64 MiB the largest measured median peak was 56.05 MiB. Silesia took 4.62 s versus 1.27 s at 256 MiB. Process memory is a separate measurement.
- [x] Froze CPython release notes, a Windows DLL, a pip wheel and SQLite C source before changing encoder selection. [Tables and raw results](benchmarks/v6-roadmap/README.md).
- [ ] Close the remaining extraction gap without giving up the size wins. Evaluate PPMd cost on the critical path and try more even frame sizes. Repeat on a separate machine.
