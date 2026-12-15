# Indexed v6 restore trials and held-out comparisons

[Tables](TABLES.md) · [Restore CSV](restore.csv) · [Held-out CSV](holdout.csv) · [Roadmap](../../ROADMAP.md)

The new reader cut Small restore time by 19.7–43.6% at 256 MiB compared with `26d95f0` on the four tuning corpora. Peak process memory rose on every corpus. At 64 MiB the new reader used about 29 MiB on Silesia and ran over three times slower than at 256 MiB. The 7-Zip reader was faster on each tuning corpus.

On four separate held-out files, Small won on size twice (release notes and C source). RAR produced the smallest wheel archive. 7-Zip produced the smallest DLL archive. Small led on DLL restore time in this sample. RAR was fastest to create all four. These are local results from one Windows machine. They do not establish general superiority or independent replication.

## Method

Same host, [corpora, tools and flags](../v6-tuning/README.md) as the previous measurements. Eight requested threads. A warmup precedes rotated measured runs. Wall time includes process launch and disk I/O. Each restored file set and all bytes were checked outside the timer. Memory is the process peak working set. A worker target does not constrain the whole process. Unencrypted trials.

The restore comparison uses a single Small archive from `26d95f0` per corpus and a solid 7z level 9 reference. The other comparison uses new inputs selected before encoder work, including compressed data. CPython 3.12.10 x64 on Windows provides NEWS.txt, python312.dll and Lib/ensurepip/_bundled/pip-25.0.1-py3-none-any.whl. Use sqlite3.c from the [SQLite 3.46.1 amalgamation](https://www.sqlite.org/2024/sqlite-amalgamation-3460100.zip). CSV fingerprints cover the relative file name and content digest. These four files now belong to the regression suite. Reserve fresh inputs for future blind comparisons.

## Reproduce

Use [release-mode hybrid builds](../../QFOLD-V6.md#indexed-hybrid) from `26d95f0` and `0fe7094`. The measured reader SHA-256 was `2ccc35d6b72db58180b16c25fc4e8498595e9b91c330d1f140542b2ca615aa6d`. The baseline and external tool hashes are in the previous report. Put the four individual files in artifacts/holdout and run from the repository root in PowerShell 7.4+.

```powershell
$env:PYTHONUTF8 = '1'
$old = 'artifacts/previous/quarkfold.exe'
$cli = 'target/release/quarkfold.exe'
$seven = 'artifacts/x64/7za.exe'
$rar = 'artifacts/rar-723/Rar.exe'
python -B scripts/v6_restore.py $old $cli $seven artifacts/canterbury artifacts/data/calgary artifacts/data/large artifacts/silesia > artifacts/restore.csv
$files = Get-ChildItem artifacts/holdout -File | Sort-Object Name | ForEach-Object FullName
python -B scripts/v6_tuning.py size $cli $files --seven $seven --rar $rar > artifacts/holdout.csv
```

## Adaptive encoding and scaling

[Small comparisons](adaptive.csv) · [Sparse scaling](scale.csv) · [GPU probe](gpu/README.md)

Small produced a 524,145-byte telemetry archive (13.3% smaller) and a 1,159,874-byte four-symbol archive (2.6% smaller). The constant file retained identical size while its median creation time fell from 1.69 s to 0.49 s. Balanced creation at 200 GiB was essentially tied. At 50 GiB the two passes disagreed about the winner. Treat the large-file results as a memory and correctness check.

Compare the reader revision with encoder revision `c292219`. The measured encoder SHA-256 was `1172efdb8784335bb74fc803b4e249b0d4c8df5ea3e14bc58e9c86bd2754449b`. These inputs are regression cases. Telemetry comes from [the synthetic generator](../../scripts/extended_benchmark.py). E.coli is from Large Corpus. The fill file contains exactly 64 MiB of zero bytes.

For the scale check, each GiB contains an eight-byte marker crossing a 4 MiB boundary, and the final byte is nonzero. The sparse file is otherwise entirely zero. Each writer archives the same file twice, in opposite order. The test compares all archive bytes, verifies every archive with the corresponding CLI, then extracts one copy per size through 50 GiB and compares it to the source. Setup, comparison and cleanup are untimed. The extraction column of the raw CSV is blank where no disk restore was performed. The single restore at each size is a correctness check. Logical throughput on sparse data does not measure physical disk bandwidth. Two passes without warmup are directional and sensitive to cache state.

Run the following to complete the tables. The default scaling run is 1 GiB. The full run requires a scratch volume with space for the logical files and may take several minutes. The Windows generator uses fsutil to mark only its own temporary input as sparse.

```powershell
$next = 'artifacts/updated/quarkfold.exe'
python -B -c "from pathlib import Path; Path('artifacts/fill.bin').write_bytes(bytes(64<<20))"
python -B scripts/v6_tuning.py adaptive $next artifacts/data/telemetry artifacts/data/large/E.coli artifacts/canterbury artifacts/fill.bin --previous $cli --runs 4 > artifacts/adaptive.csv
python -B scripts/v6_scale.py $cli $next --gib 1 50 200 --restore-through 50 > artifacts/scale.csv
python -B scripts/roadmap_report.py artifacts > artifacts/TABLES.md
```

## Reader compatibility

A separate check used the portable Windows CLI after the recovery and cancellation changes. This check compared file names and contents outside the timed trials. For each input, create a Small archive with eight requested threads and a 256 MiB worker target. Restore it with both the updated and `26d95f0` readers. For the original four corpora also restore a `26d95f0` archive with the updated reader. All 16 restores matched their sources byte for byte.

| Input | Updated archive bytes | Earlier Small reader | Updated reader | Updated reader on old archive |
|---|---:|---|---|---|
| Canterbury | 416,848 | ✅ | ✅ | ✅ |
| Calgary | 758,125 | ✅ | ✅ | ✅ |
| Large Corpus | 2,295,645 | ✅ | ✅ | ✅ |
| Silesia | 46,085,463 | ✅ | ✅ | ✅ |
| Telemetry | 524,145 | ✅ | ✅ | — |
| Constant 64 MiB | 10,930 | ✅ | ✅ | — |

Here a check indicates exact restoration. A dash means that direction was skipped. Compatibility applies to these indexed v6 builds. The standard v5-only application cannot read these files.
