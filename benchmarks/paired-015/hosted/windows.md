## Silesia · Balanced · win32

AMD64 Family 26 Model 2 Stepping 1, AuthenticAMD, 4 logical CPUs available.
Candidate commit: `f5434505f919c7b17c29a01b568a78f3a7d97e51`.

- 0.14.0 · quarkfold 0.14.0 · SHA-256 `f2696d7bb2c91ea4d3ea730ddf444ebca1d681fdd0f21b343f6643be27b3221e`
- candidate · quarkfold 0.14.0 · SHA-256 `d2436154a76ac050338f54fdcfc803055c6b7bd2be2eed59df892c8184a12eb5`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 56,038,041 | 17,150.18 | 11.79 | 24.88 |
| 1 | create | 0.14.0 | - | 2 | 56,379,574 | 17,555.50 | 11.51 | 24.98 |
| 1 | extract-fs | 0.14.0 | candidate | 4 | 56,379,574 | 218.16 | 926.46 | 12.75 |
| 1 | extract-fs | candidate | 0.14.0 | 4 | 56,038,041 | 221.07 | 914.29 | 13.72 |
| 1 | extract-fs | candidate | candidate | 4 | 56,038,041 | 217.94 | 927.41 | 13.72 |
| 1 | extract-fs | 0.14.0 | 0.14.0 | 4 | 56,379,574 | 212.81 | 949.77 | 12.86 |
| 1 | test | 0.14.0 | candidate | 4 | 56,379,574 | 155.53 | 1,299.53 | 12.71 |
| 1 | test | candidate | 0.14.0 | 4 | 56,038,041 | 143.09 | 1,412.52 | 13.60 |
| 1 | test | candidate | candidate | 4 | 56,038,041 | 146.85 | 1,376.35 | 13.59 |
| 1 | test | 0.14.0 | 0.14.0 | 4 | 56,379,574 | 148.94 | 1,357.06 | 12.70 |
| 4 | create | candidate | - | 2 | 56,069,891 | 6,909.58 | 29.25 | 69.61 |
| 4 | create | 0.14.0 | - | 2 | 56,411,424 | 7,126.53 | 28.36 | 69.54 |
| 4 | extract-fs | 0.14.0 | candidate | 4 | 56,411,424 | 107.47 | 1,880.63 | 29.89 |
| 4 | extract-fs | candidate | 0.14.0 | 4 | 56,069,891 | 106.86 | 1,891.49 | 29.88 |
| 4 | extract-fs | candidate | candidate | 4 | 56,069,891 | 107.44 | 1,881.28 | 29.87 |
| 4 | extract-fs | 0.14.0 | 0.14.0 | 4 | 56,411,424 | 106.53 | 1,897.34 | 29.86 |
| 4 | test | 0.14.0 | candidate | 4 | 56,411,424 | 69.79 | 2,896.04 | 29.18 |
| 4 | test | candidate | 0.14.0 | 4 | 56,069,891 | 68.38 | 2,955.80 | 29.25 |
| 4 | test | candidate | candidate | 4 | 56,069,891 | 68.26 | 2,960.98 | 29.41 |
| 4 | test | 0.14.0 | 0.14.0 | 4 | 56,411,424 | 68.94 | 2,931.78 | 29.28 |
