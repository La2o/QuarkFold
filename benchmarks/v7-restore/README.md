# Faster v7 Compact extraction on Webster and Mozilla

[New memory and throughput results](../v7-memory/README.md) · [Results by file](RESULTS.md) · [Raw extraction trials](read.csv) · [Direct creation checks](creation.csv) · [Previous study](../v7-bsc/README.md)

**Compact reduced full-suite extraction time by 6.2% serially and 7.0% in parallel.** The 12 archives totaled 45,509,328 bytes, 3,064 fewer than the previous Compact run. Serial Compact led 7-Zip on six files. The 7-Zip total was still lower at 1,402 ms versus 1,593 ms. V6 Fast finished in 315 ms with 68,017,916 archive bytes.

| Full file | Serial ms, previous → new | Parallel ms, previous → new | New serial MiB/s | New parallel MiB/s | Archive change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Webster | 492.29 → 404.35 | 172.36 → 148.35 | 97.78 | 266.52 | −2,372 bytes |
| Mozilla | 355.84 → 351.52 | 113.99 → 87.86 | 138.96 | 556.00 | Identical bytes |

Mozilla's 1.2% serial difference is small enough to treat as a tie. Its larger parallel improvement came with a median peak working set of 50.88 MiB, up from 44.94 MiB. Webster used 90.67 MiB in parallel, up from 90.66 MiB. Parallel timings use different worker limits across revisions.

The 23 one-frame cases went from 624 to 613 ms in total, a modest change. Compact's 17,311,435 archive bytes beat the previous total by 17,204 bytes. The two builds opened all 35 of each other's archives and restored the originals exactly. Use the paired results here when comparing changes. The earlier study ran under different machine load.

## What changed

- **Webster** contains text wrapped at fairly consistent line widths. The reader now scans runs between control characters and looks back for the space at which to insert each predicted line break. This avoids scanning every word twice. The encoder also tries skipping the native LZP pass when the previous winner used it, keeping the alternative only if it fits within that winner's byte count. All ten Webster frames shrank, by 2,372 bytes in total.
- **Mozilla** contains many plain LZMA frames. Serial extraction now passes those payloads directly to the decoder. Consecutive frames with identical settings reuse a dictionary allocation after resetting the model and history. Changing LZMA literal contexts gave inconsistent speed results in probes, so the archived data stayed identical.
- **Parallel extraction** allows up to eight concurrent records for raw, Zstandard and plain LZMA frames. More memory-intensive records use two of the eight slots, so no more than four run at once. Worker count also depends on available hardware and file length. The calling thread verifies the final digest and writes output in order. The previous reader used up to four workers plus the caller.

## How we checked

Windows x64, Ryzen 7 9800X3D, warm caches. These were development inputs. Results on independent data and other processors remain open. The 23 one-frame inputs include 12 prefixes of files in the full Silesia suite. Keep the two groups separate.

The [runner](../v7-bsc/measure.py) measured the previous Compact executable and archives alongside the new ones. Each extraction started a fresh process and wrote real output to a fresh path. Each method occupied every timing position once after warmup. Six serial methods ran on each one-frame input. The full-file suite included three additional parallel methods in the rotation. We checked all 1,800 measured restores and 246 warmups byte for byte outside the timer. The tables sum the per-file medians. Restore MiB/s uses total original MiB divided by the sum of median seconds.

All 80 new Compact frames fit the corresponding **previous Compact** payload. Six archives shrank and 29 stayed the same size. The [creation check](../v7-bsc/check_creation.py) independently built each new archive directly from source. All 35 matched the new archives prepared by refining Small. Six concurrent creation jobs overlapped compilation, so these creation durations are diagnostic only. Extraction ran after those jobs completed.

V7 is a single-file research format. V6 Fast and 7-Zip restore named files in directories, while v7 stores content only. Test and extraction cover different work. These tables time extraction. The desktop comparison measures archive testing. Native libbsc records require separate trusted fingerprints from the local encoder. Their verification is timed. As in the [previous setup](../v7-bsc/README.md), the archive byte counts exclude local verification files.

## Reproduce

Follow the [Windows setup](../v7-bsc/README.md#reproduce-on-windows) and [native build instructions](../v7-bsc/BUILD.md) for each revision. Preserve the previous native executable and its locally prepared work directory. In each build, copy the native lab executable to the path used below before building the other revision. The previous reader was built from commit `b05a6cb` with the same release settings. The new runner checks the previous archive hashes against the committed creation table.

```powershell
$lab = 'artifacts/v7-next2/fast.exe'
$work = 'artifacts/v7-next2/fast'
$opts = @('--lab',$lab,'--cli','target/release/quarkfold.exe','--seven','artifacts/x64/7za.exe',
    '--work',$work,'--previous-lab','artifacts/next-v7/final.exe','--previous-work','artifacts/next-v7/final')
python -B benchmarks/v7-bsc/measure.py @opts --prepare-only
python -B benchmarks/v7-bsc/check_creation.py --lab $lab --work $work --jobs 6 --csv artifacts/creation.csv
python -B benchmarks/v7-bsc/measure.py @opts --read-only --csv artifacts/read.csv
python -B benchmarks/v7-bsc/report.py --csv artifacts/read.csv --output artifacts/RESULTS.md
python -B benchmarks/v7-restore/cross_read.py --lab $lab --work $work --previous-lab artifacts/next-v7/final.exe --previous-work artifacts/next-v7/final
```

The [cross-read check](cross_read.py) requires local archives matching both recorded creation tables. Keep the verification files from each local writer. Never accept a verification file supplied with a third-party archive.

The new native executable's SHA-256 was `fbc21fb2a70481362d7954083845a4ed9202a3b9a81ad254795d96eaf24354ed`. The previous executable, v6 Fast CLI, 7za and native library hashes appear in the [previous build record](../v7-bsc/README.md#reproduce-on-windows).
