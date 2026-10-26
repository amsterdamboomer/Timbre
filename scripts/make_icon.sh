#!/bin/bash
# make_icon.sh — rasterise Timbre's app icon from branding/mark/timbre-icon.svg
# into a macOS .icns (+ an .iconset we keep for reference), under
# branding/icon/ and dist/Timbre.icns.
#
# The mark is a rounded navy squircle with the 7 per-speaker colors, so it
# reads as the app icon as-is.
#
# Usage:  scripts/make_icon.sh   (then make_app_bundle.sh injects it)
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
SRC="branding/mark/timbre-icon.svg"
[ -f "$SRC" ] || { echo "icon source missing: $SRC" >&2; exit 1; }
OUT="branding/icon"
ICONSET="$OUT/Timbre.iconset"
mkdir -p "$OUT"

rm -rf "$ICONSET"; mkdir -p "$ICONSET"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# qlmanage renders the SVG crisply at the requested max side; it emits
# "<name>.svg.png".  Rasterise the iconset sizes on demand.
render() {  # <px>
  /usr/bin/qlmanage -t -s "$1" -o "$TMP" "$SRC" >/dev/null 2>&1
}

# (name, px) — the standard macOS app-icon iconset, including @2x hi-DPI.
declare -a SIZES=(
  "icon_16x16.png 16"
  "icon_16x16@2x.png 32"
  "icon_32x32.png 32"
  "icon_32x32@2x.png 64"
  "icon_128x128.png 128"
  "icon_128x128@2x.png 256"
  "icon_256x256.png 256"
  "icon_256x256@2x.png 512"
  "icon_512x512.png 512"
  "icon_512x512@2x.png 1024"
)

for spec in "${SIZES[@]}"; do
  name="${spec% *}"; px="${spec#* }"
  render "$px"
  cp "$TMP/$(basename "$SRC").png" "$ICONSET/$name"
done

( cd "$OUT" && /usr/bin/iconutil -c icns "Timbre.iconset" -o "Timbre.icns" )
mkdir -p "$ROOT/dist"
cp -f "$OUT/Timbre.icns" "$ROOT/dist/Timbre.icns"
echo "✓ $OUT/Timbre.icns (+ dist/Timbre.icns)"
echo "  iconset: $ICONSET (10 sizes, 16–1024, incl. @2x)"
