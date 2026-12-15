# Windows D3D11 sparse-page benchmark

A synthetic byte-preserving zero-page compactor for host-resident data. No user files are read. This lab has no archive reader, file integration, ZIP, Zstandard or QFold codec. It cannot predict the performance of any of those formats.

[Recorded timings](gpu.csv) include machine-specific measurements for comparison. Use a separate output file when repeating the benchmark.

## Recorded result

Nine warm rounds per method on a GeForce RTX 4090 and Ryzen 7 9800X3D using 128 MiB buffers. Median elapsed times include upload, compute and readback for GPU runs. Initial device and shader setup took 303.05 ms separately. All checks passed.

| Input | CPU ms | GPU ms |
| --- | ---: | ---: |
| Sparse | ✅ 3.938 | 17.332 |
| Mixed | ✅ 6.341 | 24.118 |
| Dense | ✅ 5.253 | 32.902 |
| All zeros | ✅ 2.689 | 14.733 |

The single-threaded CPU path was faster in each case. Keep this stage on CPU. The result is specific to sparse-page compaction on this hardware. To check the recorded medians run `python -B summary.py gpu.csv`.

## Run in PowerShell from this folder

Wait for unrelated benchmarks to finish. The build uses the installed Visual Studio 2022 x64 toolchain, Windows SDK and system D3D compiler. Keep `compact.hlsl` beside the executable and run with this folder as the current directory.

```powershell
.\build.cmd
if ($LASTEXITCODE) { throw 'Compilation failed' }
.\gpu_probe.exe 16 3 --cpu-only > cpu.csv 2> cpu.txt
if ($LASTEXITCODE) { throw 'CPU smoke test failed' }
python -B summary.py cpu.csv
.\gpu_probe.exe 128 9 > rerun.csv 2> rerun.txt
if ($LASTEXITCODE) { Get-Content rerun.txt; throw 'Probe failed' }
Get-Content rerun.txt
python -B summary.py rerun.csv
```

Use PowerShell 7.4+ for native CSV redirection. The size is MiB (multiples of 16 from 16 to 512), followed by an odd number of measured passes from 3 to 15. Use 128 or 256 MiB to reduce cache effects. There are four preallocated host buffers per dataset, plus GPU buffers, so 512 MiB can consume more than 2 GiB of host RAM. The default is 128 MiB, five passes.

## Read the results

- The fixtures have approximately 90%, 50%, 0% and 100% zero pages. Most occupied 4 KiB pages contain pseudorandom data. Roughly 1 in 16 has only the last word set. These are controlled examples.
- The CPU checks each page, emits a bitmap and copies contiguous occupied runs. It is a single-threaded baseline. The GPU uses three compute dispatches per 16 MiB chunk for classification, prefix sums and compaction. Every GPU sample includes host upload, device work, synchronization and readback of the bitmap and occupied payload. The frame contains a signature, the original length, and a 512-byte bitmap and occupied pages per chunk. CPU and GPU frames must match byte for byte.
- The first GPU sample includes hardware selection, resource creation and runtime HLSL compilation. OS and driver caches may already be warm. The same device and allocations are reused afterwards. Each warm result is a median of rotated passes. Setup, input generation, verification and independent calibration do not contribute to warm timings. A real first-use decision also incurs startup and calibration costs. See `rerun.txt`.
- Auto samples 256 stratified pages on each measured encode. If all sampled pages are occupied, it stores the whole input with an eight-byte header. Otherwise it chooses a route based on separate 16 MiB calibration fixtures at 50% and 90% target sparsity. GPU routing requires at least a 10% median advantage in the selected sparsity band. Samples can miss sparse pages. There is no per-file speed guarantee.
- Missing or unsupported hardware falls back to CPU. GPU initialization or execution errors are logged. Wrong bytes or shader source problems fail the test. The decoder reconstructs and compares every complete buffer after timing. A synthetic win on warm buffers would still need validation on diverse real datasets before integration.
