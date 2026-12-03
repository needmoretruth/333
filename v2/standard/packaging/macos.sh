#!/usr/bin/env bash
# The macOS app, on a Mac (it needs Apple's iconutil and sips):
#
#   333 Standard.app/Contents/MacOS/333-standard, 333-nano    the window drives the nano beside it
#   333 Standard.app/Contents/MacOS/333-mod-esp32             the ESP32 board module (333-nano esp32 ...)
#   333 Standard.app/Contents/Resources/modules/              the signed official modules (modules.sh)
#
# The node starts at login from a launchd agent of the user (333-nano start,
# which the window runs), which names the nano inside the app: an app moved
# after its first start keeps an agent pointing at the old place until the
# window is opened from the new one and starts the node again.
# Usage: macos.sh <folder of built programs> <module folder> <version> <output folder>
set -euo pipefail

bin=$1
modules=$2
version=$3
out=$4
here=$(cd "$(dirname "$0")" && pwd)
app="$out/333 Standard.app"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$bin/333-standard" "$bin/333-nano" "$bin/333-mod-esp32" "$app/Contents/MacOS/"
cp -R "$modules" "$app/Contents/Resources/modules"
# TRANSPORTS=<folder> (transports.sh darwin ...) adds the bridge programs.
if [ -n "${TRANSPORTS:-}" ]; then
  cp "$TRANSPORTS/lyrebird" "$TRANSPORTS/snowflake-client" "$TRANSPORTS/"LICENSE.* "$app/Contents/Resources/"
fi
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"

iconset=$(mktemp -d)/333-standard.iconset
mkdir -p "$iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s "$here/icons/333-standard-512.png" --out "$iconset/icon_${s}x$s.png" >/dev/null
  d=$((s * 2))
  if [ $d -le 512 ]; then sips -z $d $d "$here/icons/333-standard-512.png" --out "$iconset/icon_${s}x$s@2x.png" >/dev/null; fi
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/333-standard.icns"
codesign --force --deep --sign - "$app"
