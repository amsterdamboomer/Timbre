#!/bin/bash
# make_app_bundle.sh — minimal unsigned Timbre.app bundle (mission §7:
# signing/notarization out of scope). The on-disk binary + internal data
# dirs stay `myvideo`; only the user-visible layer (window title, .app
# name, Info.plist) is relabelled to the public brand "Timbre".
#
# Usage:  scripts/make_app_bundle.sh   (from the workspace root or anywhere)
# Output: dist/Timbre.app
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="target/release/myvideo"
[ -x "$BIN" ] || { echo "release binary missing — run: soldr cargo build --release" >&2; exit 1; }

APP="dist/Timbre.app"
CONTENTS="$APP/Contents"
MACOS="$CONTENTS/MacOS"
RESOURCES="$CONTENTS/Resources"

rm -rf "$APP"
mkdir -p "$MACOS" "$RESOURCES"
cp "$BIN" "$MACOS/Timbre"

# App icon (graceful — needs qlmanage on macOS; skip with a warning):
ICN=""; if command -v /usr/bin/qlmanage >/dev/null 2>&1; then
  bash scripts/make_icon.sh >/dev/null 2>&1 && ICN="dist/Timbre.icns"
fi
[ -f "$ICN" ] && cp -f "$ICN" "$RESOURCES/Timbre.icns"

# Bundle version comes from the workspace version (same source as the
# window title and make_dmg.sh), so all three always agree.
VERSION=$(soldr cargo metadata --no-deps --format-version 1 2>/dev/null \
    | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="myvideo-app"))')

cat > "$CONTENTS/Info.plist" << EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>Timbre</string>
    <key>CFBundleIdentifier</key><string>nl.brainfusion.timbre</string>
    <key>CFBundleName</key><string>Timbre</string>
    <key>CFBundleDisplayName</key><string>Timbre</string>
    <key>CFBundleIconFile</key><string>Timbre</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${VERSION}</string>
    <key>CFBundleVersion</key><string>1</string>
    <key>LSMinimumSystemVersion</key><string>12.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
EOF

echo "✓ bundle: $APP"
echo "  Unsigned — first launch may need:  xattr -cr $APP"
echo "  (ffmpeg/ffprobe are expected on PATH via Homebrew; the sidecar venv"
echo "   lives in the project's sidecar/ dir for generation features.)"
