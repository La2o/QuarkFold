## Silesia · Balanced · linux

Intel(R) Xeon(R) 6973P-C, 4 logical CPUs available.
Candidate commit: `5bf2c830668fc949066ff8b2148e96efcc3f59fb`.
Baseline commit: `03f99726b6b712634d3e8a5a44937ea14bae87e6`.

- 03f9972 · quarkfold 0.14.0 · SHA-256 `2ede4723dea2ff8e017615c14f002de52861cc3ac934b385b11d00b5fa924ebe`
- candidate · quarkfold 0.14.0 · SHA-256 `f49cc9cbe32b3b6b05b7a37e054d319cbea52a04d27d90c8c0f72b171a9a9f30`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 55,861,726 | 18,704.58 | 10.81 | 31.37 |
| 1 | create | 03f9972 | - | 2 | 56,038,042 | 18,116.52 | 11.16 | 31.36 |
| 1 | extract-fs | 03f9972 | candidate | 4 | 56,038,042 | 191.60 | 1,054.90 | 14.82 |
| 1 | extract-fs | candidate | 03f9972 | 4 | 55,861,726 | 190.58 | 1,060.54 | 14.69 |
| 1 | extract-fs | candidate | candidate | 4 | 55,861,726 | 190.79 | 1,059.40 | 14.82 |
| 1 | extract-fs | 03f9972 | 03f9972 | 4 | 56,038,042 | 190.51 | 1,060.95 | 14.67 |
| 1 | extract-ram | 03f9972 | candidate | 4 | 56,038,042 | 200.85 | 1,006.34 | 14.79 |
| 1 | extract-ram | candidate | 03f9972 | 4 | 55,861,726 | 200.13 | 1,009.96 | 14.72 |
| 1 | extract-ram | candidate | candidate | 4 | 55,861,726 | 198.82 | 1,016.62 | 14.79 |
| 1 | extract-ram | 03f9972 | 03f9972 | 4 | 56,038,042 | 200.51 | 1,008.04 | 14.63 |
| 1 | test | 03f9972 | candidate | 4 | 56,038,042 | 144.61 | 1,397.72 | 14.71 |
| 1 | test | candidate | 03f9972 | 4 | 55,861,726 | 144.07 | 1,402.89 | 14.70 |
| 1 | test | candidate | candidate | 4 | 55,861,726 | 144.97 | 1,394.26 | 14.71 |
| 1 | test | 03f9972 | 03f9972 | 4 | 56,038,042 | 144.28 | 1,400.86 | 14.58 |
| 4 | create | candidate | - | 2 | 55,893,576 | 6,740.33 | 29.99 | 71.69 |
| 4 | create | 03f9972 | - | 2 | 56,069,892 | 6,658.77 | 30.35 | 77.79 |
| 4 | extract-fs | 03f9972 | candidate | 4 | 56,069,892 | 93.30 | 2,166.43 | 32.41 |
| 4 | extract-fs | candidate | 03f9972 | 4 | 55,893,576 | 93.06 | 2,171.88 | 32.59 |
| 4 | extract-fs | candidate | candidate | 4 | 55,893,576 | 93.65 | 2,158.27 | 32.41 |
| 4 | extract-fs | 03f9972 | 03f9972 | 4 | 56,069,892 | 91.26 | 2,214.86 | 32.40 |
| 4 | extract-ram | 03f9972 | candidate | 4 | 56,069,892 | 94.21 | 2,145.31 | 32.40 |
| 4 | extract-ram | candidate | 03f9972 | 4 | 55,893,576 | 91.33 | 2,212.97 | 32.50 |
| 4 | extract-ram | candidate | candidate | 4 | 55,893,576 | 91.57 | 2,207.27 | 32.39 |
| 4 | extract-ram | 03f9972 | 03f9972 | 4 | 56,069,892 | 91.69 | 2,204.39 | 32.53 |
| 4 | test | 03f9972 | candidate | 4 | 56,069,892 | 66.34 | 3,046.70 | 32.27 |
| 4 | test | candidate | 03f9972 | 4 | 55,893,576 | 65.59 | 3,081.52 | 32.29 |
| 4 | test | candidate | candidate | 4 | 55,893,576 | 64.96 | 3,111.46 | 32.25 |
| 4 | test | 03f9972 | 03f9972 | 4 | 56,069,892 | 66.02 | 3,061.38 | 32.24 |
