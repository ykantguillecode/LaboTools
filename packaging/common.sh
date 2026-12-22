# shellcheck shell=bash disable=SC2034
# Sourced by the build-*.sh scripts.
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# VERSION overrides Cargo.toml. File names keep it as is (GitHub rewrites "~" in asset names).
version="${VERSION:-$(sed -n '/^\[package\]/,/^\[dependencies/s/^version *= *"\(.*\)".*/\1/p' "$root/Cargo.toml")}"
# deb and rpm sort "~" before the final release: 0.1.0-beta.1 -> 0.1.0~beta.1
pkg_version="${version/-/\~}"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
dist="$root/dist"
mkdir -p "$dist"

# GPL text and the bundled Inter font's licence, into directory $1.
install_licenses() {
    install -d "$1"
    install -m644 "$root/LICENSE" "$1/LICENSE"
    install -m644 "$root/assets/fonts/LICENSE.txt" "$1/LICENSE-Inter.txt"
}
