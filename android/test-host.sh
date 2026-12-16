#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
cargo test --manifest-path native/Cargo.toml --locked
cargo build --manifest-path native/Cargo.toml --locked
mkdir -p target
out=$(mktemp -d "$PWD/target/test.XXXXXX")
trap 'rm -rf -- "$out"' EXIT
javac --release 8 -encoding UTF-8 -d "$out" src/JobStorage.java tests/MainActivity.java
java -Xcheck:jni -Djava.library.path="${CARGO_TARGET_DIR:-native/target}/debug" \
    -cp "$out" io.github.la2o.quarkfold.MainActivity "$out"
