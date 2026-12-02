#!/usr/bin/env bash
# Build a .deb for LabTools: dist/labtools_<version>_<arch>.deb
# Version and maintainer come from VERSION / MAINTAINER, then from Cargo and git.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
version="${VERSION:-0.1.0~alpha}"
arch="${ARCH:-$(dpkg --print-architecture)}"

name="$(git -C "$root" config user.name || true)"
email="$(git -C "$root" config user.email || true)"
maintainer="${MAINTAINER:-${name:-LabTools} <${email:-labtools@localhost}>}"

cargo build --release --manifest-path "$root/Cargo.toml"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
chmod 755 "$stage"
# -s strips the installed copy only; the build keeps its symbols.
install -Dsm755 "$root/target/release/labtools" "$stage/usr/bin/labtools"
install -Dm644 "$root/packaging/labtools.desktop" "$stage/usr/share/applications/labtools.desktop"
install -Dm644 "$root/packaging/labtools.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/labtools.svg"

mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: labtools
Version: $version
Section: science
Priority: optional
Architecture: $arch
Maintainer: $maintainer
Installed-Size: $(du -sk "$stage" | cut -f1)
Depends: libc6, libgcc-s1
Description: local lab notebook and bench tools
 A single-file lab notebook for protocols, cell cultures, reagent
 inventory, strains, bench timers and calculators. Everything is kept
 in one JSON file on this machine; nothing leaves it.
CONTROL

mkdir -p "$root/dist"
dpkg-deb --root-owner-group --build "$stage" "$root/dist/labtools_${version}_${arch}.deb"
