# Contributing to QuarkFold

[La2o](AUTHORS.md) created QuarkFold and the QFold archive format. You can help by testing archives, improving documentation, sharing measurements or submitting code.

**Found a security issue?** [Report it privately](https://github.com/La2o/QuarkFold/security/advisories/new). Keep sensitive files, passwords and personal paths out of public reports.

For coding assistants, [AGENTS.md](AGENTS.md) summarizes compatibility, safety and benchmark checks. See the [parser mutation tests](fuzz/README.md) for replay instructions.

## Before your first pull request

**You keep your rights and receive credit. La2o can sell licenses containing your changes and keep all fees and royalties. Contributions are unpaid.** Read the [community license](LICENSE.md) and [contributor agreement](CLA.md) first. Bug reports, suggestions, questions and benchmark results alone do not require signing.

1. Open the [signing issue](https://github.com/La2o/QuarkFold/issues?q=is%3Aissue+in%3Atitle+%22QuarkFold+CLA+1.0%22+author%3ALa2o) created by La2o and read the linked version. Only sign if you agree and have authority. Contact the owner privately first if your employer or anyone else owns the work.
2. Post the exact acceptance line from that issue as a new public comment from your account. Leave the comment unedited. Never post legal documents or personal data. The check uses your GitHub account ID. Each contributor signs once per version.
3. Use a GitHub-linked commit email. Each author should submit their own commits. Disclose other contributors, third-party code and restrictions in the pull request. The check flags unlinked authors, co-author trailers and large submissions for review. If you sign after opening the pull request, ask the maintainer to rerun the check.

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

Use a [public corpus](BENCHMARKS.md#public-data) or describe a workload others can reproduce. Keep the inputs identical across runs and include settings where other tools do better. The [full procedure](BENCHMARKS.md#reproduce) measures creation, testing, extraction and memory.

For a quick test of **repeated content**, generate the [synthetic project snapshots](BENCHMARKS.md#project-versions) once. These snapshots favor matching across files.

```sh
cargo build --release --locked -p quarkfold
python scripts/project_versions.py target/project-versions
cargo run --release --locked -p quarkfold -- bench --preset balanced target/project-versions
```

Use `python3` if needed. Repeat the comparison on the same machine with the same inputs and settings. [Share the results](https://github.com/La2o/QuarkFold/issues/new?template=benchmark.yml) including sizes, timings, verification results and any regressions.

### Track archive regressions

The [performance workflow](.github/workflows/performance.yml) builds the same pinned 0.3.0 source and the candidate on Linux and macOS. It alternates five settings on Silesia and five synthetic fixtures. Each configuration occupies each position once. Every extracted file must match. A first-pass compatibility check opens new archives with the release reader and old archives with the new reader. Compare medians within a single runner. A slowdown exceeding both 20% and 5 ms or growth exceeding both 1% and 4 KiB produces a warning for investigation. These are review thresholds, not statistical tests. The separate v6 lab tracks byte streams with an independent Zstandard control. Download the workflow CSV artifacts to see individual runs.

To reproduce on your machine use a stable 0.3.0 CLI and a current build. Supply any additional public folders after the two executable names.

```sh
python scripts/v5_regression.py /path/to/v0.3.0/quarkfold target/release/quarkfold artifacts/canterbury artifacts/silesia > paired.csv
```

## Open a pull request

Commit one focused change, push your branch to your fork and open a pull request against `La2o/QuarkFold` on `main`. Link the issue if there is one. Describe how you tested the change and any checks you could not run. For archive changes, include a regression test and describe compatibility with existing archives.

Preserve [existing credits](AUTHORS.md) and identify the source and license of any third-party material you propose to add.

## Maintainer checklist

Before merging, check the actual authors, the source of the code and any employer or third-party permissions. The Contributor consent check matches public accounts and agreement text. It cannot verify who owns a change. Obtain separate signed authorization before merging where authority is uncertain. Keep sensitive evidence private.

After a successful check, save the consent artifact with the exact agreement and review record before GitHub artifacts expire. Confirm the recorded head matches the revision being merged. Recheck after changes, retain author credits when squashing and respect requests for anonymous project credit.
