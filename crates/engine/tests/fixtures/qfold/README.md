# QFold reader compatibility

The v1–v5 archives came from historical QuarkFold Windows x64 builds. The matching writers and the 0.3.0 release CLI both tested and extracted those files. The v6 fixture came from the Windows x64 0.5.0 candidate and requires the new reader. All paths and contents matched the synthetic input. Keep these archives fixed so future reader tests remain independent of writer changes.

| Fixture | Writer | Additional create flag | What the sample covers |
|---|---|---|---|
| v1.qfold | [6bd4e9d](https://github.com/La2o/QuarkFold/tree/6bd4e9d) | None | Original framing and multiple blocks |
| v2.qfold | [f6b5d24](https://github.com/La2o/QuarkFold/tree/f6b5d24) | None | Delta16 transform in the first block |
| v3.qfold | [4dd8c20](https://github.com/La2o/QuarkFold/tree/4dd8c20) | `--deduplicate` | Whole-file reference |
| v4.qfold | [333f67f](https://github.com/La2o/QuarkFold/tree/333f67f) | `--deep-deduplicate` | Partial reference with appended bytes |
| v5.qfold | [a4d231e](https://github.com/La2o/QuarkFold/tree/a4d231e) | `--indexed` | Indexed restore with references |
| v6.qfold | 0.5.0 candidate | None | Indexed v6 header, matching and selective restore |

Each writer ran `create --threads 1` on the default Balanced preset with four input files in the order below. Each file had modification time 1577836800 seconds after the Unix epoch. TAR metadata can vary by host.

1. `base.bin` contains the bytes 0 through 255 repeated 1,024 times. The v2 case instead contains two runs of integers 0 through 65,535 as little-endian unsigned 16-bit words.
2. `copy.bin` has the exact bytes of `base.bin`.
3. `edited.bin` contains `base.bin` followed by the six ASCII bytes `append`.
4. `zero` is empty.

From the repository root run `cargo test --locked --release -p quarkfold-engine --test reliability`. The [tests](../../reliability.rs) also check randomized trees, rejected malformed archives.

`../recovery/v1.qfr` holds the recovery records of `v6.qfold`, written by the 0.15.1 CLI with `recovery v6.qfold v1.qfr`. The [recovery tests](../../recovery_v2.rs) repair a damaged copy with it.
