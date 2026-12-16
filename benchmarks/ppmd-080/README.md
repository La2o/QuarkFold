# One-frame PPMd decoding

The [profile](../../crates/engine/examples/ppmd_profile.rs) separates decoder setup, decoding with final validation, and release. It uses the first 4 MiB of Silesia XML and **all seven** source TARs that Small encoded in one PPMd frame in the [0.7.0 controls](../full-070/README.md#single-streams-and-thread-counts). The [report](report.py) checks each input against the earlier size and SHA-256 identity.

## Local results

[Raw trials](trials.csv) · Windows x64 · Ryzen 7 9800X3D · Rust 1.100.1 · release profile · one thread. The local build used a separate Cargo manifest containing the same example, release settings and four direct dependencies. The dependency versions and checksums matched the workspace lockfile.

**All 168 restores matched byte for byte**, including 24 warmups. The strict decode call and final checks accounted for 99.11% to 99.40% of current time. XML took 56.01 ms versus 57.04 ms previously. Across inputs, the median reduction in total time was 2.3% versus Prior. Treat small differences on one PC as provisional.

| Input | Prior total ms | Current total ms | Setup µs | Decode ms | Release µs | Decode share | Reset total ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| xml | 57.04 | 56.01 | 16.4 | 55.69 | 317.8 | 99.40% | 54.11 |
| objc2-0.6.5 | 41.76 | 40.60 | 16.4 | 40.26 | 303.4 | 99.21% | 38.55 |
| objc2-core-foundation-0.3.2 | 26.38 | 25.38 | 15.2 | 25.16 | 201.7 | 99.15% | 23.95 |
| objc2-foundation-0.2.2 | 38.25 | 36.26 | 18.2 | 35.92 | 313.5 | 99.11% | 35.31 |
| rustls-0.23.49 | 55.71 | 54.33 | 16.0 | 53.92 | 378.4 | 99.27% | 52.29 |
| syn-3.0.10 | 44.70 | 43.77 | 16.2 | 43.45 | 305.3 | 99.26% | 42.17 |
| wgpu-core-27.0.3 | 46.59 | 45.69 | 15.8 | 45.32 | 338.1 | 99.24% | 43.35 |
| zip-9.9.0 | 40.19 | 39.48 | 16.6 | 39.16 | 299.6 | 99.20% | 37.15 |

Reset reduced median steady-state total time by 2.6% to 5.9% across these inputs. The savings exceed the setup and release times alone. Reusing already touched memory may also affect the decode phase. A fresh single-frame job pays the initial setup cost either way. A longer multi-frame test with peak memory tracking and a second host is still needed before changing the reader.

## Method

Each input is encoded once in memory with the reference PPMd7 encoder, order 8, a 16 MiB model and no end marker. Each of three paths reads exactly the same raw payload.

- **Prior** uses `ppmd-rust` 1.6.0 with the [prior reader's](https://github.com/La2o/QuarkFold/blob/cdf88531989b063e944dc57d79d1dfc7c7690ee9/crates/engine/src/qf/dense.rs) exact read, zero range code and no trailing input.
- **Current** follows [Small](../../crates/engine/src/qf/dense.rs) with `ppmd-turbo` 0.2.3. Each stream gets a fresh decoder. Finish mode requires the range coder to terminate correctly. The status, consumed bytes and produced bytes must match.
- **Reset** restarts the same model on each stream using a previously allocated arena. It enforces the same checks as Current. This measures steady-state reuse and excludes the initial allocation and final release. Keeping that arena resident costs memory across jobs. The shipping decoder still uses fresh models.

One warmup and six timed runs per path and input rotate the starting position, giving each path two turns in each position. The single-threaded test checks every output byte after timing, including warmups. It excludes file I/O, container parsing, archive checksums and output allocation. Setup ends immediately before the decode call. Any deferred memory initialization is charged to that call. Release includes dropping a fresh reader. Each column is a separate median, with decode share computed per run.

For end-to-end comparisons against solid 7z, see the earlier [XML](../full-070/RESULTS.md#single-frames-repeat) and [package](../full-070/RESULTS.md#separate-packages-repeat-with-one-requested-thread) results. Their process startup and disk writes make those times unsuitable for direct comparison with the in-memory profile.

## Reproduce

Use Python 3.11 or newer, the [Silesia corpus](../../BENCHMARKS.md) in `artifacts/silesia`, a populated Cargo registry cache and a new output directory. In PowerShell 7 from the project root, use the following commands. Change the registry cache path if Cargo uses a custom home directory.

```powershell
$cache = if ($env:CARGO_HOME) { "$env:CARGO_HOME/registry/cache" } else { "$HOME/.cargo/registry/cache" }
python -B benchmarks/compact-070/packages.py $cache artifacts/profile-sources
cargo build --release --locked -j 1 -p quarkfold-engine --example ppmd_profile
./target/release/examples/ppmd_profile artifacts/silesia/xml artifacts/profile-sources/bundle > artifacts/profile.csv
python -B benchmarks/ppmd-080/report.py artifacts/profile.csv
```
