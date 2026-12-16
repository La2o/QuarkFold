#!/usr/bin/env bash
# Package the extracted Linux release directory, including its attribution files.
set -euo pipefail
release=$(realpath "${1:?Pass the extracted QuarkFold directory}")
dest=$(realpath -m "${2:-QuarkFold-x86_64.AppImage}")
root=$(cd "$(dirname "$0")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
runtime=${APPIMAGE_RUNTIME:-"$tmp/runtime"}
if [[ -z "${APPIMAGE_RUNTIME:-}" ]]; then
    curl -fsSL --proto '=https' --proto-redir '=https' \
        https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$runtime"
fi
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $runtime" | sha256sum -c -
app=$tmp/AppDir
mkdir -p "$app/usr/bin" "$app/usr/share/"{applications,doc/quarkfold,icons/hicolor/256x256/apps}
for bin in quarkfold quarkfold-desktop; do
    LC_ALL=C readelf -h "$release/$bin" | grep -q 'X86-64'
    required=$(readelf --version-info "$release/$bin" | grep -oE 'GLIBC_[0-9.]+' | sort -V | tail -1)
    if [[ $(printf '%s\n' "$required" GLIBC_2.39 | sort -V | tail -1) != GLIBC_2.39 ]]; then
        echo "$bin requires $required. Rebuild on Ubuntu 24.04 or earlier." >&2
        exit 1
    fi
    install -m755 "$release/$bin" "$app/usr/bin/"
done
install -m644 "$release"/{LICENSE.md,AUTHORS.md,CLA.md,COMMERCIAL.md,RELINK.md,CAB-NOTICES.txt,THIRD-PARTY-NOTICES.txt} "$app/usr/share/doc/quarkfold/"
install -m644 "$root/packaging/linux/RUNTIME-LICENSE.txt" "$app/usr/share/doc/quarkfold/"
install -m644 "$root/assets/quarkfold.png" "$app/quarkfold.png"
ln -s quarkfold.png "$app/.DirIcon"
cp "$app/quarkfold.png" "$app/usr/share/icons/hicolor/256x256/apps/"
cat > "$app/quarkfold.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=QuarkFold
Comment=Create, test and extract archives
Exec=quarkfold-desktop %f
Icon=quarkfold
Terminal=false
Categories=Utility;Archiving;
EOF
desktop-file-validate "$app/quarkfold.desktop"
cp "$app/quarkfold.desktop" "$app/usr/share/applications/"
cat > "$app/AppRun" <<'EOF'
#!/bin/sh
set -eu
bin="$(dirname "$(readlink -f "$0")")/usr/bin"
case "${1-}" in
    --cli) shift; exec "$bin/quarkfold" "$@" ;;
    *) exec "$bin/quarkfold-desktop" "$@" ;;
esac
EOF
chmod +x "$app/AppRun"
mksquashfs "$app" "$tmp/fs" -noappend -all-root -comp zstd -no-progress -processors 2
cat "$runtime" "$tmp/fs" > "$tmp/image"
install -m755 "$tmp/image" "$dest"
sha256sum "$dest"
