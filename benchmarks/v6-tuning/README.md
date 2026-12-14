# QFold v6 extraction and size tests

[All measurements](TABLES.md) · [Balanced CSV](balanced.csv) · [Size CSV](size.csv) · [Format and compatibility](../../QFOLD-V6.md#indexed-hybrid)

**Balanced** extracts the same archives with fewer copies and a shorter queue. Across Silesia, enwik9 and two Windows libraries, the new reader reduced median extraction time by 14–18% and peak extraction memory by 5–32%. On Silesia, peak creation memory also fell, at the cost of slower creation. Shorter jobs saw mixed results. The synthetic shifted files took slightly longer to extract.

**Small** produced the smallest archive on all four inputs, saving 5.3–13.8% compared with 7-Zip and 13.2–18.0% compared with RAR. It took longer to extract than both alternatives on every input. On Silesia it took 19.17 s to create the archive, compared with 28.08 s for 7-Zip and 3.37 s for RAR.

The Small preset tries independent LZMA and PPMd models and applies reversible transforms when appropriate. It needs an updated v6 reader. This setting trades speed for size. In particular, PPMd can take much longer to decode than the Balanced preset. The new encoders use existing libraries. The results measure the complete QuarkFold archiver, including file matching and codec selection.

## How we measured

Windows 11 Pro, Ryzen 7 9800X3D, eight requested threads. All commands run as new processes on original files or folders. Timers include file I/O. Each method receives a warmup followed by measured passes in rotating order. Each extraction is compared with the original paths and file contents byte for byte outside the timed interval. The driver hashes relative file names and content digests before and after each group. These corpora were used for tuning. Small timing differences can be noise.

- **Balanced** compares the indexed hybrid from [5870bc5](https://github.com/La2o/QuarkFold/commit/5870bc57efe6c00a6e30979b690cc8345ad0f2c7) with the updated build. Six passes per method, 256 MiB worker target, unencrypted. Both readers extract the same reference archive made by the earlier build. The driver also compares the bytes of each freshly created archive to that reference. The two Windows libraries come from the Rust toolchain and Chrome 158.0.8127.109. Different versions may have different content.
- **Size comparison** measures three passes per method on Canterbury, Calgary, Large Corpus and Silesia. QuarkFold uses Small and a 256 MiB worker target. 7-Zip 26.06 x64 uses solid 7z at level 9. RAR 7.23 x64 uses solid RAR at level 5 with external configuration disabled. Both use their own dictionary and memory defaults at these levels. RAR is the command-line archiver from the WinRAR distribution. Settings differ in memory use and parallelism. Results do not cover every combination of filters, dictionaries, presets or file types.
- The tables show medians. Peak memory is the process peak working set, which includes more than the codec itself. Encrypted operations require additional work and memory for password derivation. These timings are for unencrypted archives.

## Reproduce

Use the [corpus instructions](../3b886d9/RESULTS.md#reproduce). Build the [hybrid CLI](../../QFOLD-V6.md#indexed-hybrid) from each revision in separate directories. Place the earlier executable in `artifacts/previous`. Use matching copies of the external tools and Windows DLLs. Run from the repository root in PowerShell 7.4 or later.

```powershell
$cli = "target/hybrid/release/quarkfold.exe"
$data = "artifacts/data"
$rust = "artifacts/rustc_driver-d24bea50b893912f.dll"
$browser = "artifacts/chrome.dll"
python -B scripts/v6_tuning.py balanced $cli artifacts/canterbury "$data/large" artifacts/silesia $rust $browser artifacts/enwik9 "$data/versions" "$data/shifted" --previous artifacts/previous/quarkfold.exe > artifacts/balanced.csv
python -B scripts/v6_tuning.py size $cli artifacts/canterbury "$data/calgary" "$data/large" artifacts/silesia --seven artifacts/x64/7za.exe --rar artifacts/rar-723/Rar.exe > artifacts/size.csv
python -B scripts/v6_report.py artifacts > artifacts/TABLES.md
```

### Measured executable hashes

| Executable | SHA-256 |
|---|---|
| Previous v6 | `0c1015c4bf5b8cfd664b76b06e4418d8f0d6a6518c577da3d48237c840a3093a` |
| Updated v6 | `8844ecc6e7fa19e69994564581066c61ce7c3b83917ffe86eb4eebfbf6fca16e` |
| 7za | `dd3757f31c97e33776f2590317d4fb12f2da075db3dbb1e3f94d0f2a01d84ffa` |
| RAR | `f561764bc3e9ed208744321a89a819b562edeaf06e203c02a06976121fda1991` |
