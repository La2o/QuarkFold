## Silesia · Balanced · win32

AMD64 Family 25 Model 1 Stepping 1, AuthenticAMD, 4 logical CPUs available.
Candidate commit: `282a419e4e95949059e6404ad688b6983ff5c91f`.
Baseline commit: `f19dd20f9e347895f4c214f94da446da3faafa7b`.

- f19dd20 · quarkfold 0.14.0 · SHA-256 `d4187b8542893dd42d1e63c94e9f3e374cb6dfe2b1d242e1117869fd04b470b7`
- candidate · quarkfold 0.14.0 · SHA-256 `2581c5664681e00236be45e4c04d502f87f95773622605537165f0c9a7312ac7`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 55,818,354 | 24,468.81 | 8.26 | 22.78 |
| 1 | create | f19dd20 | - | 2 | 55,861,725 | 25,711.35 | 7.86 | 23.70 |
| 1 | extract-fs | f19dd20 | candidate | 4 | 55,861,725 | 325.81 | 620.36 | 13.65 |
| 1 | extract-fs | candidate | f19dd20 | 4 | 55,818,354 | 322.06 | 627.58 | 13.71 |
| 1 | extract-fs | candidate | candidate | 4 | 55,818,354 | 333.37 | 606.30 | 13.72 |
| 1 | extract-fs | f19dd20 | f19dd20 | 4 | 55,861,725 | 338.50 | 597.11 | 13.67 |
| 1 | test | f19dd20 | candidate | 4 | 55,861,725 | 248.63 | 812.94 | 13.58 |
| 1 | test | candidate | f19dd20 | 4 | 55,818,354 | 255.75 | 790.29 | 13.63 |
| 1 | test | candidate | candidate | 4 | 55,818,354 | 254.97 | 792.73 | 13.58 |
| 1 | test | f19dd20 | f19dd20 | 4 | 55,861,725 | 244.71 | 825.95 | 13.59 |
| 4 | create | candidate | - | 2 | 55,850,204 | 9,079.16 | 22.26 | 65.15 |
| 4 | create | f19dd20 | - | 2 | 55,893,575 | 9,457.16 | 21.37 | 66.01 |
| 4 | extract-fs | f19dd20 | candidate | 4 | 55,893,575 | 133.24 | 1,516.98 | 29.76 |
| 4 | extract-fs | candidate | f19dd20 | 4 | 55,850,204 | 143.96 | 1,403.96 | 29.90 |
| 4 | extract-fs | candidate | candidate | 4 | 55,850,204 | 132.78 | 1,522.26 | 29.84 |
| 4 | extract-fs | f19dd20 | f19dd20 | 4 | 55,893,575 | 143.05 | 1,412.90 | 29.70 |
| 4 | test | f19dd20 | candidate | 4 | 55,893,575 | 107.42 | 1,881.53 | 29.50 |
| 4 | test | candidate | f19dd20 | 4 | 55,850,204 | 112.09 | 1,803.12 | 29.38 |
| 4 | test | candidate | candidate | 4 | 55,850,204 | 109.09 | 1,852.81 | 29.22 |
| 4 | test | f19dd20 | f19dd20 | 4 | 55,893,575 | 108.40 | 1,864.65 | 29.57 |
