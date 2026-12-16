# Building the optional libbsc benchmark

Use these scripts for local v7 tests with trusted data. Keep the native decoder isolated from incoming archives. Before any release integration, review malformed frame handling and memory bounds independently, and test on CPUs without the development machine's vector extensions.

Both scripts fetch [libbsc 3.4.1 at revision 6542faa](https://github.com/IlyaGrebnov/libbsc/tree/6542faafd0c235975e77e219c77f8227f770fe91) into the ignored directory `artifacts/v7text/libbsc` and check its revision and working tree before compiling. They build a CPU-only static library without CUDA or OpenMP. Each script prints the resulting library's SHA-256. Native CPU features and compiler versions can change the binary and timings. Record them with results.

Run either command from the QuarkFold repository root.

## Windows x64

Install Git, CMake 3.24 or newer, Visual Studio 2022 Build Tools with MSVC for x64 and a Windows SDK.

```powershell
.\benchmarks\v7-bsc\build-bsc.ps1
```

Upstream's CMake Release target uses native instruction detection and the DLL runtime (`/MD`). Link `artifacts/v7text/native/libbsc.lib` and the Windows SDK library `advapi32.lib` with the MSVC toolchain. On the development machine CMake selected AVX-512. Rebuild locally when moving to another CPU.

## Linux x86-64 and WSL

Install Bash, Git, GCC, G++, binutils and coreutils. On Ubuntu the `git` and `build-essential` packages cover the typical missing tools.

```bash
bash benchmarks/v7-bsc/build-bsc.sh
```

The script compiles the pinned CPU source list with C99, C++17 and `-O3 -fPIC -march=native`. Link `artifacts/v7text/native/libbsc.a` followed by `-lstdc++`.

## Third-party notices

The [bounded Rust decoder](../../crates/engine/examples/v7_research/qlfc.rs) and the [native range decoder patch](replacement/range.patch) adapt the pinned libbsc fast QLFC implementation. The [license](licenses/libbsc-LICENSE.txt) and [acknowledgments](licenses/libbsc-AUTHORS.txt) accompany these changes.

- libbsc © 2009–2026 Ilya Grebnov, [Apache License 2.0](https://github.com/IlyaGrebnov/libbsc/blob/6542faafd0c235975e77e219c77f8227f770fe91/LICENSE). See the [upstream authors and acknowledgments](https://github.com/IlyaGrebnov/libbsc/blob/6542faafd0c235975e77e219c77f8227f770fe91/AUTHORS).
- Bundled libsais © 2021–2026 Ilya Grebnov, [Apache License 2.0 with LLVM exceptions](https://github.com/IlyaGrebnov/libbsc/blob/6542faafd0c235975e77e219c77f8227f770fe91/libbsc/bwt/libsais/LICENSE).

The scripts copy `libbsc-LICENSE.txt`, `libbsc-AUTHORS.txt` and `libsais-LICENSE.txt` beside the library. Keep these files with any distributed build containing this code.
