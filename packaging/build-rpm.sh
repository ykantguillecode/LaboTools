#!/usr/bin/env bash
# Build an .rpm for LabTools: dist/labtools-<version>-1.<arch>.rpm
set -euo pipefail

source "$(dirname "$0")/common.sh"
arch="$(uname -m)"

cargo build --release --manifest-path "$root/Cargo.toml"

top="$(mktemp -d)"
trap 'rm -rf "$top"' EXIT
stage="$top/stage"
install -Dsm755 "$target_dir/release/labtools" "$stage/usr/bin/labtools"
install -Dm644 "$root/packaging/labtools.desktop" "$stage/usr/share/applications/labtools.desktop"
install -Dm644 "$root/packaging/labtools.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/labtools.svg"
install_licenses "$stage/usr/share/licenses/labtools"

# Libraries loaded with dlopen (winit, wgpu, fontique) are listed by soname,
# which resolves on Fedora and openSUSE alike. Linked ones are detected by rpm.
cat > "$top/labtools.spec" <<SPEC
%global debug_package %{nil}
%global _build_id_links none

Name:     labtools
Version:  $pkg_version
Release:  1
Summary:  Local lab notebook and bench tools
License:  GPL-3.0-only
URL:      https://github.com/ykantguillecode/LaboTools
$(printf 'Requires: %s()(64bit)\n' libX11.so.6 libX11-xcb.so.1 libxcb.so.1 libXcursor.so.1 \
    libXi.so.6 libxkbcommon.so.0 libxkbcommon-x11.so.0 libwayland-client.so.0 \
    libwayland-egl.so.1 libEGL.so.1 libGL.so.1 libfontconfig.so.1)
Recommends: libvulkan.so.1()(64bit)
Recommends: xdg-utils

%description
A single-file lab notebook for protocols, cell cultures, reagent
inventory, strains, bench timers and calculators. Everything is kept
in one JSON file on this machine; nothing leaves it.

%install
cp -a "$stage/." %{buildroot}/

%files
/usr/bin/labtools
/usr/share/applications/labtools.desktop
/usr/share/icons/hicolor/scalable/apps/labtools.svg
%license /usr/share/licenses/labtools/LICENSE
%license /usr/share/licenses/labtools/LICENSE-Inter.txt
SPEC

rpmbuild -bb --define "_topdir $top" "$top/labtools.spec"
cp "$top/RPMS/$arch/"*.rpm "$dist/labtools-${version}-1.${arch}.rpm"
