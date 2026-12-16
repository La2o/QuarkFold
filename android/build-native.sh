#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
bin="${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin"
for spec in "aarch64-linux-android arm64-v8a" "x86_64-linux-android x86_64"; do
    read -r target abi <<< "$spec"
    clang="$bin/${target}26-clang"
    key=${target//-/_}
    export "CC_$key=$clang" "AR_$key=$bin/llvm-ar" "CARGO_TARGET_${key^^}_LINKER=$clang"
    export "CARGO_TARGET_${key^^}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"
    cargo build --manifest-path native/Cargo.toml --locked --release --target "$target"
    mkdir -p "target/lib/$abi"
    "$bin/llvm-strip" -o "target/lib/$abi/libquarkfold_android.so" "${CARGO_TARGET_DIR:-native/target}/$target/release/libquarkfold_android.so"
done
