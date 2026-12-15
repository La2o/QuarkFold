# Compact v6 Small extraction scheduling

These Windows x64 tests compare two development readers on the same existing archives. [The baseline](https://github.com/La2o/QuarkFold/commit/e8d463a50e21a16d77fb272d437809b39b31e484) already limits simultaneous PPMd models on compact archives. The candidate saved about **16 MiB on Canterbury at automatic settings** in both trials. We saw no clear speed advantage. Calgary kept the original schedule.

## Scheduling rule

Each PPMd model reserves 16 MiB. For compact batches that qualify for four or more simultaneous models, the reader simulates assigning jobs from largest packed payload to smallest to the least busy of three workers. It uses three only when the estimated workload on each worker fits within the cost of the first job. Other codecs can use the remaining threads.

Estimated cost is `packed_bytes + floor(raw_bytes / 16) + 6144`. The fixed 6 KiB in packed-byte equivalents represents model initialization on each job. This heuristic prevents a long series of tiny payloads from appearing costless. The weights are estimates for scheduling. The existing worker budget remains an upper bound. Frame ordering on output, checksums and the archive writer stay unchanged.

## Results

Median wall time in milliseconds and median peak process working set in MiB. The two corpora have been used for tuning. Small time differences can reflect noise. All 360 measured extractions and all warmups restored the original paths and bytes.

[First trial](sched-first.csv) used automatic memory and 36 rotated rounds per corpus. The `bytes` arm tried a specialized single-byte input reader for the PPMd range decoder. It showed no benefit and was discarded.

| Corpus | Baseline ms / MiB | Compact ms / MiB | Bytes ms / MiB |
| --- | ---: | ---: | ---: |
| Calgary | 76.51 / 74.63 | 76.80 / 74.64 | 76.69 / 74.62 |
| Canterbury | 49.15 / 74.37 | 49.04 / 58.23 | 49.59 / 74.37 |

[Repeat](sched-repeat.csv) used 24 alternating rounds per budget on Canterbury. At 64 MiB the existing budget already allowed only three concurrent PPMd models.

| Budget | Baseline ms / MiB | Compact ms / MiB |
| --- | ---: | ---: |
| Automatic | 49.57 / 74.39 | 49.34 / 58.25 |
| 64 MiB | 48.99 / 58.14 | 48.64 / 58.16 |
| 256 MiB | 45.23 / 90.44 | 44.39 / 58.18 |

## Repeat the comparison

The local test machine used a Ryzen 7 9800X3D and 64 GiB RAM. We used existing v6 Small archives created once with QuarkFold 0.5.0 using `--preset small --memory-mib 256`. File metadata can affect archive hashes.

| Input | Source bytes | Archive bytes | Archive SHA-256 |
| --- | ---: | ---: | --- |
| Calgary | 3,251,493 | 758,125 | `0fad2580b18036dd86eb1f41e45cbe4411ce1ef4364481611e94983c3750ffcc` |
| Canterbury | 2,810,784 | 416,848 | `5f3eee7733878411c3212502dd7a76e8f0f34e842731bf473876d3725e286bd3` |

For the two retained arms, build the baseline commit and the candidate separately with `cargo build --locked --release -p quarkfold`. Set `$base` and `$candidate` to the resulting executables. From the repository root with the [public inputs](../../BENCHMARKS.md#reproduce), this equivalent check generates fresh reference archives using the baseline and runs the readers in rotation. The harness uses a different CSV layout and omits the discarded third reader.

```powershell
python -B scripts/v6_restore_compare.py $base $candidate artifacts/next/data/calgary artifacts/canterbury --preset small --memory 0 --runs 36 > auto.csv
python -B scripts/v6_restore_compare.py $base $candidate artifacts/canterbury --preset small --memory 0 64 256 --runs 24 > repeat.csv
```

For exact input control, reuse one fixed archive per corpus. Run `quarkfold extract ARCHIVE NEW_FOLDER --threads 8` with `--memory-mib 64` or `--memory-mib 256` for explicit budgets. Zero in the CSV means omit the option. Use [archive_trials.py](../../scripts/archive_trials.py) functions `timed` and `verify` to time from process start through exit and compare all file paths and bytes outside the timer. Each extraction gets a new directory. Discard one verified warmup per method and budget, rotate the starting reader each round and keep every measured result. CSV `order` starts at zero and `kib` is peak process working set in KiB. Caches stayed warm.
