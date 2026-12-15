# Small extraction and memory use

[All measured comparisons](RESULTS.md) · [Scheduler experiment](SCHEDULING.md) · [Candidate source](https://github.com/La2o/QuarkFold/commit/c7d680d453be486e0f34df25ea227f5b156df343) · [Windows runner](https://github.com/La2o/QuarkFold/actions/runs/49575068888)

The candidate estimates how much work each PPMd frame needs. On compact archives it uses three simultaneous models if those workers can finish the estimated work within the time of the longest task. Otherwise it retains the previous limit. Each model costs 16 MiB. The change leaves the archive layout, output order and integrity checks intact.

## What changed

- **Canterbury** used 58.21 MiB at automatic settings, down from 90.50 MiB in 0.6.0. Comparing just the new scheduling decision with the [previous development reader](RESULTS.md#local-comparison-with-the-earlier-development-reader) showed a further drop from 74.38 to 58.19 MiB. Calgary stayed near 75 MiB in that comparison.
- **At a 64 MiB target**, Canterbury took 43.34 ms to restore vs 53.32 ms in 0.6.0. Calgary took 67.55 vs 73.31 ms. Both needed about 1–2 MiB more peak memory. 7-Zip restored these inputs faster and used less memory.
- **Immediately after creation**, the eleven [full collection comparisons](RESULTS.md#local-immediate-restores-on-whole-collections) had matching archive sizes across both builds. Canterbury Small took 47.59 ms vs 47.52 ms. Calgary Small took 72.34 ms vs 74.42 ms. The earlier slowdown on these two inputs did not repeat consistently.
- **Across compact collections**, the twelve samples cover all Silesia files. The four with eight PPMd frames are Dickens, OSDB, Reymont and Webster. They illustrate the largest memory tradeoff. On the local PC automatic peak working set fell from about 120 to 72 MiB on each. Immediate restores took 0.5–10.3% longer on these four. Differences on existing archives were smaller. Five collections had no PPMd frames and show no comparable memory benefit.
- **On the [first hosted run](RESULTS.md#hosted-windows)**, both readers used about 72 MiB on those four inputs. Immediate times ranged from 8.8% faster to 7.3% slower. In the [repeat](RESULTS.md#hosted-windows-repeat), the median of the four immediate peaks fell from 114.26 to 71.94 MiB. Immediate times ranged from 12.9% faster to 13.4% slower. The peak memory savings depend on how many models the old reader ran at once. All twelve compact archives had identical SHA-256 hashes locally and across both runners.
- **Compared with solid 7z level 9**, the candidate restored the full office document faster at all three settings on the local machine. The prior release did too. The candidate was faster on full Silesia only at 256 MiB locally. It lost all nine local budget comparisons on Canterbury, Calgary and Large. On hosted Windows, the candidate beat 7z on the office sample and lost on full Silesia at all three settings. The [hosted memory caveat](RESULTS.md#hosted-office-and-silesia) applies to 7z.

## Twelve additional package inputs

[Full size, extraction and memory tables](RESULTS.md#locked-dependency-archives) · [Input preparation](packages.py)

**Small saved 5.1% in total size compared with solid 7z level 9** when each TAR was stored separately (3,267,329 vs 3,442,698 bytes). It won size on eleven of twelve, but only extracted faster on one, portable-atomic. **Balanced extracted all twelve faster** and its archives totaled 4,577,336 bytes, 33.0% more than 7z. The 0.6.0 readers showed the same broad tradeoff. These size results describe existing writer choices.

Putting all twelve files into one archive gave these medians. ✅ indicates the lowest result. The independently repeated 7z control is shown for each series. Selection extracts the largest member, `naga-27.0.3.tar`. Each row refers to the full archive on disk.

| Reader | Bytes | Restore all (ms) | Selected (ms) |
| --- | ---: | ---: | ---: |
| QFold Small | ✅ 3,265,953 | 146.87 | 115.90 |
| Solid 7z level 9 alongside Small | 3,286,876 | 92.76 | 50.51 |
| QFold Balanced | 4,480,660 | ✅ 18.29 | ✅ 11.31 |
| Solid 7z level 9 alongside Balanced | 3,286,876 | 92.79 | 50.17 |

The inputs were chosen before timing. Among 56 locally cached packages in the project lockfile whose uncompressed TAR streams were 1–8 MiB, we took the twelve lowest SHA-256 checksums of the published crate files. The preparation script fixes the list and checks the original packages against [Cargo.lock](../../Cargo.lock). It removes the outer gzip wrapper and keeps each TAR intact. This is a package workload drawn from one project's dependencies. It does not represent arbitrary user folders. Each comparison rotated the three commands through all positions over twelve timed rounds after warmup. Solid 7z used level 9 for both series. These presets have different speed and size goals. The results compare restore choices on fixed archives, with no ranking of creation speed.

## Cross-platform recovery

[Exchange check](exchange.py) · [Source at ba98bc7](https://github.com/La2o/QuarkFold/commit/ba98bc7)

Windows x64 and Ubuntu 24.04 under WSL 2 each created Small and Balanced archives of the twelve-file bundle, a compressed base and a v7 patch. All four files matched their counterparts byte for byte. Each system restored the other system's full bundle, extracted only the largest member from both presets and recovered the target from the patch. The checks compared all restored files with their originals and required the streaming reader. These were correctness checks and do not count toward the timing totals.

| File | SHA-256 on both systems |
| --- | --- |
| Small | `65561ada40757c1f6f8b7d32923a2ae759b8440475ee9eb4f1b8cac29bc4dc72` |
| Balanced | `08c201916f8b91a89363833e90d94a1a8fa53c7b3d508ea36fce4d3e5f15e1cf` |
| Compressed base | `ffd0e5edebfc8f84aca792eefdcf8d6a6663869311b7c5b82e17c6f2a9dc1c39` |
| Patch | `35ce88878b489f37e3f9ef200be320d7547876e060389386dc3c141d009a0625` |

For the base and target, use the Windows CLI files from the [binary update study](../../QFOLD-V7.md#binary-updates-across-two-builds), copied as `old.bin` and `new.bin` in the shared directory. Build the CLI and the v7 example in release mode on each OS. Use the package preparation below. Run this pair with the appropriate native executables, then reverse the platforms and choose a fresh exchange folder. The exact hashes can depend on filenames and timestamps.

```sh
python -B benchmarks/compact-070/exchange.py create CLI LAB locked/bundle old.bin new.bin exchange
python -B benchmarks/compact-070/exchange.py check CLI LAB locked/bundle old.bin new.bin exchange
```

## Method

The [compact harness](../../scripts/v6_compact.py) checks the source corpus hash before running. It takes eight disjoint 256 KiB ranges per member, equally spaced from the first to the last possible starting offset, then stores them as eight files with fixed timestamps. Each collection is 2 MiB. These controlled samples exercise different frame mixes. They overlap with the full Silesia benchmark. They are not twelve independent corpora.

Each reader gets one warmup and then six measured rounds locally or four in each hosted Windows run. Reader order alternates within each comparison. **Immediate** times extraction as the next command after the same build creates a new archive. **Existing** uses one archive from the 0.6.0 writer. Both use eight requested threads. Creation uses automatic memory throughout. The 64 MiB setting applies to extraction workers, and the entire process can use additional memory. The scripts check the output paths, compare every file byte and confirm the archive SHA-256 outside the timer. The report checks archive identities across machines.

The [fixed archive comparison](../../scripts/v6_restore_compare.py) requests eight threads. QFold uses a single Small archive created with a 256 MiB writer target by the reference build. 7-Zip uses its own solid level 9 archive with unchanged settings for each row. Wall-clock timings include process startup and disk I/O. Results are warm-cache observations. No claim of statistical significance is implied by the checks. The host hardware, background load and installed archivers differ. Compare methods within a machine and run.

## Reproduce

Prepare the [public corpus folders](../../BENCHMARKS.md#reproduce), the published 0.6.0 reader and a release build of [e8d463a](https://github.com/La2o/QuarkFold/commit/e8d463a50e21a16d77fb272d437809b39b31e484). Use Python 3.12 and PowerShell 7.4 or later. Set `CARGO_HOME` to the Cargo directory containing `registry/cache` and run `cargo fetch --locked` to populate the cache. The local machine ran Windows x64 on a Ryzen 7 9800X3D with 64 GiB of RAM and 7-Zip 26.06. Adjust paths and use a new output directory.

```powershell
cargo build --workspace --release --locked
$old = 'path/to/0.6.0/quarkfold.exe'
$prior = 'path/to/e8d463a/quarkfold.exe'
$now = 'target/release/quarkfold.exe'
$seven = 'artifacts/x64/7za.exe'
$work = 'artifacts/compact-repeat'
New-Item -ItemType Directory -Path "$work/office"
Copy-Item -LiteralPath artifacts/silesia/ooffice -Destination "$work/office"
$inputs = 'artifacts/canterbury','artifacts/next/data/calgary','artifacts/next/data/large'
python -B scripts/v6_compact.py $old $now artifacts/silesia --work $work --runs 6 > "$work/local.csv"
python -B scripts/v6_restore_compare.py $old $now @inputs --seven $seven --memory 64 0 256 --runs 12 --work $work > "$work/corpora.csv"
python -B scripts/v6_restore_compare.py $prior $now artifacts/canterbury artifacts/next/data/calgary --memory 64 0 256 --runs 20 --work $work > "$work/schedule.csv"
python -B scripts/v6_candidate.py $old $now @inputs --work $work --runs 6 > "$work/immediate.csv"
python -B scripts/v6_restore_compare.py $old $now "$work/office" artifacts/silesia --seven $seven --memory 64 0 256 --runs 3 --work $work > "$work/silesia.csv"

$out = $work
$packs="$work/locked"
python -B benchmarks/compact-070/packages.py "$env:CARGO_HOME/registry/cache" $packs
if ($LASTEXITCODE) {throw 'package preparation'}
$single=Get-ChildItem $packs -Directory -Exclude bundle | Sort-Object Name | Select-Object -ExpandProperty FullName
if ($single.Count -ne 12){throw "Got $($single.Count) packages"}
python -B scripts/v6_restore_compare.py $old $now @single --seven $seven --runs 12 --work $work > "$out/packages.csv"
if ($LASTEXITCODE) {throw 'package verification'}
python -B scripts/v6_restore_compare.py $old $now "$packs/bundle" --seven $seven --runs 12 --work $work --selection > "$out/bundle.csv"
if ($LASTEXITCODE) {throw 'bundle verification'}
python -B scripts/v6_restore_compare.py $old $now @single --seven $seven --preset balanced --runs 12 --work $work > "$out/packages-balanced.csv"
if ($LASTEXITCODE) {throw 'package verification'}
python -B scripts/v6_restore_compare.py $old $now "$packs/bundle" --seven $seven --preset balanced --runs 12 --work $work --selection > "$out/bundle-balanced.csv"
if ($LASTEXITCODE) {throw 'bundle verification'}
```

Save the [hosted artifacts](https://github.com/La2o/QuarkFold/actions/runs/49575068888) `compact.csv` and `hosted.csv` as `hosted.csv` and `hosted-small.csv` respectively beside these CSVs. Save the same two files from the [second Windows job](https://github.com/La2o/QuarkFold/actions/runs/49578492946/job/152663053656) as `repeat.csv` and `repeat-small.csv`. Only the separate v7 example changed between commits. Copy [report.py](report.py) and [packages.py](packages.py) to that directory and run the report script to regenerate the tables. The integrated comparison covers 2,874 timed trials including 684 on the runners and 1,008 on the additional packages. The earlier [development trials](SCHEDULING.md), [split trials](../v6-split/README.md#individual-boundary-follow-up) and [v7 lab](../../QFOLD-V7.md#scheduled-recovery-from-a-single-base-pass) are separate.

| Local CLI | SHA-256 |
| --- | --- |
| 0.6.0 | `6a608d41a5fa42d7590f524fb8cd89f1cc68dec2f00b1d2fcddd5ebf1ad4a764` |
| e8d463a | `f1bd7aba0c506010f3ae574c23d9417ed376a8dfcf67e0d76a5344c2f42088cf` |
| c7d680d | `3e2a32f8fcbab3a7ebbc52a22c7dc33979e9bf0ef8481078ab19b68a9701b932` |
