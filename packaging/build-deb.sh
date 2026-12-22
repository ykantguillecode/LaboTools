#!/usr/bin/env bash
# Build a .deb for LabTools: dist/labtools_<version>_<arch>.deb
# Version comes from VERSION or Cargo.toml, maintainer from MAINTAINER or git.
set -euo pipefail

source "$(dirname "$0")/common.sh"
arch="${ARCH:-$(dpkg --print-architecture)}"

name="$(git -C "$root" config user.name || true)"
email="$(git -C "$root" config user.email || true)"
maintainer="${MAINTAINER:-${name:-LabTools} <${email:-labtools@localhost}>}"

cargo build --release --manifest-path "$root/Cargo.toml"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"
# -s strips the installed copy only; the build keeps its symbols.
install -Dsm755 "$target_dir/release/labtools" "$stage/usr/bin/labtools"
install -Dm644 "$root/packaging/labtools.desktop" "$stage/usr/share/applications/labtools.desktop"
install -Dm644 "$root/packaging/labtools.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/labtools.svg"
install_licenses "$stage/usr/share/doc/labtools"

# The package needs the glibc it was linked against, so read it from the binary.
glibc="$(objdump -T "$target_dir/release/labtools" | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -V | tail -1)"

mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: labtools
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

dpkg-deb --root-owner-group --build "$stage" "$dist/labtools_${version}_${arch}.deb"
