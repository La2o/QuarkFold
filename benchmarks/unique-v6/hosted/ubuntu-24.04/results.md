## Silesia · Balanced · linux

AMD EPYC 9V45 96-Core Processor, 4 logical CPUs available.
Candidate commit: `282a419e4e95949059e6404ad688b6983ff5c91f`.
Baseline commit: `f19dd20f9e347895f4c214f94da446da3faafa7b`.

- f19dd20 · quarkfold 0.14.0 · SHA-256 `ac35797ca8d33c7935e37d1ae63b6d5ab8ef0eddcd6760bdf76f4dc9608f1ae2`
- candidate · quarkfold 0.14.0 · SHA-256 `cf7f2a3aed829bcfedf92905c712d25bcfab20d486a314be1b4d399acf009079`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 55,818,350 | 14,163.79 | 14.27 | 30.38 |
| 1 | create | f19dd20 | - | 2 | 55,861,721 | 14,435.77 | 14.00 | 31.26 |
| 1 | extract-fs | f19dd20 | candidate | 4 | 55,861,721 | 157.31 | 1,284.87 | 14.61 |
| 1 | extract-fs | candidate | f19dd20 | 4 | 55,818,350 | 155.58 | 1,299.10 | 14.97 |
| 1 | extract-fs | candidate | candidate | 4 | 55,818,350 | 155.94 | 1,296.11 | 14.50 |
| 1 | extract-fs | f19dd20 | f19dd20 | 4 | 55,861,721 | 156.93 | 1,287.97 | 14.82 |
| 1 | extract-ram | f19dd20 | candidate | 4 | 55,861,721 | 181.05 | 1,116.36 | 14.64 |
| 1 | extract-ram | candidate | f19dd20 | 4 | 55,818,350 | 178.07 | 1,135.03 | 14.94 |
| 1 | extract-ram | candidate | candidate | 4 | 55,818,350 | 179.09 | 1,128.59 | 14.59 |
| 1 | extract-ram | f19dd20 | f19dd20 | 4 | 55,861,721 | 180.50 | 1,119.75 | 14.84 |
| 1 | test | f19dd20 | candidate | 4 | 55,861,721 | 116.81 | 1,730.36 | 14.58 |
| 1 | test | candidate | f19dd20 | 4 | 55,818,350 | 115.66 | 1,747.56 | 14.77 |
| 1 | test | candidate | candidate | 4 | 55,818,350 | 114.01 | 1,772.76 | 14.46 |
| 1 | test | f19dd20 | f19dd20 | 4 | 55,861,721 | 115.37 | 1,751.97 | 14.68 |
| 4 | create | candidate | - | 2 | 55,850,200 | 5,187.42 | 38.96 | 70.40 |
| 4 | create | f19dd20 | - | 2 | 55,893,571 | 5,211.45 | 38.78 | 70.79 |
| 4 | extract-fs | f19dd20 | candidate | 4 | 55,893,571 | 75.15 | 2,689.56 | 32.33 |
| 4 | extract-fs | candidate | f19dd20 | 4 | 55,850,200 | 76.00 | 2,659.40 | 32.46 |
| 4 | extract-fs | candidate | candidate | 4 | 55,850,200 | 72.59 | 2,784.56 | 32.50 |
| 4 | extract-fs | f19dd20 | f19dd20 | 4 | 55,893,571 | 75.43 | 2,679.49 | 32.38 |
| 4 | extract-ram | f19dd20 | candidate | 4 | 55,893,571 | 88.71 | 2,278.55 | 32.55 |
| 4 | extract-ram | candidate | f19dd20 | 4 | 55,850,200 | 89.64 | 2,254.70 | 32.47 |
| 4 | extract-ram | candidate | candidate | 4 | 55,850,200 | 86.64 | 2,332.89 | 32.48 |
| 4 | extract-ram | f19dd20 | f19dd20 | 4 | 55,893,571 | 88.49 | 2,284.21 | 32.49 |
| 4 | test | f19dd20 | candidate | 4 | 55,893,571 | 53.14 | 3,803.62 | 32.12 |
| 4 | test | candidate | f19dd20 | 4 | 55,850,200 | 53.86 | 3,752.97 | 32.16 |
| 4 | test | candidate | candidate | 4 | 55,850,200 | 53.10 | 3,806.18 | 32.50 |
| 4 | test | f19dd20 | f19dd20 | 4 | 55,893,571 | 53.51 | 3,776.95 | 32.24 |
