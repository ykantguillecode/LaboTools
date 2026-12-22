#!/usr/bin/env bash
# macOS only. Build dist/LabTools-<version>-universal.dmg (Apple Silicon + Intel).
# Needs rsvg-convert (brew install librsvg) and both Rust targets.
set -euo pipefail

source "$(dirname "$0")/common.sh"
# CFBundle versions must be numeric: 0.1.0-beta.1 -> 0.1.0
plist_version="${version%%-*}"
export MACOSX_DEPLOYMENT_TARGET=11.0

for t in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --manifest-path "$root/Cargo.toml" --target "$t"
done

stage="$(mktemp -d)"
work="$(mktemp -d)"
trap 'rm -rf "$stage" "$work"' EXIT
app="$stage/LabTools.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$work/labtools.iconset"

lipo -create -output "$app/Contents/MacOS/labtools" \
    "$target_dir/aarch64-apple-darwin/release/labtools" \
    "$target_dir/x86_64-apple-darwin/release/labtools"

for size in 16 32 128 256 512; do
    rsvg-convert -w "$size" -h "$size" "$root/packaging/labtools.svg" \
        -o "$work/labtools.iconset/icon_${size}x${size}.png"
    rsvg-convert -w $((size * 2)) -h $((size * 2)) "$root/packaging/labtools.svg" \
        -o "$work/labtools.iconset/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$work/labtools.iconset" -o "$app/Contents/Resources/labtools.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>LabTools</string>
    <key>CFBundleDisplayName</key><string>LabTools</string>
    <key>CFBundleIdentifier</key><string>io.github.ykantguillecode.labtools</string>
    <key>CFBundleExecutable</key><string>labtools</string>
    <key>CFBundleIconFile</key><string>labtools</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$plist_version</string>
    <key>CFBundleVersion</key><string>$plist_version</string>
    <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
install_licenses "$app/Contents/Resources"

# Ad-hoc signature: required to run on Apple Silicon. Not notarized.
codesign --force --sign - "$app"
codesign --verify --strict "$app"

ln -s /Applications "$stage/Applications"
hdiutil create -volname LabTools -srcfolder "$stage" -ov -format UDZO \
    "$dist/LabTools-${version}-universal.dmg"
