#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
sdk="${ANDROID_HOME:?}"
tools="$sdk/build-tools/35.0.0"
jar="$sdk/platforms/android-35/android.jar"
if [[ "${1:-}" != --package-only ]]; then bash build-native.sh; fi
for abi in arm64-v8a x86_64; do test -s target/lib/$abi/libquarkfold_android.so; done
mkdir -p target
out=$(mktemp -d "$PWD/target/apk.XXXXXX")
trap 'rm -rf -- "$out"' EXIT
mkdir -p "$out"/{classes,dex,res/drawable-nodpi,assets}
cp ../assets/quarkfold.png "$out/res/drawable-nodpi/"
cp ../{LICENSE.md,AUTHORS.md,CLA.md,COMMERCIAL.md,RELINK.md,CAB-NOTICES.txt} "$out/assets/"
if [[ -n "${QF_NOTICES:-}" ]]; then cp "$QF_NOTICES" "$out/assets/THIRD-PARTY-NOTICES.txt"; fi
"$tools/aapt2" compile --dir "$out/res" -o "$out/res.zip"
"$tools/aapt2" link -I "$jar" -A "$out/assets" --manifest AndroidManifest.xml -o "$out/base.apk" "$out/res.zip"
javac --release 8 -encoding UTF-8 -cp "$jar" -d "$out/classes" src/*.java
"$tools/d8" --lib "$jar" --min-api 26 --output "$out/dex" "$out"/classes/io/github/la2o/quarkfold/*.class
python3 - "$out" <<'PY'
import sys,zipfile
from pathlib import Path
p=Path(sys.argv[1])
with zipfile.ZipFile(p/'base.apk','a',compression=zipfile.ZIP_DEFLATED) as z:
    z.write(p/'dex/classes.dex','classes.dex')
    for abi in ('arm64-v8a','x86_64'):
        lib=Path('target/lib')/abi/'libquarkfold_android.so'
        z.write(lib,lib.relative_to('target').as_posix())
PY
"$tools/zipalign" -f 4 "$out/base.apk" "$out/aligned.apk"
if [[ -n "${QF_ANDROID_KEY:-}" ]]; then
    : "${QF_ANDROID_PASS_FILE:?}" "${QF_NOTICES:?}"
    key=$QF_ANDROID_KEY
    password="file:$QF_ANDROID_PASS_FILE"
else
    key="${HOME}/.android/quarkfold-local-debug.p12"
    password=pass:android
    mkdir -p "$HOME/.android"
    if [[ ! -f "$key" ]]; then
        (umask 077; keytool -genkeypair -alias local -storepass android -keystore "$key" -storetype PKCS12 -keyalg RSA -keysize 3072 -validity 3650 -dname "CN=QuarkFold Local Development")
    fi
fi
apk=target/QuarkFold-Android-preview.apk
"$tools/apksigner" sign --ks "$key" --ks-pass "$password" --out "$apk" "$out/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
echo "$apk"
