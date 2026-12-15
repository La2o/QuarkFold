# QFold v6 development benchmarks

Compare the published Windows x64 CLI from 0.5.0 with the local 0.6.0 development build on a Ryzen 7 9800X3D. The [separate reader study](../v6-restore-060/README.md) holds the archive constant and includes 7-Zip. The [v7 lab](../../QFOLD-V7.md) uses a different format.

## Creation and extraction

Each pair shows **0.5.0 → development**. ✅ marks a median more than 1% lower than the other value. This visual threshold does not imply statistical significance. Archive sizes matched in all nine cases. Every timed restore and warmup passed file path and byte comparison.

| Input | Preset | Both archives (bytes) | Create ms | Extract ms | Create peak MiB | Extract peak MiB |
|---|---|---:|---:|---:|---:|---:|
| python-source | Balanced | 278,016 | ✅ 12.33 → 12.47 | 26.58 → 26.68 | ✅ 15.23 → 15.41 | 7.48 → 7.51 |
| python-source | Small | 213,257 | 278.80 → 276.92 | 46.95 → ✅ 46.17 | 22.75 → 22.65 | 118.71 → 119.31 |
| linear-rows | Balanced | 1,218 | 10.49 → ✅ 10.29 | 8.00 → 8.06 | 31.45 → 31.53 | 9.99 → 10.05 |
| linear-rows | Small | 322 | 421.69 → ✅ 15.72 | 10.95 → ✅ 10.29 | 44.49 → ✅ 25.23 | 8.79 → 8.79 |
| canterbury | Balanced | 630,019 | ✅ 11.56 → 11.72 | ✅ 9.70 → 9.99 | 30.51 → 30.43 | 9.65 → 9.65 |
| canterbury | Small | 416,848 | 393.43 → ✅ 368.32 | 43.87 → 43.49 | 40.87 → 40.79 | ✅ 89.64 → 91.00 |
| large | Balanced | 2,888,853 | 17.68 → 17.51 | 10.52 → 10.57 | ✅ 30.48 → 30.79 | 19.54 → 19.62 |
| large | Small | 2,295,645 | 1,520.28 → ✅ 1,446.95 | 172.18 → 171.83 | 101.96 → ✅ 100.22 | 50.57 → 50.57 |
| mixed | Balanced | 67,115,386 | ✅ 87.64 → 88.95 | 107.26 → ✅ 91.62 | ✅ 112.95 → 114.47 | 69.04 → 69.01 |

**Interpretation.** On held-out Python sources, Small creation was almost even in the final run (279 vs 277 ms), despite a larger difference under load (357 vs 318 ms). On Canterbury and Large, the final Small creation medians fell by 6.4% and 4.8%. Balanced creation on mixed data took 1.5% longer and used 1.3% more peak memory. The largest gain on linear rows is deliberately narrow. A short row description gives the Small writer a bound that lets it abandon expensive models early. The Python sources are a separate holdout. Repeated runs include process startup and filesystem effects. Small time differences and changes in the direction of a win between the two reader studies require more trials.

[Measured pairs](paired.csv) · [Initial run](initial.csv) · [Generator and runner](../../scripts/v6_candidate.py)

The table uses the final local build with other QuarkFold tests and builds stopped. Initial timings from an earlier development binary are included separately because other work may have affected them. Each run requests eight threads. Each build gets one warmup and four timed trials in alternating order per case. Peaks are medians of Windows process peak working sets. Timing excludes the separate byte check. Each CSV includes input hashes. These are local checks, with no outside lab involved.

- **python-source** uses Python 3.12.10 standard library sources from asyncio, email, json and xml. It was held out of the codec changes.
- **linear-rows** generates 120,000 fixed-width records with two linear counters. It targets the existing row codec.
- **canterbury** and **large** are the public [Canterbury and Large collections](../v6-tuning/README.md) used in earlier development.
- **mixed** starts with a 30-byte text file, followed by a 256 MiB file with one deterministic pseudorandom MiB in each four. This checks the direct read path after a short file.

## Sparse files

[Scale measurements](scale.csv) use eight threads and a 256 MiB worker budget. Each file has a changing marker per GiB and a final nonzero byte. Two passes per build in reversed order produced matching compressed payloads and passed archive integrity tests. One 1 GiB restore from the development build was also compared byte for byte. The 50 GiB case only ran the integrity test. The scale measurements used the initial development binary. Sparse data cannot predict dense disk or backup throughput.

| Input | Both archives (bytes) | Median create ms | Median create peak MiB | Median integrity test ms |
|---|---:|---:|---:|---:|
| 1 GiB | 40,110 | 133.69 → 121.76 | 61.86 → 61.83 | 16.05 → 15.71 |
| 50 GiB | 1,997,924 | 7,782.12 → 7,629.05 | 62.57 → 62.66 | 379.53 → 372.60 |

## Restart after forced interruption

[Raw result](restart.csv) · [Test script](../../scripts/v6_restart.py)

A separate 50 GiB test wrote every source byte to disk. Each of 50 one-GiB files alternated repeated station records with deterministic binary regions. A short manifest preceded the large files. The test checks scratch space before starting. It terminates its own first writer after seeing at least 16 saved frames, verifies no final archive appeared, then starts a new process with the same arguments. It compares all restored file paths and bytes.

| Source files | Reused MiB | Archive bytes | Retry seconds | Restore seconds | Restore peak MiB |
|---:|---:|---:|---:|---:|---:|
| 51 | 96.0 | 3,361,901,439 | 27.17 | 32.16 | 31.76 |

This was one recovery test on highly repetitive synthetic data. Timings exclude generation, the interrupted first attempt and byte comparison. A forced exit left a partial temporary file, which the script removed along with the isolated test directory after verification.

## GPU decision

The [D3D11 page compactor](../v6-roadmap/gpu/README.md) is a separate CPU/GPU probe. It checks a possible preprocessing step on 128 MiB host buffers. The RTX 4090 needed 17.38 ms for sparse pages and 23.79 ms for mixed pages including transfers. CPU medians were 4.42 ms and 6.37 ms respectively. Initial device and shader setup added 267 ms. All [probe records](gpu.csv) passed verification. Leave this path on the CPU. This result only applies to this compactor and hardware.

## Reproduce on Windows

Use PowerShell 7, the input directories above and a separate working directory on a drive with space for temporary files. The GPU probe has its own [build instructions](../v6-roadmap/gpu/README.md). Use new CSV filenames when repeating measurements.

```powershell
cargo build --workspace --release --locked
$old = 'artifacts/release-dcb5ca4/win/quarkfold.exe'
$new = 'target/release/quarkfold.exe'
python -B scripts/v6_candidate.py $old $new artifacts/canterbury artifacts/next/data/large --work artifacts > new-paired.csv
python -B scripts/v6_scale.py $old $new --gib 1 50 --restore-through 1 --work artifacts > new-scale.csv
./benchmarks/v6-roadmap/gpu/gpu_probe.exe 128 9 > new-gpu.csv
# Requires at least 254 GiB free for the conservative scratch-space check.
python -B scripts/v6_restart.py $new --work artifacts --gib 50 > new-restart.csv
```

| Executable for final paired run | SHA-256 |
|---|---|
| 0.5.0 | `2aa46d12d552f7864b4128379652973873efc546cc666a2197193b3727862dd6` |
| Development | `79a36ef29a73e49bb8ac294d99025d6e8dad98fdd94363dda312bbbd9d3a7f40` |
