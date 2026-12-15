# Indexed v6 restore trials and held-out comparisons

[Tables](TABLES.md) · [Restore CSV](restore.csv) · [Held-out CSV](holdout.csv) · [Roadmap](../../ROADMAP.md)

The new reader cut Small restore time by 19.7–43.6% at 256 MiB compared with `26d95f0` on the four tuning corpora. Peak process memory rose on every corpus. At 64 MiB the new reader used about 29 MiB on Silesia and ran over three times slower than at 256 MiB. The 7-Zip reader was faster on each tuning corpus.

On four separate held-out files, Small won on size twice (release notes and C source). RAR produced the smallest wheel archive. 7-Zip produced the smallest DLL archive. Small led on DLL restore time in this sample. RAR was fastest to create all four. These are local results from one Windows machine. They do not establish general superiority or independent replication.

## Method

Same host, [corpora, tools and flags](../v6-tuning/README.md) as the previous measurements. Eight requested threads. A warmup precedes rotated measured runs. Wall time includes process launch and disk I/O. Each restored file set and all bytes were checked outside the timer. Memory is the process peak working set. A worker target does not constrain the whole process. Unencrypted trials.

The restore comparison uses a single Small archive from `26d95f0` per corpus and a solid 7z level 9 reference. The other comparison uses new inputs selected before encoder work, including compressed data. CPython 3.12.10 x64 on Windows provides NEWS.txt, python312.dll and Lib/ensurepip/_bundled/pip-25.0.1-py3-none-any.whl. Use sqlite3.c from the [SQLite 3.46.1 amalgamation](https://www.sqlite.org/2024/sqlite-amalgamation-3460100.zip). CSV fingerprints cover the relative file name and content digest. These four files now belong to the regression suite. Reserve fresh inputs for future blind comparisons.

## Reproduce

Use [release-mode hybrid builds](../../QFOLD-V6.md#indexed-hybrid) from the indicated revisions. The measured reader SHA-256 was `2ccc35d6b72db58180b16c25fc4e8498595e9b91c330d1f140542b2ca615aa6d`. The baseline and external tool hashes are in the previous report. Put the four individual files in artifacts/holdout and run from the repository root in PowerShell 7.4+.

```powershell
$env:PYTHONUTF8 = '1'
$old = 'artifacts/previous/quarkfold.exe'
$cli = 'target/release/quarkfold.exe'
$seven = 'artifacts/x64/7za.exe'
$rar = 'artifacts/rar-723/Rar.exe'
python -B scripts/v6_restore.py $old $cli $seven artifacts/canterbury artifacts/data/calgary artifacts/data/large artifacts/silesia > artifacts/restore.csv
$files = Get-ChildItem artifacts/holdout -File | Sort-Object Name | ForEach-Object FullName
python -B scripts/v6_tuning.py size $cli $files --seven $seven --rar $rar > artifacts/holdout.csv
python -B scripts/roadmap_report.py artifacts > artifacts/TABLES.md
```
