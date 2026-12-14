# Contributing to QuarkFold

[La2o](AUTHORS.md) created QuarkFold and the QFold archive format. You can help by testing archives, improving documentation, sharing measurements or submitting code.

**Found a security issue?** [Report it privately](https://github.com/La2o/QuarkFold/security/advisories/new). Keep sensitive files, passwords and personal paths out of public reports.

## Pick a starting point

| If you want to… | Try this |
| --- | --- |
| Test the app | Follow [Try it](README.md#try-it) on your OS and [report a problem](https://github.com/La2o/QuarkFold/issues/new?template=bug.yml) with a small, synthetic example. |
| Improve the docs | Check a [command-line example](README.md#command-line) against `--help` and fix any gaps. |
| Write a test | Add a case to [engine tests](crates/engine/tests) that checks a round trip with Unicode names and empty directories. Compare extracted bytes with the originals. |
| Suggest a format | Check [supported formats](README.md#formats) and [request a feature](https://github.com/La2o/QuarkFold/issues/new?template=feature.yml). Say whether you need listing, testing, extraction or creation. |

Search [existing issues](https://github.com/La2o/QuarkFold/issues) before starting. Ask for help in [Q&A](https://github.com/La2o/QuarkFold/discussions/categories/q-a) or discuss larger changes in [Ideas](https://github.com/La2o/QuarkFold/discussions/categories/ideas), especially changes to the [QFold format](QFOLD.md).

## Build and test

[Fork QuarkFold](https://github.com/La2o/QuarkFold/fork), clone your fork and open a terminal in its root. Install [stable Rust with rustup](https://rustup.rs/) and a C compiler for Zstandard.

- **Windows** — Install Visual Studio Build Tools with Desktop development with C++ and the Windows SDK.
- **macOS** — Install Command Line Tools with `xcode-select --install`.
- **Ubuntu** — Run `sudo apt-get update` and `sudo apt-get install build-essential libxkbcommon-dev libwayland-dev libgl1-mesa-dev libx11-dev libxcb1-dev pkg-config`.

```sh
git switch -c my-change
rustup component add rustfmt clippy
cargo test --release --locked -p quarkfold-engine --test workflows
cargo run --release --locked -p quarkfold -- formats
cargo run --release --locked -p quarkfold-desktop
```

The [engine](crates/engine) handles archives for the [CLI](crates/cli) and [desktop app](crates/app). For code changes, run the same checks as [CI](.github/workflows/ci.yml).

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked --release
cargo build --workspace --locked --release
```

## Share a benchmark

Build the CLI, then use Python 3 to generate the [project versions dataset](BENCHMARKS.md#project-versions) once. Reuse it for every run.

```sh
cargo build --release --locked -p quarkfold
python scripts/project_versions.py target/project-versions
cargo run --release --locked -p quarkfold -- bench --preset balanced target/project-versions
```

Use `python3` if needed. Repeat the comparison on the same machine with the same inputs and settings. [Share the results](https://github.com/La2o/QuarkFold/issues/new?template=benchmark.yml) including sizes, timings, verification results and any regressions.

## Open a pull request

Commit one focused change, push your branch to your fork and open a pull request against `La2o/QuarkFold` on `main`. Link the issue if there is one. Describe how you tested the change and any checks you could not run. For archive changes, include a regression test and describe compatibility with existing archives.

QuarkFold has no general project license. This guide does not grant additional rights. Preserve [existing credits](AUTHORS.md) and identify the source and license of any third-party material you propose to add.
