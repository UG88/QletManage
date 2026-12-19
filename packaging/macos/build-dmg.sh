#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
TARGET="${2:-aarch64-apple-darwin}"
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
DIST_DIR="$ROOT_DIR/dist/macos"
APP_DIR="$DIST_DIR/QletManage.app"
DMG_ROOT="$DIST_DIR/dmg_root"
OUT_DMG="$DIST_DIR/QletManage-${VERSION}-${TARGET}.dmg"

cargo build --release -p qletmanage-app --target "$TARGET"

rm -rf "$APP_DIR" "$DMG_ROOT"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$DMG_ROOT"

cp "$ROOT_DIR/target/$TARGET/release/qletmanage" "$APP_DIR/Contents/MacOS/qletmanage"
chmod +x "$APP_DIR/Contents/MacOS/qletmanage"
sed "s/0.1.0/$VERSION/g" "$ROOT_DIR/packaging/macos/Info.plist" > "$APP_DIR/Contents/Info.plist"
cp "$ROOT_DIR/assets/icons/qletmanage-512.png" "$APP_DIR/Contents/Resources/qletmanage.png"

cp -R "$APP_DIR" "$DMG_ROOT/"
ln -s /Applications "$DMG_ROOT/Applications"

hdiutil create -volname "QletManage" -srcfolder "$DMG_ROOT" -ov -format UDZO "$OUT_DMG"
echo "Created $OUT_DMG"
