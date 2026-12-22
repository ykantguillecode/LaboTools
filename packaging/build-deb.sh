#!/usr/bin/env bash
# Build a .deb for Severo: dist/severo_<version>_<arch>.deb
# Version comes from VERSION or Cargo.toml, maintainer from MAINTAINER or git.
set -euo pipefail

source "$(dirname "$0")/common.sh"
arch="${ARCH:-$(dpkg --print-architecture)}"

name="$(git -C "$root" config user.name || true)"
email="$(git -C "$root" config user.email || true)"
maintainer="${MAINTAINER:-${name:-Severo} <${email:-severo@localhost}>}"

cargo build --release --manifest-path "$root/Cargo.toml"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"
# -s strips the installed copy only; the build keeps its symbols.
install -Dsm755 "$target_dir/release/severo" "$stage/usr/bin/severo"
install -Dm644 "$root/packaging/severo.desktop" "$stage/usr/share/applications/severo.desktop"
install -Dm644 "$root/packaging/severo.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/severo.svg"
install_licenses "$stage/usr/share/doc/severo"

# The package needs the glibc it was linked against, so read it from the binary.
glibc="$(objdump -T "$target_dir/release/severo" | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -V | tail -1)"

mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: severo
Replaces: labtools
Conflicts: labtools
Provides: labtools
Version: $pkg_version
Section: science
Priority: optional
Architecture: $arch
Maintainer: $maintainer
Installed-Size: $(du -sk "$stage" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-egl1, libegl1, libgl1, libfontconfig1
Recommends: libvulkan1, mesa-vulkan-drivers, xdg-utils
Description: local lab notebook and bench tools
 A single-file lab notebook for protocols, cell cultures, reagent
 inventory, strains, bench timers and calculators. Everything is kept
 in one JSON file on this machine; nothing leaves it.
CONTROL

dpkg-deb --root-owner-group --build "$stage" "$dist/severo_${version}_${arch}.deb"
