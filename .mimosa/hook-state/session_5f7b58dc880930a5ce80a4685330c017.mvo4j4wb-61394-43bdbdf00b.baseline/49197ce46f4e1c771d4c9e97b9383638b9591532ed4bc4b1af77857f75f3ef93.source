#!/bin/bash
# make_app_bundle.sh — minimal unsigned MyVideo.app bundle (mission §7:
# signing/notarization out of scope).
#
# Usage:  scripts/make_app_bundle.sh   (from the workspace root or anywhere)
# Output: dist/MyVideo.app
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="target/release/myvideo"
[ -x "$BIN" ] || { echo "release binary missing — run: cargo build --release" >&2; exit 1; }

APP="dist/MyVideo.app"
CONTENTS="$APP/Contents"
MACOS="$CONTENTS/MacOS"
RESOURCES="$CONTENTS/Resources"

rm -rf "$APP"
mkdir -p "$MACOS" "$RESOURCES"
cp "$BIN" "$MACOS/MyVideo"

cat > "$CONTENTS/Info.plist" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>MyVideo</string>
    <key>CFBundleIdentifier</key><string>nl.brainfusion.myvideo</string>
    <key>CFBundleName</key><string>MyVideo</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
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
