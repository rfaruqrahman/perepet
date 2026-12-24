#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
BINARY_PATH="${1:-$ROOT_DIR/src-tauri/target/universal/perepet}"
VERSION="${2:-$(node -p "require('$ROOT_DIR/package.json').version")}"
OUT_DIR="${3:-$ROOT_DIR/release}"
ICON_SRC="$ROOT_DIR/src/assets/bears/master/little-bear-master.png"

if [[ ! -f "$BINARY_PATH" ]]; then
  echo "ERROR: macOS binary not found at: $BINARY_PATH" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

APP_DIR="$WORK_DIR/Perepet.app"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

# 1. Copy universal Mach-O binary
cp "$BINARY_PATH" "$APP_DIR/Contents/MacOS/perepet"
chmod 755 "$APP_DIR/Contents/MacOS/perepet"

# 2. Build multi-resolution Apple .icns icon from pixel Bear master sprite
ICONSET_DIR="$WORK_DIR/Perepet.iconset"
mkdir -p "$ICONSET_DIR"
for sz in 16 32 128 256 512; do
  sips -z "$sz" "$sz" "$ICON_SRC" --out "$ICONSET_DIR/icon_${sz}x${sz}.png" >/dev/null
  sz2=$((sz * 2))
  sips -z "$sz2" "$sz2" "$ICON_SRC" --out "$ICONSET_DIR/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/Perepet.icns"

# 3. Write Info.plist (LSUIElement = true so Perepet lives cleanly in Menu Bar without Dock clutter)
cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Perepet</string>
  <key>CFBundleExecutable</key>
  <string>perepet</string>
  <key>CFBundleIconFile</key>
  <string>Perepet</string>
  <key>CFBundleIdentifier</key>
  <string>com.koorstudio.perepet</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Perepet</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>LSUIElement</key>
  <true/>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

# 4. Ad-hoc sign so Apple Silicon (M1/M2/M3/M4) runs the bundle smoothly
codesign --force --deep --sign - "$APP_DIR"

# 5. Create compressed drag-to-Applications DMG installer
DMG_STAGE="$WORK_DIR/dmg-stage"
mkdir -p "$DMG_STAGE"
cp -R "$APP_DIR" "$DMG_STAGE/Perepet.app"
ln -s /Applications "$DMG_STAGE/Applications"

DMG_OUT="$OUT_DIR/Perepet-${VERSION}-universal.dmg"
rm -f "$DMG_OUT"
hdiutil create -volname "Perepet" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_OUT" >/dev/null

# 6. Copy raw universal binary for macOS 1-Click Self-Updater
BIN_OUT="$OUT_DIR/perepet-macos-universal"
cp "$BINARY_PATH" "$BIN_OUT"
chmod 755 "$BIN_OUT"

echo "=== macOS Universal Package Ready ==="
echo "DMG    : $DMG_OUT ($(du -h "$DMG_OUT" | awk '{print $1}'))"
echo "Binary : $BIN_OUT ($(du -h "$BIN_OUT" | awk '{print $1}'))"
