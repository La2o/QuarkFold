# Faster symbol search in PPMd

**Decoding PPMd blocks takes 6.5% less time, and Small archives open about 4% faster at the same memory.** The gain depends on the content: 2 to 4% on text and source code, 10% on large tables and media. Archives stay byte for byte the same, in both directions.

These results cover a development build on one Windows PC with a Ryzen 7 9800X3D. Nothing here is part of a release.

## What changed

PPMd looks up the coded symbol in the parent context for most updates, and again when it creates new contexts. The library did this one entry at a time, and the processor often guessed the end of that loop wrong. It now compares eight entries at once. Two smaller changes store a moved entry once and request the parent context earlier. [The changed library and the list of changes](../../vendor/README.md).

## Decoding alone

Every PPMd block of twelve Small archives, one thread, in milliseconds. Old and new decoders ran in turn inside one process on the same block, with a new model each time. Each block counts with its better time of two. The new decoder is in the program twice, at different addresses, because the place of the code alone can move a result by a few percent.

| Files | Old | New | New, second copy | Change |
|---|---:|---:|---:|---:|
| Silesia | 3,429.1 | 3,339.0 | 3,308.2 | -2.6 to -3.5% |
| Backup | 1,803.0 | 1,714.2 | 1,697.1 | -4.9 to -5.9% |
| Source and markup | 459.6 | 451.7 | 448.6 | -1.7 to -2.4% |
| CSV tables | 642.1 | 606.4 | 600.2 | -5.6 to -6.5% |
| Mixed files | 794.8 | 744.3 | 742.4 | -6.4 to -6.6% |
| Canterbury | 75.2 | 73.3 | 72.8 | -2.5 to -3.2% |
| Calgary subset | 144.0 | 140.5 | 140.2 | -2.4 to -2.6% |
| Large tables and media | 8,734.7 | 7,784.9 | 7,894.2 | -9.6 to -10.9% |
| Python installation | 2,098.3 | 2,034.1 | 2,015.4 | -3.1 to -4.0% |
| Git for Windows | 905.2 | 878.6 | 875.0 | -2.9 to -3.3% |
| Microsoft C++ tools | 64.2 | 63.0 | 62.9 | -1.9 to -2.0% |
| Fonts | 3,328.0 | 3,169.8 | 3,153.7 | -4.8 to -5.2% |
| **All 216 blocks** | 22,478.3 | 20,999.8 | 21,010.5 | **-6.5%** |

The new decoder was faster on 216 and 215 of the 216 blocks. LZMA blocks use another library and did not change.

7-Zip wrote streams of exactly the same size from the same blocks. Its test command, with one thread, needed 3,531 ms of processor time on Silesia, 469 on source, 2,156 on Python and 125 on Calgary. These figures include its start and checksums and come in steps of about 16 ms. The new decoder is faster on the first three and slower on Calgary.

## Opening whole archives

`quarkfold test` on eight Small archives with automatic settings, best of three, process start included. The builds ran in turn.

| Build | Memory target | Total ms | Change | Highest peak, MiB |
|---|---|---:|---:|---:|
| Before | Automatic (128 MiB) | 4,931 | | 116 |
| New | Automatic (128 MiB) | 4,740 | -4% | 117 |
| Before | 256 MiB | 4,052 | -18% | 192 |
| New | 256 MiB | 3,924 | -20% | 190 |

A larger memory target helps more than the decoder does, because more blocks decode at once. The automatic target is unchanged.

## Checks

- All 15 test sets give the same Small archives as before, byte for byte. All 11,690 files restore identically with eight threads. Four sets also restore from 0.15.1 archives with one thread.
- 84,019 randomly damaged streams gave the same bytes and the same verdict in the old and new decoder, with the library's internal checks on. 240 damaged archives gave the same result as 0.15.1.
- Six deliberate mistakes in the new code were all caught on real blocks. The new test in the engine catches the two that the library's own tests miss.
- The library's own tests pass with the new search and with the original loop that other processors use.

## Tried and left out

- **ppmd-turbo 0.2.4** adds nothing for 64-bit x86. It measured 1.6 to 1.9% slower here.
- **A separate loop for AVX2 processors** with a vector escape step and earlier fetches. It took about 2% less time than the small change and needs several times as much unsafe code.
- **A vector search for the coded symbol itself** was 3 to 4% slower than the loop.
- **Fewer divisions per symbol** made no clear difference.

Creating archives uses the same search. Two of three copies took 5% less time and one took 1.5% more, so no gain is claimed.

## Limits

One PC, one processor type. The search was not measured on Intel or ARM. ARM keeps the original loop.
