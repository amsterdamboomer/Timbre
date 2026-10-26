#!/bin/bash
# make_dmg.sh — disk image from the .app bundle (session 4: install packages).
#
# Usage:  scripts/make_app_bundle.sh && scripts/make_dmg.sh
# Output: dist/MyVideo-<version>-<arch>.dmg   (unsigned — like the .app)
set -euo pipefail
cd "$(dirname "$0")/.."

APP="dist/MyVideo.app"
[ -d "$APP" ] || { echo "dist/MyVideo.app missing — run: scripts/make_app_bundle.sh" >&2; exit 1; }

VERSION=$(cargo metadata --no-deps --format-version 1 2>/dev/null \
    | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="myvideo-app"))')
ARCH=$(uname -m)
DMG="dist/MyVideo-${VERSION}-${ARCH}.dmg"

rm -f "$DMG"
hdiutil create -volname MyVideo -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null

echo "✓ $DMG"
echo "  Unsigned — first mount/launch may need:  xattr -cr <mounted app>"
