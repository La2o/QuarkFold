#!/usr/bin/env bash
# Run against a trusted release and a disposable 8 MiB tmpfs. See README.md.
set -euo pipefail
export LC_ALL=C APPIMAGE_EXTRACT_AND_RUN=1
if [[ $# -lt 2 || $# -gt 3 || ($# -eq 3 && $3 != --large) ]]; then
    echo "Usage: bash $0 RELEASE_DIR EMPTY_8_MIB_TMPFS [--large]" >&2
    exit 2
fi
release=$(realpath "$1")
limit=$(realpath "$2")
image=$release/QuarkFold-x86_64.AppImage
(
    cd "$release"
    grep -E '^[[:xdigit:]]{64} [ *]QuarkFold-x86_64\.AppImage$' SHA256SUMS.txt | sha256sum -c -
)
read -r type size count <<< "$(stat -f -c '%T %S %b' "$limit")"
if [[ $type != tmpfs ]] || (( size * count != 8388608 )) || [[ -n $(find "$limit" -mindepth 1 -print -quit) ]]; then
    echo 'Use a dedicated, empty 8 MiB tmpfs.' >&2
    exit 2
fi
work=$(mktemp -d "$(realpath "${TMPDIR:-/tmp}")/quarkfold.XXXXXXXX")
trial=
cleanup() {
    rm -rf -- "$work"
    if [[ -n $trial ]]; then rm -rf -- "$trial"; fi
}
trap cleanup EXIT
trial=$(mktemp -d "$limit/qfold.XXXXXXXX")
cd "$work"
"$image" --cli --version
qf() { "$image" --cli "$@" --threads 2 --memory-mib 64; }

# Force a write failure while leaving unrelated data beside the destination.
printf 'keep\n' > sentinel
cp sentinel "$trial/"
dd if=/dev/urandom of=sample bs=1M count=5 status=none
expect_full() {
    dd if=/dev/zero of="$trial/filler" bs=1M count=4 status=none
    local code=0
    qf "$@" >error.log 2>&1 || code=$?
    cat error.log
    [[ $code == 1 ]] && grep -Fq 'No space left on device' error.log || {
        echo "Expected $1 to fail with ENOSPC and exit 1, got $code" >&2
        exit 1
    }
    cmp sentinel "$trial/sentinel"
    [[ $(find "$trial" -mindepth 1 -printf '%f\n' | sort) == $'filler\nsentinel' ]] || {
        echo "Unexpected contents after $1 failure" >&2
        exit 1
    }
    rm "$trial/filler"
}
expect_full create "$trial/sample.qfold" sample
qf create "$trial/sample.qfold" sample
qf test "$trial/sample.qfold"
mv "$trial/sample.qfold" sample.qfold
expect_full extract sample.qfold "$trial/restore"
qf extract sample.qfold "$trial/restore"
cmp sample "$trial/restore/sample"
cmp sentinel "$trial/sentinel"
echo 'Verified creation and extraction retries after ENOSPC.'

if [[ ${3:-} == --large ]]; then
    if (( $(df -B1 --output=avail . | tail -1) < 14 * 1024**3 )); then
        echo 'The large test requires at least 14 GiB free in TMPDIR.' >&2
        exit 2
    fi
    dd if=/dev/urandom of=large bs=1M count=4097 status=none
    qf create large.qfold large
    (( $(stat -c %s large.qfold) > 4294967296 ))
    qf test large.qfold
    qf extract large.qfold restored
    cmp large restored/large
    echo 'Verified a file and archive over 4 GiB.'
fi
