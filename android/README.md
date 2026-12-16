# QuarkFold for Android • preview

[Get the preview APK and checksums](https://github.com/La2o/QuarkFold/releases/latest) · [Desktop guide](../docs/desktop/README.md) · [QFold v6](../QFOLD-V6.md)

This preview targets Android 8.0 or newer on ARM64 and x86-64. It uses the desktop Rust archive engine through JNI. The Android interface uses the system document picker and requests no broad storage or network permissions. Cloud document providers can transfer files themselves.

The GitHub preview APK uses a dedicated signing key. The SHA-256 fingerprint of its signing certificate is `432e9d7a278151427480b0357d839b2a0d40b3a2864c8cb2deb9245136959685`.

## Try a round trip

1. Select **QFold v6**, **ZIP** or **7Z** and tap **Choose files**. Pick one or more files with distinct names. Keep the matching file extension when saving.
2. QuarkFold tests the temporary archive before copying it to the destination. Tap **Browse archives** and reopen the saved copy.
3. Tap **Test archive**, then **Extract to folder**. Choose a writable directory and allow access. Look for a new subfolder named after the archive.
4. Compare the restored files with the originals. Keep the originals until you have checked the saved copy.

## Preview limits

- Creation accepts individual files. Folder selection for creation, password prompts, selective extraction and background jobs are unavailable. Keep the app open until each operation finishes.
- The list shows the first 200 entries and shortens very long names on screen. Extraction processes the entire archive. Use trusted files and check that the destination provider supports the names in your archive.
- The app stages input and output in its private cache. Leave room for the archive and its uncompressed contents, plus the exported copy if it uses the same device storage. An interruption can leave partial files at the destination or temporary files in the cache.
- The engine requests two threads and a 64 MiB working memory target. Total app memory can exceed that target.

## Build on Linux x86-64 or WSL

Install a stable Rust toolchain with Rust 2024 edition support, Python 3, JDK 17, Android SDK Platform 35, SDK Build Tools 35.0.0 and NDK r28c. Set `ANDROID_HOME` to the SDK directory and `ANDROID_NDK_HOME` to the NDK directory containing `toolchains/`. Run these commands from the repository root.

```bash
rustup target add aarch64-linux-android x86_64-linux-android
cargo fmt --manifest-path android/native/Cargo.toml --check
cargo clippy --manifest-path android/native/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path android/native/Cargo.toml --locked
bash android/build.sh
```

The host test checks QFold v6, ZIP and 7z creation, listing, integrity testing, byte-exact extraction and rejection of truncated archives. Test the document picker and file export separately on Android.

The build writes `android/target/QuarkFold-Android-preview.apk` and verifies its signature. Local builds use a development key under `~/.android/`. Published previews use a separate signing key. Use a separate emulator for development builds to avoid a signing conflict with an installed preview. For release builds the script expects absolute paths in `QF_ANDROID_KEY`, `QF_ANDROID_PASS_FILE` and `QF_NOTICES`. Keep signing material outside the repository.
