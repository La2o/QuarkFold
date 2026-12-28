# Shared blocks for Small

**Small archives are 1.83% smaller together, and none of the 15 test sets grew.** Git for Windows, a Python installation and source files gained the most. Creating them takes 28 to 31% less time in all, and extracting them 6% less. Folders from a Small archive open faster with the new reader in most cases, but a single small file can take longer to open.

**Balanced and Fast archives stay exactly the same.** Creating Balanced archives takes about as long as before. The format is still stable v6, and QuarkFold 0.15.1 and 0.5.0 open the new archives.

These results cover a development build on Windows. Nothing here is part of a release.

## Size and creation

| Files | Count | MiB | 0.15.1 bytes | New bytes | Change | New vs 7-Zip Normal | Creation, seconds | Change | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Backup | 307 | 214.5 | 113,548,859 | 112,948,661 | -0.53% | +2.82% | 31.85 → 16.86 | -47% | 194 → 190 |
| Silesia | 12 | 202.1 | 46,085,458 | 46,085,458 | 0.00% | -7.08% | 21.71 → 14.70 | -32% | 155 → 146 |
| Mixed files | 84 | 51.7 | 27,820,346 | 27,279,632 | -1.94% | -1.23% | 6.10 → 5.82 | -5% | 167 → 187 |
| PDFs | 26 | 7.7 | 5,210,834 | 5,209,658 | -0.02% | +0.36% | 1.15 → 1.08 | -6% | 63 → 64 |
| Source and markup | 75 | 15.5 | 2,299,566 | 2,187,233 | -4.88% | -9.42% | 2.15 → 1.17 | -46% | 94 → 72 |
| CSV tables | 69 | 15.9 | 4,770,934 | 4,770,911 | 0.00% | -4.24% | 2.84 → 1.63 | -43% | 61 → 87 |
| Photos | 31 | 8.7 | 8,915,921 | 8,846,462 | -0.78% | +1.14% | 0.57 → 0.73 | +28% | 31 → 47 |
| Executables and libraries | 33 | 5.6 | 1,885,853 | 1,813,331 | -3.85% | +1.07% | 0.80 → 0.62 | -22% | 46 → 43 |
| Canterbury | 11 | 2.7 | 416,848 | 397,836 | -4.56% | -17.79% | 0.48 → 0.47 | -1% | 27 → 27 |
| Calgary subset | 17 | 2.6 | 716,760 | 714,399 | -0.33% | -11.95% | 0.47 → 0.41 | -12% | 25 → 27 |
| Large tables and media | 11 | 266.7 | 154,351,538 | 154,121,399 | -0.15% | +2.60% | 34.22 → 32.28 | -6% | 199 → 205 |
| Python installation | 6,502 | 160.0 | 37,552,789 | 35,255,145 | -6.12% | +1.59% | 24.69 → 16.50 | -33% | 161 → 154 |
| Git for Windows | 4,051 | 160.0 | 38,718,365 | 35,073,438 | -9.41% | +4.32% | 29.40 → 16.24 | -45% | 128 → 149 |
| Microsoft C++ tools | 232 | 160.0 | 26,653,233 | 25,916,869 | -2.76% | +26.26% | 21.57 → 13.37 | -38% | 139 → 148 |
| Fonts | 229 | 96.0 | 46,710,125 | 45,624,579 | -2.32% | +3.10% | 10.69 → 8.78 | -18% | 161 → 141 |
| **All** | 11,690 | 1,369.8 | 515,657,429 | 506,245,011 | **-1.83%** | +2.31% | 188.7 → 130.7 | **-31%** | |

These are medians of three runs per build with eight threads. The 7-Zip archives use level 5, in name order or sorted by type, whichever is smaller. The first eleven sets are the files of an [earlier study](https://github.com/La2o/QuarkFold/tree/perf/balanced-015/benchmarks/balanced-19) that are still on this PC. The others come from installed programs and fonts. Private files are only reported in aggregate. Several rules were tuned on these sets.

The CPU work fell by 16%. The rest of the gain comes from workers that no longer wait for a slow block. Photos take longer, because they are searched again. Two of the three old backup runs took half as long again, probably because of other programs. Comparing the fastest run of each build and set instead gives 28% less time in all, and 23% less for the backup.

## What changed

- **Similar files can share a block.** Below 256 MiB of input, every file of at least 64 KiB used to start a block of its own, so it could not use what it had in common with its neighbors. Now it stays in the current block if a quick Zstandard pass needs at least 1% less for it there. The same goes for each run of shorter files. If its numbers have another layout, the limit is 5%, because a block can group its bytes in only one way.
- **Similar files move next to each other.** That covers files from 64 KiB to 4 MiB that have at least a tenth of their content samples in common with an earlier one. Finding them takes one more read of these files. All others keep their order.
- **Shared blocks stay small in small archives.** With files from 64 KiB on they hold at most an eighth of the input, between 1 and 4 MiB, so several cores can still open them.
- **This works for up to 1 GiB of input.** Larger jobs keep their order and pack all files without a break. Jobs with links keep their order as well, and smaller jobs that are mostly large ZIP files are packed without a break.
- **A search stops when it can no longer win.** In blocks of at least 1 MiB, a quick Zstandard pass first measures every 64 KiB. Once LZMA or PPMd has packed 512 KiB, it gives up if it would lose even with a rest that packs 20% better than similar parts did.
- **The likely winner goes first.** Program code starts with LZMA on normalized addresses, so the other searches have a smaller size to beat.
- **Balanced's deeper searches only run when they are close.** Small skips them if Balanced's first result is more than 12.5% larger than its own, unless its own is plain Zstandard too.
- **LZMA gets more byte groupings.** Short samples show whether bytes grouped by their position in a number or a record pack better.
- **Photos are searched again.** A quick check took some of them for random bytes, and 0.15.1 stored those as they were.
- **Finished blocks wait without their buffers.** Workers used to hold a full input and output buffer until every earlier block was written. Now only the compressed bytes wait, so a slow block rarely stops the other workers. Balanced uses this queue as well.

## Balanced creation

| Files | Seconds | Change | Peak MiB |
|---|---:|---:|---:|
| Backup | 1.41 → 1.34 | -5% | 122 → 121 |
| Silesia | 1.68 → 1.70 | +1% | 116 → 116 |
| Mixed files | 0.37 → 0.37 | 0% | 92 → 103 |
| PDFs | 0.04 → 0.04 | -1% | 57 → 57 |
| Source and markup | 0.21 → 0.22 | +1% | 94 → 94 |
| CSV tables | 0.24 → 0.24 | +3% | 96 → 96 |
| Photos | 0.02 → 0.02 | +4% | 30 → 30 |
| Executables and libraries | 0.07 → 0.07 | +2% | 76 → 76 |
| Canterbury | 0.04 → 0.04 | 0% | 74 → 74 |
| Calgary subset | 0.04 → 0.04 | -7% | 74 → 74 |
| Large tables and media | 0.74 → 0.70 | -5% | 108 → 120 |
| Python installation | 1.59 → 1.56 | -2% | 128 → 128 |
| Git for Windows | 1.00 → 0.87 | -13% | 117 → 122 |
| Microsoft C++ tools | 1.14 → 1.15 | +1% | 118 → 118 |
| Fonts | 0.39 → 0.38 | -2% | 84 → 73 |
| **All** | 8.98 → 8.74 | **-3%** | |

These are medians of seven runs per build with eight threads. Both builds wrote identical archives. Only Git for Windows gained clearly. The CPU work rose by 1.6%, and the peak memory by up to 12 MiB.

## Opening

The reader changed in two ways. Both help old archives as well.

- **A selection opens in the order of its data.** The old reader followed the file list and went back to an earlier block for every copy of a file. Now only copies that span several blocks are decoded again.
- **Up to four Small blocks of a selection are decoded together.** That used to work only inside a single long file. Balanced blocks are still decoded one by one.

| Folder | MiB | 0.15.1 archive and reader | New archive, 0.15.1 reader | 0.15.1 archive, new reader | New archive and reader | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| Git for Windows, `usr` | 92.4 | 2,500 ms | 4,904 ms (+96%) | 1,490 ms (-40%) | 1,361 ms (-46%) | 25 → 66 |
| Git for Windows, `ucrt64` | 66.1 | 1,124 ms | 892 ms (-21%) | 823 ms (-27%) | 707 ms (-37%) | 20 → 23 |
| Python installation | 160.0 | 6,856 ms | 6,653 ms (-3%) | 4,593 ms (-33%) | 3,761 ms (-45%) | 32 → 65 |
| Microsoft C++ tools | 160.0 | 667 ms | 802 ms (+20%) | 483 ms (-28%) | 436 ms (-35%) | 31 → 37 |
| Source files | 11.9 | 208 ms | 271 ms (+30%) | 230 ms (+10%) | 229 ms (+10%) | 48 → 48 |

Four of the five folders open 35 to 46% faster. The source files take 10% longer. **With 0.15.1 as the reader, the `usr` folder of Git takes almost twice as long**, because its equal files lie far apart.

Opening one file means decoding its whole block, and those are larger now. In a rough test with 0.15.1 and 40 random files each of five sets, a typical file of the backup took 113 instead of 14 milliseconds, and a typical source file 69 instead of 13. For Git, Python and the mixed files it was at most 4 milliseconds more. Depending on the set, 95% of the files opened within 86 to 193 milliseconds, up from 20 to 81.

A full extraction with 0.15.1 and eight threads:

| Files | Milliseconds | Change | Peak MiB |
|---|---:|---:|---:|
| Backup | 955 → 860 | -10% | 96 → 112 |
| Silesia | 1,003 → 1,010 | +1% | 109 → 109 |
| Mixed files | 272 → 307 | +13% | 72 → 75 |
| PDFs | 42 → 43 | +1% | 19 → 18 |
| Source and markup | 214 → 198 | -8% | 52 → 56 |
| CSV tables | 230 → 227 | -1% | 51 → 54 |
| Photos | 51 → 161 | +216% | 20 → 35 |
| Executables and libraries | 52 → 49 | -6% | 18 → 15 |
| Canterbury | 44 → 47 | +6% | 20 → 22 |
| Calgary subset | 72 → 72 | 0% | 26 → 32 |
| Large tables and media | 2,292 → 2,370 | +3% | 129 → 129 |
| Python installation | 3,183 → 2,764 | -13% | 46 → 87 |
| Git for Windows | 2,109 → 1,753 | -17% | 38 → 78 |
| Microsoft C++ tools | 230 → 228 | -1% | 60 → 65 |
| Fonts | 1,257 → 1,191 | -5% | 121 → 117 |
| **All** | 12,006 → 11,277 | **-6%** | |

Photos take three times as long to open, because 0.15.1 had stored some of them as they were. Memory can rise, because the blocks are larger.

The times in this section are medians of seven runs. They were measured with archives of the [study branch](https://github.com/La2o/QuarkFold/blob/perf/balanced-020/benchmarks/balanced-20/README.md). The reader is the same here, ten of the 15 archives are identical, and the other five differ in size by at most 0.02%.

## Folders that were not used for tuning

None of the rules were chosen with these five folders. The first four hold up to 128 MiB of files, picked by a hash of their names. The package sources are whole packages in alphabetical order, up to 340 MiB.

| Folder | Files | MiB | 0.15.1 bytes | New bytes | Change | 0.15.1 vs 7-Zip Normal | New vs 7-Zip Normal |
|---|---:|---:|---:|---:|---:|---:|---:|
| Media player | 2,203 | 128.0 | 35,944,481 | 34,189,819 | -4.88% | +10.39% | +5.00% |
| Web browser | 236 | 127.9 | 46,182,429 | 45,791,182 | -0.85% | +13.37% | +12.41% |
| Text editor | 123 | 19.9 | 5,844,161 | 5,483,579 | -6.17% | +8.17% | +1.50% |
| Reference libraries for .NET | 133 | 45.3 | 10,466,735 | 10,134,064 | -3.18% | +5.34% | +1.99% |
| Rust package sources | 31,047 | 338.4 | 37,133,083 | 36,359,587 | -2.08% | +12.28% | +9.94% |
| **All** | 33,742 | 659.5 | 135,570,889 | 131,958,231 | **-2.66%** | +11.39% | +8.42% |

QuarkFold 0.15.1 and 0.5.0 restored all of them byte for byte. The Balanced archives of these folders are identical to those of 0.15.1. From 256 MiB of input on, 0.15.1 already packed files without a break, so the package sources had less to gain. Their first 128 MiB alone shrank by 12.70%.

## Tried and left out

- **Sorting files by type.** It would save another 0.3 to 0.5% on program folders. But it separates small files that belong together. Generated folders with pairs of module files or with help pages in many languages grew by 82% and 27%.
- **Comparing files below 64 KiB.** It would save up to another 1.3% on some program folders. Generated folders of 20 to 50 KB files with the same boilerplate grew by 1.8%.
- **Stricter limits for shared blocks.** Asking for 2, 3 or 5% instead of 1% made 19 real folders 0.06, 0.11 and 0.37% larger.

A [second search for Balanced blocks](https://github.com/La2o/QuarkFold/blob/perf/balanced-020/benchmarks/balanced-20/README.md) stays on its own branch. It makes Balanced archives 2.25% smaller, but takes 24% longer to create them.

## Correctness checks

- All 501 tests that run on this PC passed, and ten were ignored. They cover the workspace and both research examples. Formatting and Clippy with warnings denied passed too.
- [GitHub's runners](https://github.com/La2o/QuarkFold/actions/runs/52220522807) passed the same 501 tests on Windows and 491 each on Ubuntu and macOS, with Rust 1.101.0.
- Balanced archives of all 15 sets are identical to those of 0.15.1 with eight threads. Ten sets were repeated with Balanced and Fast at 1, 4 and 16 threads, and the five largest at 1 and 16. All 80 archives were identical too.
- QuarkFold 0.15.1 and 0.5.0 restored all 15 new Small archives byte for byte. The new build restored them with one thread, and the 15 old ones as well. 0.15.1 also restored five made with one thread. Creating six sets again gave the same bytes.
- The [compatibility script](../../scripts/qfold_compat.py) passed with QuarkFold 0.4.0 and 0.5.0.
- 138 selections of single files, folders and mixes were restored with 0.15.1 and with the new reader. All contents, names and dates were equal.
- 900 copies of six archives were damaged at random. The old and the new reader agreed every time: they restored the same files or refused and left nothing behind. The mutation tests passed too.
- Sixteen kinds of generated data were archived with one and eight threads. 0.15.1 restored every byte. Only near copies of random data grew, by 1.72% with eight threads and 0.55% with one, because Small now only looks for long repeats in random-looking data. That takes about a third of the work. Counters and 13-byte records shrank by 39 to 99%.
- 400 blocks of 4 MiB that each join two random pieces of real files are 0.13% smaller, and none grew. All 15 sets as plain TAR files are 0.15% smaller, and no block grew.
- 19 generated folders were made to mislead the shared blocks, such as fixed-width records, near copies, icons, translations and programs next to their manuals. Together they shrank by 1.33%. Four grew, by 0.09% at most.
- With `--restore-overhead` at 5 and at 25, none of 13 sets grew. Together they are 3.43% and 3.54% smaller.
- The tests caught all 25 deliberately broken versions of the new rules.

## Reproduce

- The baseline is `c372651`, the 0.15.1 release. The new build is `5eac08a`. Both used Rust 1.100.1 and Microsoft C++ 14.52.
- The PC has a Ryzen 7 9800X3D and Windows 11. Files were read from the SSD's cache. Archives and restored files were written to the same drive.
- Create an archive with `quarkfold create OUTPUT.qfold FOLDER --preset small --threads 8` and open it with `quarkfold extract OUTPUT.qfold NEW_FOLDER --threads 8`.
- 7-Zip 26.06 used `7z a -t7z -mx=5 -mmt=8 -mqs=off OUTPUT.7z FOLDER`, and again with `-mqs=on`.
- The builds took turns. A run only counted while other programs used at most 1.5 of the 16 logical CPUs, or 3 for runs below half a second. Differences of a few percent mean nothing.
