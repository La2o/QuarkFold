# QuarkFold for Android • preview

[Get the preview APK and checksums](https://github.com/La2o/QuarkFold/releases/latest) · [Desktop guide](../docs/desktop/README.md) · [QFold v6](../QFOLD-V6.md)

This preview targets Android 8.0 or newer on ARM64 and x86-64. It uses the desktop Rust archive engine through JNI. The Android interface uses the system document picker and requests no broad storage or network permissions. Cloud document providers can transfer files themselves.

The GitHub preview APK uses a dedicated signing key. The SHA-256 fingerprint of its signing certificate is `432e9d7a278151427480b0357d839b2a0d40b3a2864c8cb2deb9245136959685`.

## Try a round trip

1. Select **QFold v6**, **ZIP** or **7Z** and tap **Choose files**. Pick one or more files with distinct names. Keep the matching file extension when saving.
2. QuarkFold tests the temporary archive before copying it to the destination. Tap **Browse archives** and reopen the saved copy.
3. Tap **Test archive**, then **Extract to folder**. Choose a writable directory and allow access. Look for a new subfolder named after the archive.
4. Compare the restored files with the originals. Keep the originals until you have checked the saved copy.

## Cancel and recover in development builds

These changes follow the published 0.8.0 preview. Build from this checkout to try them.

- Tap **Cancel** at the top of the screen while creating, listing, testing or extracting. QuarkFold checks for cancellation between copies and at engine checkpoints. A slow document provider or a busy codec can take time to stop.
- Each save suggests a timestamped name so a previous attempt is less likely to cause a collision. Keep the extension at the end of the name. Some providers append a number after the extension when a name already exists.
- If Android stops the process, reopen QuarkFold. The app clears abandoned job folders in its private cache. It leaves documents and folders at the destination alone. Check for a partial or empty result and restart the job with a new destination. Jobs cannot resume partway through.
- QuarkFold checks the reported size of each input, rechecks free space while copying and sets the extraction limit from available cache space. These checks allow 16 MiB of headroom. This space is not reserved by Android. Archive creation, filesystem overhead, other apps or provider quotas can still exhaust storage. If a job stops, free up space before retrying.

## Preview limits

- Creation accepts individual files. Folder selection for creation, password prompts, selective extraction and background jobs are unavailable. Keep the app open until each operation finishes.
- The list shows the first 200 entries and shortens very long names on screen. Extraction processes the entire archive. Use trusted files and check that the destination provider supports the names in your archive.
- The app stages input and output in its private cache. Leave room for the archive and its uncompressed contents, plus the exported copy if it uses the same device storage. The 0.8.0 release can also leave temporary cache files after interruption.
- The engine requests two threads and a 64 MiB working memory target. Total app memory can exceed that target.

## Build on Linux x86-64 or WSL

Install a stable Rust toolchain with Rust 2024 edition support, Python 3, JDK 17, Android SDK Platform 35, SDK Build Tools 35.0.0 and NDK r28c. Set `ANDROID_HOME` to the SDK directory and `ANDROID_NDK_HOME` to the NDK directory containing `toolchains/`. Run these commands from the repository root.

```bash
rustup target add aarch64-linux-android x86_64-linux-android
cargo fmt --manifest-path android/native/Cargo.toml --check
cargo clippy --manifest-path android/native/Cargo.toml --locked --all-targets -- -D warnings
bash android/test-host.sh
bash android/build.sh
```

The host tests need Rust and a JDK. They cover QFold v6, ZIP and 7z creation, listing, integrity testing, byte-exact extraction, truncated archives and over-budget restores. The JVM test uses the real JNI library to cancel compression and check that a late cancellation leaves the next job alone. It also simulates storage exhaustion and verifies cleanup with unrelated files and symbolic links.

The build writes `android/target/QuarkFold-Android-preview.apk` and verifies its signature. Local builds use a development key under `~/.android/`. Published previews use a separate signing key. Use a separate emulator for development builds to avoid a signing conflict with an installed preview. For release builds the script expects absolute paths in `QF_ANDROID_KEY`, `QF_ANDROID_PASS_FILE` and `QF_NOTICES`. Keep signing material outside the repository.

## Device checks

Use disposable files and a dedicated emulator or test phone. Keep a separate copy of each source and its SHA-256.

1. Try each round trip above. Cancel a large job while copying, then retry. Confirm the originals still match and a new job succeeds.
2. Select a document whose reported size exceeds available app storage. Expect a low-storage message. Try extracting an archive whose uncompressed size exceeds the remaining budget. Check that the app stops before exporting.
3. Stop the app from Android settings while it is staging a large file. Reopen it and check the cleanup message and available space. Repeat during export and inspect the destination for a partial result. Verify that unrelated documents are intact.

### Android 15 emulator results

On 16 December 2026 the x86-64 development build passed three checks on a fresh emulator.

| Check | Result |
| --- | --- |
| Cancel 7z creation during compression of 192 MiB of random data | The job stopped. The provider kept an empty destination. This prompted the timestamped default name for retries. |
| Force-stop a second active job and reopen QuarkFold | The abandoned private cache directory was gone after restart. |
| Select an 8 GiB sparse file with about 5.3 GiB free | The app rejected the oversized input before copying it. |

After the naming change, retries with timestamped names worked. Desktop QuarkFold 0.8.0 restored the 192 MiB input from the Android QFold v6 archive byte for byte. Standalone 7-Zip 26.06 restored a separate 20-byte file from a timestamped Android 7z archive.

The sparse-file check covers the size preflight. Actual disk exhaustion during export, provider-specific interruptions and physical ARM64 tests remain open.
