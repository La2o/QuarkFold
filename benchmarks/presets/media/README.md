# Can repeated video packets close the size gap?

**No identical packets were found.** In the [earlier comparison](../diagnosis/README.md), the two AVI files alone cost Balanced 13,645,496 more bytes than 7-Zip Normal. We checked all 10,745 complete video packets, including the 7,565 at least 4 KiB long. None of the 111,033,053 payload bytes belonged to a repeated packet, even allowing unlimited history across both files.

We then checked arbitrary byte ranges in those files and the separate binary sample. Both groups used the private backup selection from the earlier comparison. Each group is a single raw stream in relative path order. The table counts **raw target bytes** that could come from any of the preceding eight frames. Columns overlap. Smaller minimums are hypothetical.

| Group | Frame | Marker search | 4 KiB aligned targets | 4 KiB floor, upper bound | 1 KiB floor, upper bound | 256 B floor, upper bound |
|---|---:|---:|---:|---:|---:|---:|
| 2 AVI, 111,149,056 B | 2 MiB | 0 | 0 | 0 | 0 | 0 |
| Same AVI | 4 MiB | 0 | 0 | 0 | 0 | 0 |
| 36 binaries, 67,108,834 B | 2 MiB | 15,066 | 241,664 | 263,674 | 958,416 | 1,220,127 |
| Same binaries | 4 MiB | 15,066 | 172,032 | 204,535 | 893,355 | 1,176,502 |

At the current 4 KiB floor, expanding the binary search could expose at most another 248,608 raw bytes on the 2 MiB layout, under 0.38% of the binary input. Already compressible ranges and copy metadata reduce the value of a hit. These bounds apply only to exact cross-frame copies on these layouts. Actual archive sizes depend on the encoder, framing and neighboring files. The next useful test is how shorter matches are encoded inside frames. Keep packet-specific copying out of the writer on this evidence.

## Measurement

- [Packet counts](avi.csv) compare entire nonempty `dc` and `db` payloads in the first flat AVI `movi` list, skipping padding and incomplete final chunks. The raw stream tests include all bytes, including headers and partial chunks.
- [Marker search](markers.csv) simulates the [v6 Balanced binary search](../../../crates/engine/src/qf/hybrid.rs) before choosing a patch. It samples byte diversity, indexes 8-byte words starting at `0xd3` at least 512 bytes apart and the last word, then extends exact matches. It omits source-code classification and stops if a frame would need the FastCDC fallback.
- [Span counts](spans.csv) test every possible source offset fully inside an earlier frame. The 4 KiB grid counts nonoverlapping aligned targets with any source alignment. The CSV also reports how many have an aligned source. Rolling hashes filter candidates and every hit requires a byte comparison.
- For an upper bound with minimum length *L* and grid spacing *s*, every length-*L* match contains a grid-aligned span of *L − s + 1* bytes. Its start is at most *s − 1* bytes after the start of the match. Expand each hit by *s − 1* on both sides, clip to the frame and count the union. Every byte of a longer match belongs to some length-*L* match. This deliberately overcounts possible coverage and ignores the writer's admission rules.

## Repeat on local samples

Use Python 3.9+ and a C++17 compiler in Linux or WSL. Set `video` and `bin` to directories containing the selected AVI and EXE/DLL files respectively, up to 128 MiB per group. The original files are private. The scripts print aggregate CSV to standard output. The following commands put the probe in RAM and avoid creating any archives or restored files.

```sh
cd benchmarks/presets/media
work=$(mktemp -d /dev/shm/qfmedia.XXXXXXXX)
TMPDIR="$work" g++ -std=c++17 -O3 spans.cpp -o "$work/spans"
QF_MEDIA_PROBE="$work/spans" python3 -B test_media.py
python3 -B measure.py avi --video "$video"
python3 -B measure.py markers --video "$video" --binary "$bin"
python3 -B measure.py spans --probe "$work/spans" --video "$video" --binary "$bin"
```
