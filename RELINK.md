# CAB library source and relinking

QuarkFold 0.8.0 uses ms-cabinet 0.1.5 and ms-compress 0.2.1 for Cabinet archives. The LZX and Quantum implementations include LGPL 2.1 code. The [third-party terms](CAB-NOTICES.txt) and the permissions in [LICENSE.md](LICENSE.md) apply. You can modify the linked work for your own use and reverse engineer it to debug those modifications.

Download [the matching application and CAB library sources](https://github.com/La2o/QuarkFold/releases/download/v0.8.0/QuarkFold-0.8.0-relink-source.zip) beside the binaries on the release page. The ZIP includes the application source, the exact Cargo lock files, build scripts, and the two unmodified CAB library crates with their notices. Other dependencies are fetched by Cargo. No purchase or account is required.

1. Extract the ZIP. Open a terminal at the project root and install the [build tools](CONTRIBUTING.md#build-and-test).
2. Edit the library in `relink/ms-compress-0.2.1`. To use those local sources, append this section to the root `Cargo.toml`.

   ```toml
   [patch.crates-io]
   ms-compress = { path = "relink/ms-compress-0.2.1" }
   ms-cabinet = { path = "relink/ms-cabinet-0.1.5" }
   ```

3. Run `cargo tree -i ms-compress` and confirm the local paths. Cargo updates the lock file for the two local dependencies.
4. Run `cargo test --release --locked -p quarkfold-engine --test cabinet`, then `cargo build --release --locked --workspace`. The CLI and desktop app in `target/release` are linked with your local library. Run the executables directly. To rebuild the Windows packages, run `./packaging/windows/build.ps1 -SkipBuild` in PowerShell with Visual Studio C++ and Windows SDK tools available.

The separate Zarr source project has its own Cargo workspace. For a local rebuild, apply the same patch to `zarr/Cargo.toml` using paths beginning with `../relink/`, run `cargo tree --manifest-path zarr/Cargo.toml -i ms-compress` and follow the [plugin build instructions](zarr/README.md).

For the [Android preview](android/README.md), add the same patch section to `android/native/Cargo.toml` with paths starting at `../../relink/`. Run `cargo tree --manifest-path android/native/Cargo.toml -i ms-compress` to confirm the local paths and update its separate lock file, then `bash android/build.sh`. The default build uses your local signing key. For Linux, substitute both rebuilt binaries in the extracted package before [creating the AppImage](packaging/linux/README.md).
