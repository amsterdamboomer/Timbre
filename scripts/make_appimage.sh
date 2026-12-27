#!/bin/bash
# make_appimage.sh — build a Timbre AppImage (run this ON the Linux machine).
#
# Prerequisites (see docs/INSTALL-LINUX.md):
#   soldr (it drives the Rust toolchain), ffmpeg on PATH, and one of curl/wget for the linuxdeploy
#   download (or set LINUXDEPLOY=/path/to/linuxdeploy to skip the download).
#
# Usage:  ./scripts/make_appimage.sh
# Output: dist/Timbre-<arch>.AppImage
#
# Deliberately not hermetic (session 4, "eerst bewezen werken"): the
# AppImage carries the app binary + icon + desktop file only. The host
# provides ffmpeg/ffprobe, X11/Wayland libraries and the audio stack, as
# documented in docs/INSTALL-LINUX.md. Generation (ASR) uses the sidecar
# folder chosen in Timbre's Settings (sidecar/setup.sh).
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname -s)" = "Linux" ] || { echo "run this on Linux (on macOS use make_app_bundle.sh)" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1; }
need soldr || { echo "soldr missing — install it with 'uv tool install --upgrade soldr' (docs/INSTALL-LINUX.md)" >&2; exit 1; }

ARCH=$(uname -m)
BUILD="$(pwd)/target/appimage"
APPDIR="$BUILD/Timbre.AppDir"

echo "· building release binary…"
soldr build --release

echo "· assembling AppDir…"
rm -rf "$BUILD"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/applications" dist
cp target/release/myvideo "$APPDIR/usr/bin/timbre"

# Icon: the real Timbre mark (Okabe-Ito speaker bars on the dark tile)
# rastered from branding/mark/timbre-icon.svg — use the committed 800×800
# render, fall back to the old placeholder if the asset is missing.
ICON="$APPDIR/usr/share/icons/hicolor/512x512/apps/timbre.png"
ICON_SRC="$(pwd)/branding/renders/timbre-icon.svg.png"
if [ -f "$ICON_SRC" ]; then
    ffmpeg -hide_banner -loglevel error -y -i "$ICON_SRC" \
        -vf "scale=512:512:flags=lanczos" -frames:v 1 "$ICON"
else
    ffmpeg -hide_banner -loglevel error -y \
        -f lavfi -i "color=c=0x1e6bb8:s=512x512:d=1" \
        -vf "drawbox=x=104:y=176:w=304:h=160:color=white@0.85:t=fill" \
        -frames:v 1 "$ICON"
fi

cat > "$APPDIR/usr/share/applications/timbre.desktop" << EOF
[Desktop Entry]
Type=Application
Name=Timbre
Comment=Video player with speaker-labeled subtitles
Exec=timbre %f
Icon=timbre
Categories=AudioVideo;Video;Player;
MimeType=video/mp4;video/quicktime;video/x-matroska;video/webm;video/x-msvideo;audio/mpeg;audio/x-wav;audio/mp4;
Terminal=false
EOF
cp "$APPDIR/usr/share/applications/timbre.desktop" "$APPDIR/timbre.desktop"

echo "· linuxdeploy…"
if [ -n "${LINUXDEPLOY:-}" ]; then
    [ -x "$LINUXDEPLOY" ] || { echo "LINUXDEPLOY is set but not an executable file: $LINUXDEPLOY" >&2; exit 1; }
    LD="$LINUXDEPLOY"
else
    LD="$BUILD/linuxdeploy-$ARCH.AppImage"
    if [ ! -x "$LD" ]; then
        URL="https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$ARCH.AppImage"
        echo "  downloading $URL"
        if need curl; then
            curl -fL -o "$LD" "$URL"
        elif need wget; then
            wget -qO "$LD" "$URL"
        else
            echo "neither curl nor wget found — download linuxdeploy yourself and set LINUXDEPLOY=<path>" >&2
            exit 1
        fi
        chmod +x "$LD"
    fi
fi

# --appimage-extract-and-run: works on hosts without FUSE. Run from dist/
# so the produced AppImage lands there; APPDIR above is absolute.
cd dist
"$LD" --appimage-extract-and-run --appdir "$APPDIR" --output appimage
cd ..

# linuxdeploy names the output after the desktop-file ID; normalize.
PRODUCED=$(ls -t dist/*.AppImage 2>/dev/null | head -1 || true)
if [ -n "$PRODUCED" ] && [ "$PRODUCED" != "dist/Timbre-$ARCH.AppImage" ]; then
    mv -f "$PRODUCED" "dist/Timbre-$ARCH.AppImage"
fi

echo "✓ dist/Timbre-$ARCH.AppImage"
echo "  Run:  ./dist/Timbre-$ARCH.AppImage    (needs ffmpeg + X11/Wayland on the"
echo "  host — see docs/INSTALL-LINUX.md; ASR via Settings → Sidecar folder)"
