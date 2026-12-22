#!/usr/bin/env bash
# Build dist/Severo-<version>-<arch>.AppImage.
# Needs appimagetool on PATH, or its path in APPIMAGETOOL.
set -euo pipefail

source "$(dirname "$0")/common.sh"
arch="$(uname -m)"
tool="${APPIMAGETOOL:-appimagetool}"
command -v "$tool" >/dev/null || { echo "appimagetool not found; set APPIMAGETOOL" >&2; exit 1; }

cargo build --release --manifest-path "$root/Cargo.toml"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"
install -Dsm755 "$target_dir/release/severo" "$stage/usr/bin/severo"
install -Dm644 "$root/packaging/severo.desktop" "$stage/usr/share/applications/severo.desktop"
install -Dm644 "$root/packaging/severo.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/severo.svg"
install_licenses "$stage/usr/share/doc/severo"
cp "$root/packaging/severo.desktop" "$root/packaging/severo.svg" "$stage/"
ln -s severo.svg "$stage/.DirIcon"
ln -s usr/bin/severo "$stage/AppRun"

# shortcut: no libraries are bundled (GL/Wayland/X11 must match the host);
# bundle one with linuxdeploy if a distro turns out to lack it.
# APPIMAGE_EXTRACT_AND_RUN lets appimagetool run without FUSE (CI, containers).
ARCH="$arch" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$stage" "$dist/Severo-${version}-${arch}.AppImage"
