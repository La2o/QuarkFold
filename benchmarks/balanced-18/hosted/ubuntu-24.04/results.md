## Silesia · Balanced · linux

Intel(R) Xeon(R) 6975P-C, 4 logical CPUs available.
Candidate commit: `dda17f342638db4b3ab9cecc6cb8536922eade5e`.
Baseline commit: `76a5ea6e5d2453e93573e23bc8c19ad008c850fc`.

- 76a5ea6 · quarkfold 0.14.0 · SHA-256 `b924d142efc2e1b679502dab277b108eae7fdda752e5b14731abd6a29eedf71e`
- candidate · quarkfold 0.14.0 · SHA-256 `816cd90b4c411eb9991bd0745b36b35c6003b1421ae9a6a830f01e59613ae283`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 55,816,667 | 19,344.55 | 10.45 | 31.09 |
| 1 | create | 76a5ea6 | - | 2 | 55,818,354 | 19,861.71 | 10.18 | 30.43 |
| 1 | extract-fs | 76a5ea6 | candidate | 4 | 55,818,354 | 199.68 | 1,012.22 | 15.02 |
| 1 | extract-fs | candidate | 76a5ea6 | 4 | 55,816,667 | 199.50 | 1,013.11 | 14.51 |
| 1 | extract-fs | candidate | candidate | 4 | 55,816,667 | 198.95 | 1,015.94 | 14.92 |
| 1 | extract-fs | 76a5ea6 | 76a5ea6 | 4 | 55,818,354 | 199.67 | 1,012.29 | 14.62 |
| 1 | extract-ram | 76a5ea6 | candidate | 4 | 55,818,354 | 203.32 | 994.09 | 14.96 |
| 1 | extract-ram | candidate | 76a5ea6 | 4 | 55,816,667 | 203.15 | 994.95 | 14.53 |
| 1 | extract-ram | candidate | candidate | 4 | 55,816,667 | 204.43 | 988.68 | 14.96 |
| 1 | extract-ram | 76a5ea6 | 76a5ea6 | 4 | 55,818,354 | 203.72 | 992.17 | 14.56 |
| 1 | test | 76a5ea6 | candidate | 4 | 55,818,354 | 154.13 | 1,311.37 | 14.83 |
| 1 | test | candidate | 76a5ea6 | 4 | 55,816,667 | 154.17 | 1,311.02 | 14.60 |
| 1 | test | candidate | candidate | 4 | 55,816,667 | 154.33 | 1,309.63 | 14.81 |
| 1 | test | 76a5ea6 | 76a5ea6 | 4 | 55,818,354 | 154.23 | 1,310.47 | 14.48 |
| 4 | create | candidate | - | 2 | 55,848,517 | 7,604.83 | 26.58 | 71.62 |
| 4 | create | 76a5ea6 | - | 2 | 55,850,204 | 7,705.14 | 26.23 | 70.42 |
| 4 | extract-fs | 76a5ea6 | candidate | 4 | 55,850,204 | 93.18 | 2,169.08 | 32.60 |
| 4 | extract-fs | candidate | 76a5ea6 | 4 | 55,848,517 | 92.83 | 2,177.43 | 32.55 |
| 4 | extract-fs | candidate | candidate | 4 | 55,848,517 | 93.72 | 2,156.67 | 32.65 |
| 4 | extract-fs | 76a5ea6 | 76a5ea6 | 4 | 55,850,204 | 92.62 | 2,182.29 | 32.42 |
| 4 | extract-ram | 76a5ea6 | candidate | 4 | 55,850,204 | 92.42 | 2,186.93 | 32.67 |
| 4 | extract-ram | candidate | 76a5ea6 | 4 | 55,848,517 | 93.28 | 2,166.80 | 32.36 |
| 4 | extract-ram | candidate | candidate | 4 | 55,848,517 | 95.19 | 2,123.26 | 32.69 |
| 4 | extract-ram | 76a5ea6 | 76a5ea6 | 4 | 55,850,204 | 93.18 | 2,169.05 | 32.39 |
| 4 | test | 76a5ea6 | candidate | 4 | 55,850,204 | 68.67 | 2,943.42 | 32.58 |
| 4 | test | candidate | 76a5ea6 | 4 | 55,848,517 | 68.65 | 2,944.01 | 32.41 |
| 4 | test | candidate | candidate | 4 | 55,848,517 | 67.74 | 2,983.55 | 32.50 |
| 4 | test | 76a5ea6 | 76a5ea6 | 4 | 55,850,204 | 67.95 | 2,974.39 | 32.27 |
