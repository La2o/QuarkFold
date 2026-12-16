#!/usr/bin/env bash
# Native x86-64 Linux research build. Use only on locally generated benchmark data.
set -euo pipefail
root=$(cd -- "$(dirname -- "$0")/../.." && pwd)
work="$root/artifacts/v7text"
src="$work/libbsc"
out="$work/native"
build="$work/build-linux"
sha=6542faafd0c235975e77e219c77f8227f770fe91
mkdir -p "$out" "$build"
if [[ ! -e "$src" ]]; then
    git init --quiet "$src"
    git -C "$src" fetch --no-tags --depth=1 https://github.com/IlyaGrebnov/libbsc.git "$sha"
    git -C "$src" checkout --quiet --detach "$sha"
fi
head=$(git -C "$src" rev-parse HEAD)
status=$(git -c core.autocrlf=input -C "$src" status --porcelain --ignored)
if [[ "$head" != "$sha" || -n "$status" ]]; then
    echo 'Use an unmodified checkout of the pinned libbsc revision.' >&2
    exit 1
fi
# These are the pinned CMake target's CPU translation units. No OpenMP or CUDA.
cd "$src/libbsc"
export TMPDIR="$build"
flags=(-O3 -fPIC -march=native)
gcc -std=c99 "${flags[@]}" -c bwt/libsais/libsais.c -o "$build/libsais.o"
objects=("$build/libsais.o")
for unit in adler32/adler32 bwt/bwt coder/coder coder/qlfc/qlfc coder/qlfc/qlfc_model \
    filters/detectors filters/preprocessing libbsc/libbsc lzp/lzp platform/platform st/st; do
    obj="$build/${unit##*/}.o"
    g++ -std=c++17 "${flags[@]}" -c "$unit.cpp" -o "$obj"
    objects+=("$obj")
done
archive=$(mktemp -d "$build/pack.XXXXXXXX")
ar rcs "$archive/libbsc.a" "${objects[@]}"
mv -f "$archive/libbsc.a" "$out/libbsc.a"
rmdir "$archive"
cp "$src/LICENSE" "$out/libbsc-LICENSE.txt"
cp "$src/AUTHORS" "$out/libbsc-AUTHORS.txt"
cp bwt/libsais/LICENSE "$out/libsais-LICENSE.txt"
sha256sum "$out/libbsc.a"
