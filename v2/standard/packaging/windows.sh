#!/usr/bin/env bash
# The Windows installer, with Inno Setup's compiler (on Windows, or under Wine).
# Usage: windows.sh <folder of built .exe programs> <module folder> <version> <output folder> [iscc command...]
# TRANSPORTS=<folder> (made by transports.sh) adds lyrebird and snowflake-client
# beside the modules, with their licences, for the Tor module's bridges.
set -euo pipefail

bin=$1
modules=$2
version=$3
out=$4
iscc=("${@:5}")
[ ${#iscc[@]} -eq 0 ] && iscc=(iscc)
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/source/modules" "$out"
cp "$bin/333-standard.exe" "$bin/333-nano.exe" "$bin/333-mod-esp32.exe" "$work/source/"
cp "$modules/"* "$work/source/modules/"
if [ -n "${TRANSPORTS:-}" ]; then
  cp "$TRANSPORTS/lyrebird.exe" "$TRANSPORTS/snowflake-client.exe" "$work/source/"
  mkdir -p "$work/source/licenses" && cp "$TRANSPORTS/"LICENSE.* "$work/source/licenses/"
fi
cp "$here/icons/333-standard.ico" "$work/"
to_win() {
  if command -v cygpath >/dev/null; then cygpath -w "$1"
  elif command -v wine >/dev/null; then wine winepath -w "$1" 2>/dev/null | tr -d '\r'
  else echo "$1"; fi
}
N333_VERSION=$version N333_SOURCE=$(to_win "$work/source") N333_ICON=$(to_win "$work/333-standard.ico") N333_OUTPUT=$(to_win "$(cd "$out" && pwd)") \
  "${iscc[@]}" /Q "$(to_win "$here/333-standard.iss")"
