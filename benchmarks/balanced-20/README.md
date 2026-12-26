# A second look at Balanced blocks

**Balanced archives shrank on all 15 test sets, by 0.02% to 6.33%.** Fonts, program files and the Canterbury files gained the most. Text and tables hardly changed. Creating them took 24% longer in all, for 41% more CPU work. Fonts took 2.2 times as long. With one thread, two of three sets took almost twice as long. Opening them takes about as long as before. The archives are still stable v6, and QuarkFold 0.15.1 opens them. 7-Zip Normal still made the smaller archive on every set.

**Small shrank as well, by 1.83% together,** because similar files now share a block. Creating them took 25% less time in all, and extracting them 6% less. With the new reader four of five folders opened 35 to 46% faster. But a single small file takes longer, and with 0.15.1 some folders do too.

These results cover development builds on Windows. Nothing here is part of a release. The times in the tables come from a quiet PC, unless the text says otherwise. The builds took turns, and runs that other programs disturbed were repeated.

## Archive sizes

Both builds used Balanced with eight threads.

| Files | Count | MiB | 0.15.1 bytes | New bytes | Saved | Change |
|---|---:|---:|---:|---:|---:|---:|
| Backup | 307 | 214.5 | 121,081,432 | 119,890,201 | 1,191,231 | -0.98% |
| Silesia | 12 | 202.1 | 55,848,513 | 55,083,660 | 764,853 | -1.37% |
| Mixed files | 84 | 51.7 | 28,764,051 | 28,082,239 | 681,812 | -2.37% |
| PDFs | 26 | 7.7 | 5,390,808 | 5,332,569 | 58,239 | -1.08% |
| Source and markup | 75 | 15.5 | 2,662,741 | 2,658,076 | 4,665 | -0.18% |
| CSV tables | 69 | 15.9 | 5,095,301 | 5,094,487 | 814 | -0.02% |
| Photos | 31 | 8.7 | 9,073,440 | 8,930,911 | 142,529 | -1.57% |
| Executables and libraries | 33 | 5.6 | 2,273,615 | 2,166,850 | 106,765 | -4.70% |
| Canterbury | 11 | 2.7 | 581,145 | 547,379 | 33,766 | -5.81% |
| Calgary subset | 17 | 2.6 | 916,069 | 915,817 | 252 | -0.03% |
| Large tables and media | 11 | 266.7 | 161,826,201 | 159,538,380 | 2,287,821 | -1.41% |
| Python installation | 6,502 | 160.0 | 41,230,622 | 40,456,300 | 774,322 | -1.88% |
| Git for Windows | 4,051 | 160.0 | 44,402,094 | 42,283,332 | 2,118,762 | -4.77% |
| Microsoft C++ tools | 232 | 160.0 | 32,047,411 | 30,960,279 | 1,087,132 | -3.39% |
| Fonts | 229 | 96.0 | 55,662,458 | 52,141,380 | 3,521,078 | -6.33% |
| **All** | 11,690 | 1,369.8 | 566,855,901 | 554,081,860 | 12,774,041 | **-2.25%** |

- The first eleven sets come from the 782-file sample of an [earlier study](https://github.com/La2o/QuarkFold/tree/perf/balanced-015/benchmarks/balanced-19) that is not on the main branch. They hold the files that are still on this PC and match its SHA-256 list. For the backup that is 307 of 342 files. The last four sets come from installed programs and fonts. Private files are only reported in aggregate.
- That study kept large tables and media aside as unseen data. This one used them for tuning, so they are no longer a separate check.
- Several choices were tuned on these same sets. [Fourteen other folders](#other-program-folders) gained as much.
- With one thread the executables shrank by 0.81% instead of 4.70%, because more of their blocks are stored as copies of earlier ones. The new totals at 1, 4, 8 and 16 threads are within 0.01% of each other.
- A few single blocks grew, by 3,663 bytes at most. No archive did.

## Creation

| Files | Seconds | Change | CPU work, billion cycles | Change | Peak MiB |
|---|---:|---:|---:|---:|---:|
| Backup | 1.33 → 1.39 | +5% | 37.7 → 44.4 | +18% | 122 → 123 |
| Silesia | 1.64 → 1.94 | +19% | 57.6 → 69.1 | +20% | 116 → 118 |
| Mixed files | 0.37 → 0.39 | +7% | 9.2 → 11.0 | +19% | 92 → 113 |
| PDFs | 0.04 → 0.05 | +50% | 0.4 → 0.8 | +106% | 57 → 81 |
| Source and markup | 0.21 → 0.21 | -2% | 5.7 → 5.9 | +3% | 94 → 94 |
| CSV tables | 0.22 → 0.23 | +4% | 6.5 → 6.6 | +2% | 96 → 96 |
| Photos | 0.02 → 0.03 | +45% | 0.2 → 0.4 | +115% | 30 → 65 |
| Executables and libraries | 0.07 → 0.07 | +6% | 1.3 → 1.8 | +31% | 76 → 91 |
| Canterbury | 0.04 → 0.04 | +2% | 0.8 → 0.8 | +2% | 74 → 74 |
| Calgary subset | 0.04 → 0.04 | -1% | 0.9 → 0.9 | +3% | 74 → 74 |
| Large tables and media | 0.73 → 0.86 | +19% | 8.9 → 17.7 | +99% | 108 → 115 |
| Python installation | 1.48 → 1.76 | +20% | 44.2 → 55.9 | +26% | 128 → 129 |
| Git for Windows | 0.92 → 1.31 | +43% | 22.3 → 43.7 | +96% | 117 → 119 |
| Microsoft C++ tools | 1.10 → 1.44 | +31% | 37.0 → 49.2 | +33% | 118 → 119 |
| Fonts | 0.37 → 0.81 | +116% | 6.6 → 28.8 | +337% | 84 → 101 |
| **All** | 8.56 → 10.58 | **+24%** | 239 → 337 | **+41%** | |

These are medians of seven runs per build with eight threads.

- **With one thread the extra time is larger.** The backup took 15% longer (7.5 to 8.7 seconds), Git for Windows 88% (4.4 to 8.3 seconds) and large tables and media 98% (1.8 to 3.6 seconds). The other sets were not timed that way.
- Fonts take the most extra work. 0.15.1 stored their first quick result, and now most of their blocks get an optimal parse.
- The optimal parse takes 91% of the added search time over all sets. Only 4% of that time goes to blocks that save less than 0.25%.
- Some data costs more and gains nothing. A generated file that alternates zeros and random bytes took 7.5 to 16 times the work for the same archive.
- Creation needs more memory with eight threads. Sets that needed little before now need up to 35 MiB more. The highest peak of any set hardly moved, from 128 to 129 MiB. With one thread it rose by at most 3.2 MiB on the nine sets measured.
- The generated files behind the correctness checks reached 147 MiB, up from 115 MiB. Sixteen-bit audio took the most extra, from 74 to 147 MiB, and shrank by 34%.

## Opening

0.15.1 extracted both archives, so only their contents differ.

| Files | Milliseconds | Change | CPU work with one thread, billion cycles | Change | Peak MiB |
|---|---:|---:|---:|---:|---:|
| Backup | 269 → 219 | -19% | 1.22 → 1.23 | +1% | 60 → 60 |
| Silesia | 69 → 70 | +2% | 0.75 → 0.75 | 0% | 45 → 45 |
| Mixed files | 65 → 72 | +10% | 0.32 → 0.34 | +5% | 37 → 37 |
| PDFs | 20 → 20 | 0% | 0.08 → 0.08 | +3% | 19 → 19 |
| Source and markup | 38 → 39 | +2% | 0.19 → 0.19 | +1% | 24 → 24 |
| CSV tables | 36 → 35 | -1% | 0.18 → 0.18 | 0% | 27 → 27 |
| Photos | 23 → 23 | 0% | 0.09 → 0.09 | +3% | 21 → 21 |
| Executables and libraries | 42 → 42 | 0% | 0.13 → 0.14 | +1% | 14 → 15 |
| Canterbury | 10 → 11 | +3% | 0.04 → 0.04 | 0% | 9 → 9 |
| Calgary subset | 13 → 13 | -2% | 0.05 → 0.05 | -1% | 10 → 10 |
| Large tables and media | 123 → 108 | -12% | 1.05 → 0.77 | -26% | 42 → 40 |
| Python installation | 2,197 → 2,172 | -1% | 6.63 → 6.63 | 0% | 43 → 43 |
| Git for Windows | 1,476 → 1,670 | +13% | 3.79 → 3.80 | 0% | 42 → 43 |
| Microsoft C++ tools | 159 → 158 | -1% | 0.80 → 0.81 | +1% | 41 → 40 |
| Fonts | 90 → 88 | -1% | 0.65 → 0.65 | 0% | 37 → 36 |
| **All** | 4,631 → 4,740 | **+2%** | 16.0 → 15.8 | **-1%** | |

These are medians of nine runs.

- **Large tables and media open 12% faster with eight threads and 25% faster with one.** Most of their number columns are plain Zstandard now.
- All other sets stay within 5% of the old work. The times of the backup and of Git moved more, but in both cases the new archive won only five of nine rounds, so that means nothing.

## What changed

- **More kinds of blocks get a second search.** 0.15.1 searched text, program code and some binary blocks again. Grouped records, number columns and medium-density binary data kept their first result. Now these get a search that suits that result, and the smaller one stays. Short blocks, patches, raw number rows and four-symbol runs are left as they are.
- **Other byte groupings are tried.** Short samples from all over a block show whether it packs better with bytes grouped by their position in a 2, 4, 8 or 16-byte number, or in a longer record. A full pass has to confirm at least 2%. This found groupings in audio, font outlines, databases and arrays, where no byte repeats at a fixed distance.
- **Tables can move back to plain bytes.** Number columns take about three times as long to restore as plain Zstandard. If a cheap search on the plain table needs no more space, the block is stored that way. This is why large tables open faster.
- **Most program code is searched once.** It used to be compressed up to three times. That still happens if short samples of a block pack badly.
- **Finished blocks wait without their buffers.** Workers used to hold a full input and output buffer until every earlier block was written. Now only the compressed bytes wait, so a slow block stops the other workers much later, if at all. [Small](#the-small-preset) gains the most from this.

## The Small preset

Small tries LZMA, PPMd and the Balanced search on a block and keeps the smallest result. Running all the new Balanced searches as well would have made it slower for almost no gain. So Small changed too. **All 15 archives are equal or smaller, by 1.83% together. Creating them took 25% less time.**

| Files | 0.15.1 bytes | New bytes | Change | Creation, seconds | Change | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| Backup | 113,548,859 | 112,942,864 | -0.53% | 21.76 → 16.82 | -23% | 195 → 195 |
| Silesia | 46,085,458 | 46,085,458 | 0.00% | 21.33 → 14.90 | -30% | 157 → 146 |
| Mixed files | 27,820,346 | 27,279,484 | -1.94% | 5.18 → 4.86 | -6% | 165 → 178 |
| PDFs | 5,210,834 | 5,209,658 | -0.02% | 1.09 → 1.06 | -3% | 63 → 63 |
| Source and markup | 2,299,566 | 2,187,233 | -4.88% | 2.24 → 1.21 | -46% | 95 → 73 |
| CSV tables | 4,770,934 | 4,770,911 | 0.00% | 2.94 → 1.74 | -41% | 61 → 85 |
| Photos | 8,915,921 | 8,846,462 | -0.78% | 0.58 → 0.72 | +24% | 31 → 46 |
| Executables and libraries | 1,885,853 | 1,813,331 | -3.85% | 0.81 → 0.63 | -22% | 46 → 42 |
| Canterbury | 416,848 | 397,836 | -4.56% | 0.43 → 0.41 | -5% | 25 → 28 |
| Calgary subset | 716,760 | 714,399 | -0.33% | 0.48 → 0.43 | -12% | 25 → 27 |
| Large tables and media | 154,351,538 | 154,121,399 | -0.15% | 23.89 → 24.14 | +1% | 202 → 193 |
| Python installation | 37,552,789 | 35,253,169 | -6.12% | 22.67 → 14.19 | -37% | 159 → 156 |
| Git for Windows | 38,718,365 | 35,073,329 | -9.41% | 25.43 → 15.55 | -39% | 127 → 140 |
| Microsoft C++ tools | 26,653,233 | 25,912,789 | -2.78% | 18.36 → 11.88 | -35% | 129 → 143 |
| Fonts | 46,710,125 | 45,624,579 | -2.32% | 10.01 → 8.68 | -13% | 162 → 142 |
| **All** | 515,657,429 | 506,232,901 | **-1.83%** | 157.2 → 117.2 | **-25%** | |

These are medians of three runs per build with eight threads, and of five for large tables and media. Photos take longer, because they are searched again.

The CPU work fell by only 9%. Most of the time is saved by the new queue, which keeps the workers busy behind a slow block. The Python installation, Git for Windows and the source files show it step by step. Together they took:

| Version | Seconds | Compared with 0.15.1 |
|---|---:|---:|
| 0.15.1 | 49.3 | |
| Plus the new Balanced searches | 56.3 | +14% |
| Plus the new queue | 34.0 | -31% |
| Plus an early stop for losing searches | 27.4 | -44% |
| Plus shared blocks | 29.7 | -40% |

These are medians of two runs next to other programs. Shared blocks cost some time, but save most of the space.

### Losing searches stop early

- **A model stops when it can no longer win.** In blocks of at least 1 MiB, a quick Zstandard pass first measures every 64 KiB. Once LZMA or PPMd has packed 512 KiB, it gives up if it would lose even with a rest that packs 20% better than similar parts did. This saves most of the work.
- **The likely winner goes first.** Program code starts with LZMA on normalized addresses, so the other models have a smaller size to beat.
- **Balanced's extra searches only run when they are close.** They hardly ever caught up from more than 12.5% behind. Grouping bytes is still tried every time.
- **LZMA gets the sampled byte groupings.** It has to do better with them on the same samples first.
- **Photos are searched again.** A quick check took some of them for random bytes, and 0.15.1 stored those as they were.

Stopping early can go wrong on a block that changes halfway. An early version lost up to 42% on such data, which the 15 sets did not show. The final rule was tested on more inputs:

- 158 generated files that were made to mislead it: 0.08% smaller in all. Three grew, by 1.35% at most.
- All 15 sets as plain TAR files, which mix file types within a block: 0.16% smaller, and no block grew.
- 400 blocks of 4 MiB that each join two random pieces of real files: 0.14% smaller, and no block grew.

### Similar files share a block

- **A file can join the current block.** Every file of at least 64 KiB used to start a block of its own, so it could not use what it had in common with its neighbors. Now it stays in the block if a quick Zstandard pass needs at least 1% less for it there. The same goes for each run of shorter files. If the numbers in it have another layout, the limit is 5%, because a block can group its bytes in only one way.
- **Similar files move next to each other.** That covers files from 64 KiB to 4 MiB that have at least a tenth of their content samples in common with an earlier one. Finding them takes one more read of these files. All others keep their order.
- **Shared blocks stay small in small archives.** With files from 64 KiB on they hold at most an eighth of the input, between 1 and 4 MiB, so several cores can still open them. A run of shorter files can still fill a whole block, as before.
- **This works for up to 1 GiB of input.** Larger jobs keep their order and pack all files without a break, as inputs of 256 MiB and more did before. With a memory budget below 96 MiB they still test whether a shared block helps, but in the given order. Smaller inputs that are mostly large ZIP files are packed without a break as well, and inputs with links keep their order. Just below the limit, shared blocks still saved 0.75% on 978 MiB of program files, for 5% more work and no more memory.
- **Packed files only look for long repeats.** Photos or ZIPs in one block can still have a header or an edited copy in common. A fast Zstandard pass finds those without the slower searches. That can miss a little: near copies of random data grew by 0.18%, for a quarter of the work.

### What it costs

Opening one file means decoding its whole block, and those are larger now:

| Files | One file, median MiB | One folder, median MiB | Largest folder, MiB | Largest folder with the new reader |
|---|---:|---:|---:|---:|
| Python installation | 0.5 → 2.7 | 0.7 → 2.7 | 196 → 286 | 160 → 159 |
| Git for Windows | 0.8 → 2.5 | 0.5 → 1.8 | 170 → 288 | 144 → 144 |
| Microsoft C++ tools | 0.1 → 1.7 | 0.8 → 3.0 | 156 → 174 | 153 → 157 |
| .NET | 0.2 → 3.5 | 0.3 → 3.9 | 137 → 244 | 128 → 126 |
| CMake | 1.7 → 4.0 | 1.6 → 4.0 | 104 → 104 | 104 → 104 |

The table counts the data that a reader has to decode for each file and each folder of an archive, with 0.15.1 unless it says otherwise. Times come from 0.15.1 and 40 random files each of five sets, next to other programs. For Git, Python and the mixed files, a typical one took at most 4 milliseconds longer. A typical file of the backup took 113 instead of 14 milliseconds, and a typical source file 69 instead of 13. Depending on the set, 95% of the files opened within 86 to 193 milliseconds, up from 20 to 81.

The reader changed in two ways to make up for that. Both help old archives as well.

- **A selection opens in the order of its data.** The old reader followed the file list and went back to an earlier block for every copy of a file. Now only copies that span several blocks are decoded again.
- **Up to four Small blocks of a selection are decoded together.** That used to work only inside a single long file. Balanced blocks are still decoded one by one.

| Folder | MiB | 0.15.1 archive and reader | New archive, 0.15.1 reader | 0.15.1 archive, new reader | New archive and reader | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| Git for Windows, `usr` | 92.4 | 2,500 ms | 4,904 ms (+96%) | 1,490 ms (-40%) | 1,361 ms (-46%) | 25 → 66 |
| Git for Windows, `ucrt64` | 66.1 | 1,124 ms | 892 ms (-21%) | 823 ms (-27%) | 707 ms (-37%) | 20 → 23 |
| Python installation | 160.0 | 6,856 ms | 6,653 ms (-3%) | 4,593 ms (-33%) | 3,761 ms (-45%) | 32 → 65 |
| Microsoft C++ tools | 160.0 | 667 ms | 802 ms (+20%) | 483 ms (-28%) | 436 ms (-35%) | 31 → 37 |
| Source files | 11.9 | 208 ms | 271 ms (+30%) | 230 ms (+10%) | 229 ms (+10%) | 48 → 48 |

Four of the five folders open 35 to 46% faster. The source files take 10% longer. Without the new reader, equal files that lie far apart cost the most: the `usr` folder of Git takes almost twice as long with 0.15.1.

These are medians of seven runs with eight threads and rotating order. Decoding four blocks together needs more memory for some folders, but less than a full extraction.

A full extraction with 0.15.1 and eight threads took 6% less time in all, in medians of seven runs:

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

## Other program folders

Program folders were sampled by a hash of the file names, up to 128 MiB each. The package sources are whole packages in alphabetical order. No Balanced rule was chosen with any of them. Small's rules for shared blocks were tuned on nine of these folders. The last five were only packed after the code was finished.

| Folder | Files | MiB | Balanced bytes, 0.15.1 → new | Change | Small bytes, 0.15.1 → new | Change | Balanced vs 7-Zip Normal | Small vs 7-Zip Normal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Blender | 1,879 | 128.0 | 56,928,309 → 56,029,257 | -1.58% | 52,563,834 → 51,975,258 | -1.12% | +13.7% → +11.9% | +5.0% → +3.8% |
| CMake | 8,816 | 104.4 | 26,276,456 → 25,142,126 | -4.32% | 22,454,062 → 22,031,410 | -1.88% | +66.2% → +59.0% | +42.0% → +39.4% |
| .NET | 1,208 | 128.0 | 37,108,393 → 36,734,346 | -1.01% | 35,606,257 → 30,739,130 | -13.67% | +30.7% → +29.4% | +25.5% → +8.3% |
| Rust toolchain | 128 | 128.0 | 31,641,371 → 29,904,954 | -5.49% | 25,373,631 → 25,075,431 | -1.18% | +48.3% → +40.1% | +18.9% → +17.5% |
| Windows SDK | 646 | 128.0 | 30,685,083 → 29,616,011 | -3.48% | 25,990,521 → 24,599,110 | -5.35% | +36.4% → +31.6% | +15.5% → +9.3% |
| Office suite | 451 | 128.0 | 46,520,485 → 43,726,851 | -6.01% | 39,502,010 → 38,941,805 | -1.42% | +22.2% → +14.9% | +3.8% → +2.3% |
| Electron app | 425 | 128.0 | 66,236,433 → 65,226,155 | -1.53% | 61,024,575 → 60,479,642 | -0.89% | +10.0% → +8.3% | +1.3% → +0.4% |
| Text recognition | 114 | 128.0 | 42,557,430 → 40,210,828 | -5.51% | 34,909,348 → 34,059,182 | -2.44% | +55.8% → +47.2% | +27.8% → +24.7% |
| Math software | 5,643 | 128.0 | 50,564,096 → 49,052,440 | -2.99% | 45,719,714 → 44,435,428 | -2.81% | +17.3% → +13.8% | +6.1% → +3.1% |
| **These nine** | 19,310 | 1,128.4 | 388,518,056 → 375,642,968 | -3.31% | 343,143,952 → 332,336,396 | -3.15% | +26.6% → +22.4% | +11.8% → +8.3% |
| Media player | 2,203 | 128.0 | 41,829,369 → 40,088,330 | -4.16% | 35,944,361 → 34,189,704 | -4.88% | +28.5% → +23.1% | +10.4% → +5.0% |
| Web browser | 236 | 127.9 | 53,208,762 → 51,400,508 | -3.40% | 46,182,432 → 45,791,185 | -0.85% | +30.6% → +26.2% | +13.4% → +12.4% |
| Text editor | 123 | 19.9 | 6,524,069 → 6,203,172 | -4.92% | 5,844,154 → 5,483,575 | -6.17% | +20.8% → +14.8% | +8.2% → +1.5% |
| Reference assemblies | 133 | 45.3 | 12,344,971 → 12,329,675 | -0.12% | 10,466,731 → 10,134,059 | -3.18% | +24.2% → +24.1% | +5.3% → +2.0% |
| Rust package sources | 31,047 | 338.4 | 40,698,664 → 40,538,287 | -0.39% | 37,133,084 → 36,359,579 | -2.08% | +23.1% → +22.6% | +12.3% → +9.9% |
| **The last five** | 33,742 | 659.5 | 154,605,835 → 150,559,972 | -2.62% | 135,570,762 → 131,958,102 | -2.66% | +27.0% → +23.7% | +11.4% → +8.4% |

All gained about as much as the folders that helped with tuning. QuarkFold 0.15.1 and 0.5.0 restored all 28 new archives byte for byte.

## Against 7-Zip Normal

7-Zip 26.06 ran at level 5 with files in name order and sorted by type. Each row uses the smaller of its two archives.

| Files | 7-Zip bytes | 0.15.1 vs 7-Zip | New vs 7-Zip |
|---|---:|---:|---:|
| Backup | 109,851,850 | +10.22% | +9.14% |
| Silesia | 49,597,377 | +12.60% | +11.06% |
| Mixed files | 27,620,562 | +4.14% | +1.67% |
| PDFs | 5,190,892 | +3.85% | +2.73% |
| Source and markup | 2,414,585 | +10.28% | +10.08% |
| CSV tables | 4,982,351 | +2.27% | +2.25% |
| Photos | 8,746,707 | +3.74% | +2.11% |
| Executables and libraries | 1,794,146 | +26.72% | +20.77% |
| Canterbury | 483,903 | +20.10% | +13.12% |
| Calgary subset | 811,392 | +12.90% | +12.87% |
| Large tables and media | 150,213,581 | +7.73% | +6.21% |
| Python installation | 34,703,950 | +18.81% | +16.58% |
| Git for Windows | 33,619,560 | +32.07% | +25.77% |
| Microsoft C++ tools | 20,527,400 | +56.12% | +50.82% |
| Fonts | 44,251,113 | +25.79% | +17.83% |
| **All** | 494,809,369 | +14.56% | +11.98% |

Program files have the largest gap. An [earlier study](../why-7zip/README.md) looks at the reasons.

Each file of the public Silesia corpus as an archive of its own:

| File | 0.15.1 bytes | New bytes | Change | 7-Zip bytes | 0.15.1 vs 7-Zip | New vs 7-Zip |
|---|---:|---:|---:|---:|---:|---:|
| dickens | 3,172,942 | 3,172,920 | 0.00% | 2,831,369 | +12.06% | +12.06% |
| mozilla | 16,701,396 | 16,656,150 | -0.27% | 13,457,476 | +24.10% | +23.77% |
| mr | 2,580,842 | 2,574,072 | -0.26% | 2,749,857 | -6.15% | -6.39% |
| nci | 2,230,990 | 2,006,112 | -10.08% | 1,965,666 | +13.50% | +2.06% |
| ooffice | 2,687,480 | 2,533,527 | -5.73% | 2,428,026 | +10.69% | +4.35% |
| osdb | 3,238,557 | 3,231,944 | -0.20% | 2,871,828 | +12.77% | +12.54% |
| reymont | 1,534,678 | 1,533,442 | -0.08% | 1,340,967 | +14.45% | +14.35% |
| samba | 4,393,517 | 4,347,983 | -1.04% | 3,856,879 | +13.91% | +12.73% |
| sao | 4,786,472 | 4,677,258 | -2.28% | 4,413,908 | +8.44% | +5.97% |
| webster | 9,906,894 | 9,906,801 | 0.00% | 8,728,881 | +13.50% | +13.49% |
| x-ray | 3,780,665 | 3,768,992 | -0.31% | 4,479,179 | -15.59% | -15.86% |
| xml | 512,190 | 499,642 | -2.45% | 484,913 | +5.63% | +3.04% |

None of the 12 files grew. MR and X-ray are still smaller than with 7-Zip.

## Tried and left out

- **Three-byte matches.** The optimal parse could also use matches of three bytes. That shrinks Git for Windows by 8.95% instead of 4.77%, the Microsoft tools by 7.31% instead of 3.39%, and all sets by 3.40% instead of 2.25%. The five sets that gain take 12% longer to create. Decoding their blocks takes 5 to 13% more CPU work, and a full extraction with one thread up to 6% more. The current goal is to keep the opening speed.
- **A larger match tree.** The optimal parse remembers the last 512 K positions of a block. Twice as many would shrink all sets by 2.46% instead of 2.25%. Silesia, source files and program folders gain most of that. But each worker needs 4 MiB more, so the peak with eight threads rises from 130 to 163 MiB, and creation takes 7% more CPU work. Opening did not change, and 0.15.1 restored all 15 archives. A tree four times as large would save about 40% more than that, but needs 12 MiB more per worker.
- **Larger blocks.** Blocks of about 4 MiB on inputs below 256 MiB changed sizes by between +0.01% and -1.94%. They added 18 to 26 MiB to peak creation memory and opened more slowly with eight threads. This test included three-byte matches.
- **Copies between program blocks.** Git for Windows would shrink by another 1.39%, but creation needs 33.8 MiB more memory. No other set gained more than 0.56%.
- **Other file orders for Balanced.** Sorting by extension, by name or by reversed name saved up to 7.9% on some sets and cost up to 5.7% on others, tested together with three-byte matches. No order won consistently. Moving similar files together, as Small does now, would save about 0.3% on the 15 sets and 1.7% on four program folders, but needs an extra read of the files.
- **Sorting files by type for Small.** It would save another 0.3 to 0.5% on program folders. But it separates small files that belong together. Generated folders with pairs of module files or with help pages in many languages grew by 82% and 27%.
- **Comparing files below 64 KiB for Small.** It would save up to another 1.3% on some program folders. Generated folders of 20 to 50 KB files with the same boilerplate grew by 1.8%.
- **Stricter limits for shared blocks.** Asking for 2, 3 or 5% instead of 1% made 19 real folders 0.06, 0.11 and 0.37% larger.
- **An optimal parse on number tables.** It would save about 790 KB over all sets, for about as much work as creating the archive of large tables and media.
- **Other compilers.** Clang 19 gave the same archives, but created them 2 to 16% more slowly. In separate Zstandard tests its decoder was 3 to 9% faster, so building only the decoder with Clang is worth a later try. AVX2 made no consistent difference.
- **Reader changes.** A new way to rebuild number tables was 7% faster overall and up to 16% slower on single blocks. It was left out.

## Correctness checks

- All 505 tests that run on this PC passed, and ten were ignored. They cover the workspace and both research examples. Formatting and Clippy with warnings denied passed too, also for the Android and Zarr parts. The Zarr and Java tests need tools that are not installed here.
- [GitHub's runners](https://github.com/La2o/QuarkFold/actions/runs/51850400644) passed them. They also passed 505 tests on Windows and 495 each on Ubuntu and macOS, and Clippy, the compatibility script and the Windows installer checks. They used Rust 1.101.0, whose Clippy first asked for one small change in older code (`45a1886`).
- QuarkFold 0.15.1 restored all 15 new archives byte for byte with eight threads, and the new build restored them with one. 0.15.1 also restored five archives made with one thread and six made with 16. For Small, 0.15.1 and 0.5.0 restored all 15 archives, and 0.5.0 restored eight more made with one thread.
- The [compatibility script](../../scripts/qfold_compat.py) passed with QuarkFold 0.4.0 and 0.5.0. Version 0.5.0 opened the new v6 archives, and the stored v2 to v5 samples still open. The script's sample needed one more file, because its old files now fit in a single block that is never saved for a restart.
- 468 selections of single files, folders and mixes were restored with 0.15.1 and with the new reader. All contents, names and dates were equal.
- 900 copies of six archives were damaged at random. The old and the new reader agreed every time: they restored the same files or refused and left nothing behind. The mutation tests passed with 100,000 cases for each parser and 128 for each reader.
- Sixteen kinds of generated data, such as audio, records, counters and random bytes, were archived with one and eight threads. 0.15.1 restored every byte. No Balanced archive grew. With Small, only near copies of random data did, by 0.18% at most.
- Another 34 generated folders were made to mislead the shared blocks of Small, such as fixed-width records, near copies, icons, translations and backups with small changes. Together they shrank by 2.98%. Five grew, by 0.09% at most. 0.15.1 and the new build restored all of them.
- The tests caught all 25 deliberately broken versions of the new rules.

## Reproduce

- The baseline is `c372651`, the 0.15.1 release. The new build is `9be17a9`. Both used Rust 1.100.1 and Microsoft C++ 14.52.
- The PC has a Ryzen 7 9800X3D and Windows 11. Files were read from the SSD's cache. Archives and restored files were written to the same drive.
- Create an archive with `quarkfold create OUTPUT.qfold FOLDER --preset balanced --threads 8` and open it with `quarkfold extract OUTPUT.qfold NEW_FOLDER --threads 8`.
- 7-Zip used `7z a -t7z -mx=5 -mmt=8 -mqs=off OUTPUT.7z FOLDER`, and again with `-mqs=on`.
- CPU work counts the processor cycles of all threads. A run only counted while other programs used at most 1.5 of the 16 logical CPUs, or 3 for runs below half a second. The first pass of Balanced creation was up to 26% slower than later runs of the same build, so the table shows a second, undisturbed pass. Both passes agree on the change (26% and 24%). The trials that were left out, except for three-byte matches, were timed next to other programs. Differences of a few percent mean nothing.
