#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
DIST_DIR="$ROOT_DIR/dist/linux"
DEB_ROOT="$DIST_DIR/qletmanage_${VERSION}_amd64"
TAR_OUT="$DIST_DIR/QletManage-${VERSION}-linux-x86_64.tar.gz"
DEB_OUT="$DIST_DIR/qletmanage_${VERSION}_amd64.deb"

cargo build --release -p qletmanage-app

rm -rf "$DEB_ROOT"
mkdir -p "$DEB_ROOT/DEBIAN" \
         "$DEB_ROOT/usr/bin" \
         "$DEB_ROOT/usr/share/applications" \
         "$DEB_ROOT/usr/share/icons/hicolor/512x512/apps"

cp "$ROOT_DIR/target/release/qletmanage" "$DEB_ROOT/usr/bin/qletmanage"
chmod 755 "$DEB_ROOT/usr/bin/qletmanage"
cp "$ROOT_DIR/packaging/linux/qletmanage.desktop" "$DEB_ROOT/usr/share/applications/qletmanage.desktop"
cp "$ROOT_DIR/assets/icons/qletmanage-512.png" "$DEB_ROOT/usr/share/icons/hicolor/512x512/apps/qletmanage.png"

cat > "$DEB_ROOT/DEBIAN/control" <<EOF
Package: qletmanage
Version: ${VERSION}
Section: devel
Priority: optional
Architecture: amd64
Depends: libgtk-3-0, libxcb1, libxkbcommon0, libssl3, libsecret-1-0
Maintainer: QletManage Contributors <untilgamer888@gmail.com>
Description: Independent Rust-native GitHub repository, Git, upload, and security workspace
EOF

if command -v dpkg-deb >/dev/null 2>&1; then
  dpkg-deb --build "$DEB_ROOT" "$DEB_OUT"
  echo "Created $DEB_OUT"
fi

tar -C "$DEB_ROOT/usr" -czf "$TAR_OUT" bin/qletmanage share/applications/qletmanage.desktop share/icons/hicolor/512x512/apps/qletmanage.png
echo "Created $TAR_OUT"
