## Silesia · Balanced · linux

AMD EPYC 9V74 80-Core Processor, 4 logical CPUs available.
Candidate commit: `f5434505f919c7b17c29a01b568a78f3a7d97e51`.

- 0.14.0 · quarkfold 0.14.0 · SHA-256 `eb112bbe82ead6f1c9bcc17026d2377c1ef452d7cd7e3faa914db223c638a0ea`
- candidate · quarkfold 0.14.0 · SHA-256 `b9080f23d5546185484ecf52e11f3e42a533290e1d4f2dc37ec2081dad7f26a1`

Medians exclude round zero. All full restores matched byte for byte. Test verifies without writing files. FS uses the runner filesystem with normal caching. RAM uses Linux tmpfs for restored output only.

| CPUs | Operation | Writer | Reader | Runs | Archive bytes | ms | MiB/s | Peak MiB |
|---:|---|---|---|---:|---:|---:|---:|---:|
| 1 | create | candidate | - | 2 | 56,038,044 | 19,466.69 | 10.38 | 31.55 |
| 1 | create | 0.14.0 | - | 2 | 56,379,577 | 19,372.68 | 10.43 | 30.96 |
| 1 | extract-fs | 0.14.0 | candidate | 4 | 56,379,577 | 196.28 | 1,029.78 | 14.97 |
| 1 | extract-fs | candidate | 0.14.0 | 4 | 56,038,044 | 194.68 | 1,038.20 | 14.25 |
| 1 | extract-fs | candidate | candidate | 4 | 56,038,044 | 197.28 | 1,024.55 | 15.11 |
| 1 | extract-fs | 0.14.0 | 0.14.0 | 4 | 56,379,577 | 198.03 | 1,020.65 | 14.37 |
| 1 | extract-ram | 0.14.0 | candidate | 4 | 56,379,577 | 235.15 | 859.54 | 15.07 |
| 1 | extract-ram | candidate | 0.14.0 | 4 | 56,038,044 | 233.79 | 864.53 | 14.25 |
| 1 | extract-ram | candidate | candidate | 4 | 56,038,044 | 230.96 | 875.14 | 15.10 |
| 1 | extract-ram | 0.14.0 | 0.14.0 | 4 | 56,379,577 | 232.54 | 869.19 | 14.27 |
| 1 | test | 0.14.0 | candidate | 4 | 56,379,577 | 156.54 | 1,291.17 | 14.88 |
| 1 | test | candidate | 0.14.0 | 4 | 56,038,044 | 158.20 | 1,277.66 | 14.02 |
| 1 | test | candidate | candidate | 4 | 56,038,044 | 157.90 | 1,280.08 | 14.98 |
| 1 | test | 0.14.0 | 0.14.0 | 4 | 56,379,577 | 156.58 | 1,290.88 | 14.20 |
| 4 | create | candidate | - | 2 | 56,069,894 | 9,010.82 | 22.43 | 74.83 |
| 4 | create | 0.14.0 | - | 2 | 56,411,427 | 8,292.38 | 24.37 | 75.28 |
| 4 | extract-fs | 0.14.0 | candidate | 4 | 56,411,427 | 111.51 | 1,812.50 | 32.79 |
| 4 | extract-fs | candidate | 0.14.0 | 4 | 56,069,894 | 109.09 | 1,852.73 | 32.03 |
| 4 | extract-fs | candidate | candidate | 4 | 56,069,894 | 111.31 | 1,815.83 | 32.73 |
| 4 | extract-fs | 0.14.0 | 0.14.0 | 4 | 56,411,427 | 110.87 | 1,823.06 | 32.16 |
| 4 | extract-ram | 0.14.0 | candidate | 4 | 56,411,427 | 132.25 | 1,528.38 | 32.76 |
| 4 | extract-ram | candidate | 0.14.0 | 4 | 56,069,894 | 129.83 | 1,556.82 | 32.16 |
| 4 | extract-ram | candidate | candidate | 4 | 56,069,894 | 135.83 | 1,488.03 | 32.93 |
| 4 | extract-ram | 0.14.0 | 0.14.0 | 4 | 56,411,427 | 131.10 | 1,541.72 | 32.25 |
| 4 | test | 0.14.0 | candidate | 4 | 56,411,427 | 85.37 | 2,367.67 | 32.51 |
| 4 | test | candidate | 0.14.0 | 4 | 56,069,894 | 83.92 | 2,408.53 | 31.98 |
| 4 | test | candidate | candidate | 4 | 56,069,894 | 82.61 | 2,446.68 | 32.62 |
| 4 | test | 0.14.0 | 0.14.0 | 4 | 56,411,427 | 83.43 | 2,422.77 | 32.08 |
