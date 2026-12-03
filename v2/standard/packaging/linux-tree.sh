#!/usr/bin/env bash
# The files every Linux package installs, under usr/, from which deb.sh,
# rpm.sh and the PKGBUILD each make their package, so the three cannot differ:
#
#   usr/bin/333-standard, usr/bin/333-nano   the window and the node, side by side
#                                            (the window drives the nano beside it)
#   usr/bin/333-mod-esp32                    the ESP32 board module, a command of the
#                                            nano (333-nano esp32 ...), found beside it
#   usr/lib/udev/rules.d/70-333-boards.rules lets the user at the computer reach a board
#   usr/lib/333/modules/                     the signed official modules (modules.sh)
#   usr/lib/333/lyrebird, snowflake-client   the bridge programs (transports.sh)
#   usr/share/applications/, icons/          the desktop menu entry and its icon
#
# TRANSPORTS=<folder> (made by transports.sh) adds lyrebird and snowflake-client
# beside the modules, with their licences, for the Tor module's bridges.
#
# Usage: linux-tree.sh <folder of built programs> <module folder> <output folder>
set -euo pipefail

bin=$1
modules=$2
out=$3
here=$(cd "$(dirname "$0")" && pwd)

rm -rf "$out"
mkdir -p "$out/usr/bin" "$out/usr/lib/333" "$out/usr/share/applications" "$out/usr/share/doc/333-standard"
install -m 755 "$bin/333-standard" "$bin/333-nano" "$bin/333-mod-esp32" "$out/usr/bin/"
install -D -m 644 "$here/70-333-boards.rules" "$out/usr/lib/udev/rules.d/70-333-boards.rules"
cp -R "$modules" "$out/usr/lib/333/modules"
chmod 644 "$out/usr/lib/333/modules/"*
if [ -n "${TRANSPORTS:-}" ]; then
  install -m 755 "$TRANSPORTS/lyrebird" "$TRANSPORTS/snowflake-client" "$out/usr/lib/333/"
  install -m 644 "$TRANSPORTS/LICENSE.lyrebird" "$TRANSPORTS/LICENSE.snowflake" "$out/usr/share/doc/333-standard/"
fi
install -m 644 "$here/333-standard.desktop" "$out/usr/share/applications/"
for s in 48 128 256 512; do
  install -D -m 644 "$here/icons/333-standard-$s.png" "$out/usr/share/icons/hicolor/${s}x$s/apps/333-standard.png"
done
install -m 644 "$here/../../../LICENSE" "$out/usr/share/doc/333-standard/copyright"
