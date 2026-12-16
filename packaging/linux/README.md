# Linux AppImage

Download [QuarkFold-x86_64.AppImage](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-x86_64.AppImage) and compare its SHA-256 with the release manifest. The image bundles the desktop and command-line programs for x86-64 Linux. We test on Ubuntu 24.04 with glibc 2.39. The desktop still needs system libraries for a graphical session and OpenGL.

```sh
chmod +x QuarkFold-x86_64.AppImage
./QuarkFold-x86_64.AppImage
./QuarkFold-x86_64.AppImage --cli --version
./QuarkFold-x86_64.AppImage --cli test backup.qfold
```

If FUSE mounting is unavailable, run `APPIMAGE_EXTRACT_AND_RUN=1 ./QuarkFold-x86_64.AppImage`. The runtime extracts a temporary copy on each launch. The [Linux tarball](https://github.com/La2o/QuarkFold/releases/latest/download/QuarkFold-Linux-x64.tar.gz) is also available.

## Large files and storage failures

We checked the [0.8.0 release](https://github.com/La2o/QuarkFold/releases/tag/v0.8.0) against its manifest. The AppImage SHA-256 was `11e01a804f4fe57e11e8a8063cec6709ac0022c4d956b4b43f2b43ce9c993733`. We ran the CLI with the extraction fallback in an isolated [Debian 13.8 slim userspace](https://github.com/debuerreotype/docker-debian-artifacts/tree/865e49bb5782df1fa4b4c4d8d474e3583b67bfda/trixie/slim) on x86-64, glibc 2.41. This chroot used a private mount namespace and the Ubuntu host's WSL 2 kernel. Native Debian boot, FUSE and desktop graphics remain untested on Debian.

| QFold v6 Balanced, two threads, 64 MiB worker target | Result |
| --- | --- |
| 4,097 MiB random file | 4,296,015,872 source bytes, 4,296,033,513 archive bytes. Integrity test passed and `cmp` verified every restored byte. |
| Create with insufficient space | A 5 MiB input exceeded the available space on an 8 MiB tmpfs with 4 MiB reserved. The CLI reported `ENOSPC`, exited 1 and left no archive or staging files. Freeing the reservation allowed creation and testing at the same path. |
| Extract with insufficient space | The CLI reported `ENOSPC`, exited 1 and left no partial directory. After freeing space, a retry restored the file byte for byte. An unrelated file survived both failures unchanged. |

To repeat the [storage check](smoke-storage.sh), put the executable AppImage and its `SHA256SUMS.txt` in the same directory. Run these commands from the repository root on Linux with Bash, GNU coreutils, `cmp` and unprivileged user namespaces enabled. The temporary filesystem exists only inside the new mount namespace. Only the disposable tmpfs runs out of space.

```bash
release=/path/to/release
unshare --map-root-user --mount bash -s -- "$release" <<'EOF'
set -eu
limit=$(mktemp -d)
trap 'umount "$limit" && rmdir "$limit"' EXIT
mount -t tmpfs -o size=8M tmpfs "$limit"
bash packaging/linux/smoke-storage.sh "$1" "$limit"
EOF
```

Append `--large` to the `bash packaging/linux/smoke-storage.sh` line to include the 4,097 MiB test. Allow at least 14 GiB free in `TMPDIR` (default `/tmp`) and on the host backing any virtual disk. Random input means exact archive sizes can vary.

## Rebuild

Use an x86-64 Linux host with Bash, curl, binutils, desktop-file-utils and squashfs-tools. Start with the matching release tarball and checkout, working from the repository root.

```sh
tar xzf QuarkFold-Linux-x64.tar.gz
bash packaging/linux/build-appimage.sh QuarkFold
```

To package a local build, first run `cargo build --release --workspace --locked` and copy both executables from `target/release` into the extracted directory. Keep the licensing and attribution files. The script validates the desktop entry and rejects binaries requiring glibc newer than 2.39.

The [AppImage runtime](https://github.com/AppImage/type2-runtime/tree/fedfad51acc2860b2916a1eef32ba4a500ff31ef) is pinned by SHA-256. For offline builds, set `APPIMAGE_RUNTIME` to the matching x86-64 runtime file. If upstream replaces its continuous build, check the new runtime and its [license](RUNTIME-LICENSE.txt) before changing the pinned digest.
