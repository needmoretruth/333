#!/usr/bin/env bash
# The Ubuntu (and Debian) package, from linux-tree.sh's folder.
# Usage: deb.sh <tree> <version> <output file>
# Depends: the C library at the newest version the programs ask for (read from
# their symbol versions, so it cannot drift from them), and the libraries the
# window opens while running, which no linker records (deb-loaded.txt).
set -euo pipefail

tree=$1
version=$2
output=$3
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
package=$work/package

cp -R "$tree" "$package"
mkdir -p "$package/DEBIAN"
glibc=$(grep -aoh 'GLIBC_2\.[0-9]*' "$package/usr/bin/333-standard" "$package/usr/bin/333-nano" | sed 's/GLIBC_//' | sort -uV | tail -1)
loaded=$(paste -sd, "$here/deb-loaded.txt" | sed 's/,/, /g')
size=$(du -sk "$package/usr" | cut -f1)
cat > "$package/DEBIAN/control" <<EOF
Package: 333-standard
Version: $version
Architecture: amd64
Maintainer: 333 <333@needmoretruth.com>
Installed-Size: $size
Depends: libc6 (>= $glibc), libgcc-s1, $loaded
Section: net
Priority: optional
Homepage: https://github.com/needmoretruth/333
Description: 333 Standard, a 333 node with its window
 Runs a 333 node and its official modules (update, archive, meet, Tor, ESP32 boards), shows
 whether it is in touch, and starts it again after every restart.
EOF
find "$package" -type d -exec chmod 755 {} +
dpkg-deb --root-owner-group -Zxz --build "$package" "$output" >/dev/null
