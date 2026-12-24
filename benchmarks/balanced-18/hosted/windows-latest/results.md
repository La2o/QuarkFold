## Silesia · Balanced · win32

AMD64 Family 25 Model 17 Stepping 1, AuthenticAMD, 4 logical CPUs available.
Candidate commit: `dda17f342638db4b3ab9cecc6cb8536922eade5e`.
Baseline commit: `76a5ea6e5d2453e93573e23bc8c19ad008c850fc`.

- 76a5ea6 · quarkfold 0.14.0 · SHA-256 `8957f3c5f2c695736a1036a78d63cf20ead4b5e766edbd15dbaa5acdf27c3697`
- candidate · quarkfold 0.14.0 · SHA-256 `18d8661ff2427dee9b217ab163245a3290492bafe4b9c65dc447ec76724adb67`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 55,816,670 | 17,731.31 | 11.40 | 22.81 |
| 1 | create | 76a5ea6 | - | 2 | 55,818,357 | 18,282.99 | 11.06 | 22.77 |
| 1 | extract-fs | 76a5ea6 | candidate | 4 | 55,818,357 | 239.98 | 842.25 | 13.67 |
| 1 | extract-fs | candidate | 76a5ea6 | 4 | 55,816,670 | 239.79 | 842.92 | 13.74 |
| 1 | extract-fs | candidate | candidate | 4 | 55,816,670 | 238.03 | 849.14 | 13.73 |
| 1 | extract-fs | 76a5ea6 | 76a5ea6 | 4 | 55,818,357 | 245.47 | 823.40 | 13.70 |
| 1 | test | 76a5ea6 | candidate | 4 | 55,818,357 | 180.40 | 1,120.37 | 13.61 |
| 1 | test | candidate | 76a5ea6 | 4 | 55,816,670 | 182.71 | 1,106.23 | 13.66 |
| 1 | test | candidate | candidate | 4 | 55,816,670 | 180.70 | 1,118.51 | 13.59 |
| 1 | test | 76a5ea6 | 76a5ea6 | 4 | 55,818,357 | 181.74 | 1,112.13 | 13.60 |
| 4 | create | candidate | - | 2 | 55,848,520 | 6,700.52 | 30.16 | 62.76 |
| 4 | create | 76a5ea6 | - | 2 | 55,850,207 | 6,760.45 | 29.90 | 65.15 |
| 4 | extract-fs | 76a5ea6 | candidate | 4 | 55,850,207 | 113.27 | 1,784.38 | 29.64 |
| 4 | extract-fs | candidate | 76a5ea6 | 4 | 55,848,520 | 120.16 | 1,682.06 | 29.78 |
| 4 | extract-fs | candidate | candidate | 4 | 55,848,520 | 120.05 | 1,683.70 | 29.90 |
| 4 | extract-fs | 76a5ea6 | 76a5ea6 | 4 | 55,850,207 | 110.88 | 1,822.91 | 29.92 |
| 4 | test | 76a5ea6 | candidate | 4 | 55,850,207 | 99.68 | 2,027.75 | 29.83 |
| 4 | test | candidate | 76a5ea6 | 4 | 55,848,520 | 91.47 | 2,209.67 | 29.54 |
| 4 | test | candidate | candidate | 4 | 55,848,520 | 86.57 | 2,334.82 | 29.37 |
| 4 | test | 76a5ea6 | 76a5ea6 | 4 | 55,850,207 | 97.06 | 2,082.41 | 29.72 |
