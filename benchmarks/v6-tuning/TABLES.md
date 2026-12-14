# QFold v6 measurements

[Method and reproduction](README.md) · [Balanced CSV](balanced.csv) · [Size CSV](size.csv)

✅ marks the smallest archive or the lowest median within each comparison. Timing and memory gaps below 1% of the runner-up receive no check. A check does not imply statistical significance.

## Small preset against solid 7z and RAR

Three measured runs per method. Times include file I/O and process startup. Peak working sets are in MiB.

| Input | Method | Archive bytes | Create ms | Extract ms | Create MiB | Extract MiB |
|---|---|---:|---:|---:|---:|---:|
| Canterbury | QFold v6 Small | ✅ 416,848 | 389.56 | 55.17 | ✅ 40.9 | 54.2 |
|  | 7-Zip 7z -mx9 | 483,668 | 226.75 | ✅ 26.58 | 46.0 | ✅ 10.5 |
|  | RAR -m5 -s | 503,739 | ✅ 77.55 | 44.83 | 158.9 | 24.3 |
| Calgary | QFold v6 Small | ✅ 758,125 | 426.09 | 102.68 | ✅ 40.6 | 56.1 |
|  | 7-Zip 7z -mx9 | 853,151 | 243.23 | ✅ 34.39 | 49.8 | ✅ 11.3 |
|  | RAR -m5 -s | 924,612 | ✅ 92.38 | 48.92 | 158.8 | 25.1 |
| Large Corpus | QFold v6 Small | ✅ 2,327,179 | 1,537.90 | 218.55 | ✅ 102.4 | 63.9 |
|  | 7-Zip 7z -mx9 | 2,556,415 | 1,554.29 | 59.88 | 141.7 | ✅ 20.5 |
|  | RAR -m5 -s | 2,788,156 | ✅ 204.10 | ✅ 54.67 | 339.0 | 34.8 |
| Silesia | QFold v6 Small | ✅ 46,085,463 | 19,165.25 | 1,988.29 | ✅ 162.9 | 73.4 |
|  | 7-Zip 7z -mx9 | 48,688,206 | 28,082.32 | 1,095.91 | 2088.9 | 255.9 |
|  | RAR -m5 -s | 53,119,113 | ✅ 3,372.54 | ✅ 364.65 | 584.6 | ✅ 56.4 |

## Balanced on identical archives

Previous means commit 5870bc5. Each row compares medians from six passes. Negative percentages mean a decrease. The last column counts pairs where the new build took less time.

### Extraction

| Input | Previous ms | New ms | Time change | Previous MiB | New MiB | Memory change | Faster pairs |
|---|---:|---:|---:|---:|---:|---:|---:|
| Canterbury | 9.98 | ✅ 9.80 | -1.8% | ✅ 9.4 | 9.7 | +3.8% | 4/6 |
| Large Corpus | 10.80 | ✅ 10.57 | -2.1% | ✅ 19.4 | 19.7 | +1.6% | 6/6 |
| Silesia | 75.07 | ✅ 64.47 | -14.1% | 52.4 | ✅ 49.6 | -5.4% | 5/6 |
| Rust compiler DLL | 70.19 | ✅ 59.52 | -15.2% | 48.3 | ✅ 44.1 | -8.8% | 5/6 |
| Chrome DLL | 109.53 | ✅ 91.57 | -16.4% | 74.1 | ✅ 63.5 | -14.4% | 6/6 |
| enwik9 | 302.64 | ✅ 248.31 | -18.0% | 57.0 | ✅ 38.9 | -31.7% | 6/6 |
| Synthetic versions | 24.76 | ✅ 23.40 | -5.5% | 32.1 | 32.2 | +0.3% | 5/6 |
| Synthetic shifted files | ✅ 13.68 | 13.97 | +2.1% | ✅ 7.7 | 7.9 | +1.4% | 1/6 |

### Creation

| Input | Previous ms | New ms | Time change | Previous MiB | New MiB | Memory change | Faster pairs |
|---|---:|---:|---:|---:|---:|---:|---:|
| Canterbury | ✅ 11.50 | 11.64 | +1.2% | ✅ 30.0 | 30.4 | +1.4% | 2/6 |
| Large Corpus | 17.92 | ✅ 17.58 | -1.9% | 30.8 | 31.0 | +0.5% | 5/6 |
| Silesia | ✅ 93.88 | 101.99 | +8.6% | 102.5 | ✅ 84.3 | -17.7% | 1/6 |
| Rust compiler DLL | ✅ 86.47 | 89.29 | +3.3% | 98.5 | ✅ 77.8 | -21.0% | 1/6 |
| Chrome DLL | ✅ 137.84 | 140.28 | +1.8% | 101.2 | 101.7 | +0.5% | 2/6 |
| enwik9 | 426.34 | ✅ 392.94 | -7.8% | 87.1 | 87.5 | +0.5% | 5/6 |
| Synthetic versions | 23.81 | ✅ 23.55 | -1.1% | 63.1 | 63.3 | +0.3% | 5/6 |
| Synthetic shifted files | ✅ 11.35 | 11.60 | +2.2% | 11.3 | 11.4 | +0.8% | 1/6 |
