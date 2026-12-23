# Why 7-Zip Normal beats Balanced on size

In the [previous paired run](../reuse/README.md) on a 934-file backup, Balanced used **15,989,901 extra bytes (2.70%)** and extracted **11.64× as fast** with one worker (649.25 vs 7,555.64 ms, median of three full restores to RAM after warmup). The last change saved 460,088 bytes, closing 2.80% of the previous size gap. Only three of 227 frames shrank.

## Where the bytes went

New, **standalone** folder tests. Positive differences favor 7-Zip. The folders cannot be added to reconstruct the backup. Compression boundaries, neighboring files, ordering and headers change. Silesia is a separate public control.

| Folder | Input bytes | Balanced | Normal | Balanced − Normal |
|---|---:|---:|---:|---:|
| Video | 117,440,029 | 114,726,199 | 101,065,412 | +13,660,787 |
| Binaries | 67,108,834 | 28,038,723 | 21,991,691 | +6,047,032 |
| Source | 67,108,864 | 7,903,078 | 4,055,025 | +3,848,053 |
| CSV | 134,217,712 | 53,032,893 | 49,728,951 | +3,303,942 |
| PDF | 100,661,836 | 81,594,428 | 78,801,595 | +2,792,833 |
| Office | 100,635,388 | 74,075,904 | 72,650,730 | +1,425,174 |
| Images | 40,522,455 | 20,302,968 | 19,585,431 | +717,537 |
| Notes | 50,331,647 | 8,111,172 | 7,437,823 | +673,349 |
| Python | 33,671,778 | 1,955,584 | 1,353,351 | +602,233 |
| Manuals | 10,351,581 | 1,647,271 | 1,188,354 | +458,917 |
| Packages | 66,707,786 | 47,226,577 | 46,899,472 | +327,105 |
| NumPy | 67,108,860 | 28,265,951 | 28,160,208 | +105,743 |
| Archives | 83,881,850 | 70,978,769 | 79,841,873 | -8,863,104 |
| Parquet | 100,021,796 | 69,446,701 | 78,843,000 | -9,396,299 |
| silesia | 211,938,580 | 61,598,670 | 49,235,391 | +12,363,279 |

The [two AVI files](inputs.csv) account for 94.6% of video input. Archived separately by extension, the AVI pair cost QFold 13,645,496 extra bytes and the six MP4 files cost 9,354. This small sample cannot predict general video results.

## How much does each 7-Zip setting matter?

Extra bytes over Normal for the same folder. A dash means untested. Each row starts over from Normal. Effects overlap.

| Change | Source | Binaries | Video | Silesia |
|---|---:|---:|---:|---:|
| 4 MiB dictionary | +2,442,909 | +96,794 | +4,200,694 | +831,081 |
| 4 MiB blocks | +2,643,275 | +271,148 | +7,037,997 | +1,989,432 |
| Solid off | +2,484,011 | +255,826 | +77,542 | +31,515 |
| Fast parser, BT4 | +282,311 | +1,532,112 | +1,139,066 | +3,907,180 |
| Normal parser, HC4 | +461,317 | +306,602 | +280,741 | +3,096,555 |
| Filters off | — | -61,343 | — | +334,172 |

- Source benefits from keeping earlier data available across files. Video also benefits from history, largely within files. Even with 4 MiB blocks, 7-Zip retains a substantial lead on video.
- Silesia and binaries respond more to how 7-Zip chooses sequences of matches than to the dictionary limit. The [LZMA encoder](https://github.com/ip7z/7zip/blob/26.06/C/LzmaEnc.c#L2279-L2292) can compare alternative ways to encode upcoming data. The [research on balancing compressed size and decode time](https://arxiv.org/abs/1307.3872) motivates testing those decisions against both metrics. These tests measure sensitivity inside 7-Zip. They cannot isolate the full difference between codecs.
- The [v6 writer](../../../crates/engine/src/qf/hybrid.rs) already looks back up to eight frames selectively. Its patch search needs at least 4,096 matching bytes and skips many ordinary text frames. A longer general-purpose history can catch shorter repetitions.

## Does the effect transfer to Zstandard?

One concatenated payload per folder, sorted by relative path, Zstandard 1.5.5 level 3. LDM means long-distance matching. The last column compares the first and third configurations.

| Folder | 4 MiB window | 32 MiB window | 32 MiB + LDM | Payload bytes saved |
|---|---:|---:|---:|---:|
| Source | 8,826,926 | 6,706,864 | 5,485,890 | 3,341,036 |
| Binaries | 28,905,086 | 28,905,092 | 28,854,641 | 50,445 |
| Video | 115,659,973 | 115,689,348 | 115,657,275 | 2,698 |
| silesia | 66,454,782 | 66,397,667 | 65,676,345 | 778,437 |

## Could v6 reuse the source data?

A [separate scan](spans.csv) split the same sorted source stream into 4 KiB spans. For each span, we looked for an exact copy at any byte offset wholly inside one of the preceding eight frames. We compared bytes after matching rolling hashes. With simulated 2 MiB frames, **8,015,872 bytes** had a match. With 4 MiB frames, **9,379,840 bytes** did. These counts include repeats already cheap to compress and ignore the actual writer's ordering, filters and search limits. The 256-byte control is below the current copy minimum.

**Next experiment** — Try a bounded search for repeated source spans with existing v6 references. A single Zstandard stream omits metadata, frame independence and selective extraction costs. Actual archive savings remain unmeasured. Require gains on another source tree and the mixed backup. Recheck creation, memory and extraction with one and eight workers before adopting anything.

## Protocol

- [58 archives](archives.csv) and [24 raw payload tests](zstd.csv) in RAM on Ubuntu 24.04 under WSL. One creation per configuration, one compression worker, concurrent jobs. All restored bytes matched. Archive checks also compared paths and types. No timing or memory conclusions from these new runs.
- Linux QFold v6 at `c55b74c` with `--preset balanced --threads 1`. 7-Zip 26.06 with `-t7z -mx=5 -m0=lzma2 -ms=on -mmt=1`. Same sampling recipe and category byte counts as the prior backup. The private files are excluded. Metadata may differ between runs.
- The 7-Zip method suffixes are `:d=4m`, `:d=32m:c=4m`, `:d=32m:a=0:mf=bt4` and `:d=32m:a=1:mf=hc4` for dictionary, blocks, parser and hash chain respectively. The other trials use `-ms=off` or `-mf=off`. The [block setting](https://github.com/ip7z/7zip/blob/26.06/C/Lzma2Enc.c) also reduced the reported dictionary to 4 MiB. Disabling solid mode can lower the dictionary cap for small files. HC4 changes the search defaults too.
- Raw payloads use [Zstandard compression parameters](https://github.com/facebook/zstd/blob/v1.5.5/lib/zstd.h#L345-L377). Chunk size zero means one stream. Other runs restart every 4 MiB. The level 9 trials are exploratory.
