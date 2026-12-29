# Removing files without a full rebuild

`quarkfold edit --remove` used to unpack the whole archive to temporary storage and compress everything again. For v6 archives the development version now [copies the compressed blocks that stay the same](../../QFOLD-V6.md#edits-that-copy-compressed-blocks). Renaming works the same way. The format does not change.

## Time

One file of median size removed from each archive, with eight threads on Windows. The old rebuild used the preset of the original archive. Each time includes the check of the whole new archive before it is saved. Times are the median of three runs for the new edit and the mean of two for the rebuild, in alternating order on an otherwise quiet PC.

| Archive | Preset | Rebuild | New edit | Faster | Rebuild size | New size | Peak memory |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Source | Balanced | 0.31 s | 0.15 s | 2.1× | 2.660 MB | 2.660 MB | 94 → 24 MiB |
| Tables | Balanced | 0.31 s | 0.20 s | 1.6× | 5.061 MB | 5.058 MB | 96 → 27 MiB |
| Silesia | Balanced | 2.07 s | 0.26 s | 8.0× | 53.162 MB | 52.652 MB | 117 → 45 MiB |
| MSVC tools | Balanced | 1.27 s | 0.23 s | 5.5× | 32.042 MB | 32.046 MB | 121 → 91 MiB |
| Python | Balanced | 5.29 s | 0.48 s | 10.9× | 41.286 MB | 41.230 MB | 129 → 52 MiB |
| Backup | Balanced | 1.80 s | 0.28 s | 6.4× | 121.014 MB | 121.076 MB | 121 → 58 MiB |
| Source | Small | 1.63 s | 0.44 s | 3.7× | 2.185 MB | 2.185 MB | 73 → 58 MiB |
| Tables | Small | 2.10 s | 0.22 s | 9.8× | 4.736 MB | 4.736 MB | 87 → 52 MiB |
| Silesia | Small | 16.73 s | 0.92 s | 18.2× | 43.605 MB | 43.605 MB | 146 → 113 MiB |
| MSVC tools | Small | 11.45 s | 1.45 s | 7.9× | 25.915 MB | 25.915 MB | 152 → 131 MiB |
| Python | Small | 18.97 s | 2.21 s | 8.6× | 35.255 MB | 35.255 MB | 150 → 90 MiB |
| Backup | Small | 18.76 s | 1.13 s | 16.6× | 112.941 MB | 112.937 MB | 197 → 115 MiB |

The six Balanced edits took 1.6 instead of 11.0 seconds together, and the six Small edits 6.4 instead of 69.6 seconds. The rebuild also wrote every unpacked file to the temporary folder. The new edit writes only the new archive.

## Checks

- 128 removals from the Balanced and Small archives of 15 test sets: a small, a medium and the largest file, a folder and ten random files where the set has them. Version 0.15.1 restored every remaining file byte for byte with its time. For three sets 0.5.0 did so too.
- The engine tests remove each entry of an archive with copies, shared sections and patches in all three presets, restore the rest and look for bytes of the removed file in the new archive.
- Changed records of shared sections are either refused or restore the same file, in 2,000 mutations. Of 64 damaged archives none was saved as a wrong edit, and failed edits left no file behind.
- Six deliberate mistakes in the new code were each caught by a test.

## Limits

- Two of 64 Balanced archives grew after a tiny removal, by 0.01 and 0.06 MB (at most 0.15%). A block that is compressed again can come out slightly larger than before. No Small archive grew.
- Removing many files spread over an archive compresses more blocks again and is slower.
- The times above cover removals only. [Added files and password-protected v6 archives](../../QFOLD-V6.md#edits-that-copy-compressed-blocks) now also copy compressed blocks, but have not been timed yet.
- Choosing a preset and archives before v6 still use the full rebuild.
- Only one Windows PC was measured.
