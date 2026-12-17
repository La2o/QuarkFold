# Recheck of file scheduling

[Summary](README.md) · [First comparison](RESULTS.md) · [Earlier trials](TRIALS.md)

The first comparison found slower mixed restores. We kept the reader changes and varied how short file batches run when another worker is creating the folders. The first reader waited until it had enough work for all available writers. The revised reader uses fewer writers for smaller batches, with at least two files per writer. Both use a single writer for fewer than four files.

In these CSVs **before** is the previous development build c512abf. **Original** is the first candidate from [the preceding experiment](RESULTS.md), and **after** is the revised schedule. Timings include launch and exit unless marked CLI. Negative time changes mean faster extraction. A check marks the highest measured throughput.

The [retained reader](retained/RESULTS.md) combines the two schedules based on the number of directories.

## Full extraction immediately after creation

[Mixed](dispatch-mixed.csv) · [Tables](dispatch-tables.csv) · [Applications](dispatch-apps.csv)

| Input | Control | Control ms | After ms | Time change | Paired change ms | After wins | CLI ms (control → after) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | original | 9,499.03 | 9,459.76 | -0.41% | +133.35 | 1/3 | 9,490.0 → 9,452.0 |
| mixed | before | 9,851.46 | 9,459.76 | -3.98% | -478.44 | 2/3 | 9,845.0 → 9,452.0 |
| tables | original | 678.42 | 708.70 | +4.46% | +31.71 | 2/6 | 671.0 → 701.0 |
| tables | before | 701.76 | 708.70 | +0.99% | -12.42 | 3/6 | 694.5 → 701.0 |
| applications | before | 2,083.49 | 2,056.93 | -1.27% | -26.56 | 2/2 | 2,076.0 → 2,050.0 |

## Extract from one saved archive

[Mixed](dispatch-fixed.csv) · [Tables](dispatch-fixed-tables.csv). Both readers used the same archive produced by c512abf. The peak columns give median process peak working set during extraction.

| Input | Before ms | After ms | Before MiB/s | After MiB/s | Time change | Paired change ms | After wins | Peak MiB (before → after) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | 8,820.79 | 8,986.18 | 1,159.70 | 1,138.36 | +1.88% | -27.63 | 2/4 | 84.40 → 82.48 |
| Tables | 643.86 | 649.24 | 2,385.61 | 2,365.85 | +0.83% | +26.18 | 2/6 | 55.98 → 55.67 |

## Time, throughput, archive size and memory

The first throughput and peak columns describe creation. The second pair describes extraction.

| Input | Build | Files | Archive bytes | Create ms | MiB/s | Peak MiB | Extract ms | MiB/s | Peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| mixed | original | 5,274 | 6,149,436,678 | 7,941.39 | 1,288.12 | 185.09 | 9,499.03 | 1,076.90 | 82.43 |
| mixed | before | 5,274 | 6,149,436,678 | 7,988.89 | 1,280.46 | 186.90 | 9,851.46 | 1,038.37 | 84.41 |
| mixed | after | 5,274 | 6,149,436,678 | 7,879.73 | ✅ 1,298.20 | 185.86 | 9,459.76 | ✅ 1,081.37 | 82.46 |
| tables | original | 513 | 449,803,907 | 1,277.37 | ✅ 1,202.47 | 142.66 | 678.42 | ✅ 2,264.10 | 55.71 |
| tables | before | 513 | 449,803,907 | 1,311.59 | 1,171.10 | 141.70 | 701.76 | 2,188.79 | 55.91 |
| tables | after | 513 | 449,803,907 | 1,309.33 | 1,173.12 | 142.55 | 708.70 | 2,167.35 | 55.66 |
| applications | before | 1,057 | 413,587,666 | 1,295.63 | 1,185.52 | 140.38 | 2,083.49 | 737.22 | 62.80 |
| applications | after | 1,057 | 413,587,666 | 1,247.60 | ✅ 1,231.16 | 140.34 | 2,056.93 | ✅ 746.74 | 62.45 |
