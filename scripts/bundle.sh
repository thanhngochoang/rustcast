#!/bin/bash
# Builds target/release/rustCast.app, signed ad hoc. Needs no network and
# writes only inside target/.
set -euo pipefail
cd "$(dirname "$0")/.."

# The first version line is the one of the workspace.
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
[[ -n "$VERSION" ]] || { echo "No version in Cargo.toml" >&2; exit 1; }
OUT=target/release
APP="$OUT/rustCast.app"
ICON="$OUT/rustCast.icns"

cargo build --release --offline -p rustcast-app

# The icon only changes with its script.
if [[ ! -f "$ICON" || scripts/icon.py -nt "$ICON" ]]; then
    python3 scripts/icon.py "$ICON"
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$OUT/rustcast" "$APP/Contents/MacOS/rustcast"
cp "$ICON" "$APP/Contents/Resources/rustCast.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>dev.rustcast.app</string>
    <key>CFBundleName</key><string>rustCast</string>
    <key>CFBundleDisplayName</key><string>rustCast</string>
    <key>CFBundleExecutable</key><string>rustcast</string>
    <key>CFBundleIconFile</key><string>rustCast</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleDevelopmentRegion</key><string>vi</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST

plutil -lint -s "$APP/Contents/Info.plist"
codesign --force --deep --sign - "$APP"
codesign --verify --strict "$APP"

echo "Bundle: $APP"
echo "Size on disk: $(du -sk "$APP" | cut -f1) KB"
echo "Executable: $(stat -f %z "$APP/Contents/MacOS/rustcast") bytes"
