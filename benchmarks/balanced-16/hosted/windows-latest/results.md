## Silesia · Balanced · win32

AMD64 Family 25 Model 17 Stepping 1, AuthenticAMD, 4 logical CPUs available.
Candidate commit: `5bf2c830668fc949066ff8b2148e96efcc3f59fb`.
Baseline commit: `03f99726b6b712634d3e8a5a44937ea14bae87e6`.

- 03f9972 · quarkfold 0.14.0 · SHA-256 `12afd6c931915b348424df71158c679e72ca8935257dd02e58436b60bedba109`
- candidate · quarkfold 0.14.0 · SHA-256 `8095ed34a077cb3edd37e80c7ae9f07b1592a6b53cb4315a12a5cf56c5c6ad5e`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 55,861,725 | 19,296.44 | 10.47 | 23.76 |
| 1 | create | 03f9972 | - | 2 | 56,038,041 | 19,301.11 | 10.47 | 24.86 |
| 1 | extract-fs | 03f9972 | candidate | 4 | 56,038,041 | 243.40 | 830.42 | 13.66 |
| 1 | extract-fs | candidate | 03f9972 | 4 | 55,861,725 | 244.02 | 828.29 | 13.71 |
| 1 | extract-fs | candidate | candidate | 4 | 55,861,725 | 242.28 | 834.24 | 13.71 |
| 1 | extract-fs | 03f9972 | 03f9972 | 4 | 56,038,041 | 252.68 | 799.92 | 13.66 |
| 1 | test | 03f9972 | candidate | 4 | 56,038,041 | 183.56 | 1,101.11 | 13.59 |
| 1 | test | candidate | 03f9972 | 4 | 55,861,725 | 188.14 | 1,074.33 | 13.65 |
| 1 | test | candidate | candidate | 4 | 55,861,725 | 182.53 | 1,107.35 | 13.59 |
| 1 | test | 03f9972 | 03f9972 | 4 | 56,038,041 | 182.71 | 1,106.22 | 13.60 |
| 4 | create | candidate | - | 2 | 55,893,575 | 7,861.21 | 25.71 | 65.87 |
| 4 | create | 03f9972 | - | 2 | 56,069,891 | 7,406.24 | 27.29 | 69.64 |
| 4 | extract-fs | 03f9972 | candidate | 4 | 56,069,891 | 123.65 | 1,634.55 | 29.90 |
| 4 | extract-fs | candidate | 03f9972 | 4 | 55,893,575 | 123.51 | 1,636.52 | 29.84 |
| 4 | extract-fs | candidate | candidate | 4 | 55,893,575 | 123.83 | 1,632.25 | 29.90 |
| 4 | extract-fs | 03f9972 | 03f9972 | 4 | 56,069,891 | 119.83 | 1,686.67 | 29.45 |
| 4 | test | 03f9972 | candidate | 4 | 56,069,891 | 89.51 | 2,257.98 | 29.21 |
| 4 | test | candidate | 03f9972 | 4 | 55,893,575 | 89.34 | 2,262.30 | 29.48 |
| 4 | test | candidate | candidate | 4 | 55,893,575 | 88.32 | 2,288.60 | 29.25 |
| 4 | test | 03f9972 | 03f9972 | 4 | 56,069,891 | 95.28 | 2,121.26 | 29.61 |
