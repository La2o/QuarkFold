# Linux AppImage

Download [QuarkFold-x86_64.AppImage](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-x86_64.AppImage) and compare its SHA-256 with the release manifest. The image bundles the desktop and command-line programs for x86-64 Linux. We test on Ubuntu 24.04 with glibc 2.39. The desktop still needs system libraries for a graphical session and OpenGL.

```sh
chmod +x QuarkFold-x86_64.AppImage
./QuarkFold-x86_64.AppImage
./QuarkFold-x86_64.AppImage --cli --version
./QuarkFold-x86_64.AppImage --cli test backup.qfold
```

If FUSE mounting is unavailable, run `APPIMAGE_EXTRACT_AND_RUN=1 ./QuarkFold-x86_64.AppImage`. The runtime extracts a temporary copy on each launch. The [Linux tarball](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Linux-x64.tar.gz) is also available.

## Rebuild

Use an x86-64 Linux host with Bash, curl, binutils, desktop-file-utils and squashfs-tools. Start with the matching release tarball and checkout, working from the repository root.

```sh
tar xzf QuarkFold-Linux-x64.tar.gz
bash packaging/linux/build-appimage.sh QuarkFold
```

To package a local build, first run `cargo build --release --workspace --locked` and copy both executables from `target/release` into the extracted directory. Keep the licensing and attribution files. The script validates the desktop entry and rejects binaries requiring glibc newer than 2.39.

The [AppImage runtime](https://github.com/AppImage/type2-runtime/tree/fedfad51acc2860b2916a1eef32ba4a500ff31ef) is pinned by SHA-256. For offline builds, set `APPIMAGE_RUNTIME` to the matching x86-64 runtime file. If upstream replaces its continuous build, check the new runtime and its [license](RUNTIME-LICENSE.txt) before changing the pinned digest.
