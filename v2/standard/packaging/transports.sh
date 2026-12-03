#!/usr/bin/env bash
# The bridge programs the packages carry, built from source at pinned release
# tags: lyrebird (obfs4, webtunnel, meek) and snowflake-client. The Tor module
# starts them for the bridges the user gives it (333 Standard points it at them).
# Both are BSD licensed; their licence texts go into the package beside them.
#
# Usage: transports.sh <goos> <goarch> <output folder>    (needs go and git)
set -euo pipefail

goos=$1
goarch=$2
out=$(mkdir -p "$3" && cd "$3" && pwd)
LYREBIRD_TAG=0.10.0
LYREBIRD_COMMIT=59ac7e400c38
SNOWFLAKE_TAG=v2.15.4
SNOWFLAKE_COMMIT=1c644981fb56
base=https://gitlab.torproject.org/tpo/anti-censorship/pluggable-transports
suffix=
[ "$goos" = windows ] && suffix=.exe
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT


fetch() { # name tag commit
  git -c advice.detachedHead=false clone -q --depth 1 --branch "$2" "$base/$1.git" "$work/$1"
  local have
  have=$(git -C "$work/$1" rev-parse HEAD)
  [[ $have == "$3"* ]] || { echo "$1 $2 is $have, not $3" >&2; exit 1; }
}
fetch lyrebird "$LYREBIRD_TAG" "$LYREBIRD_COMMIT"
fetch snowflake "$SNOWFLAKE_TAG" "$SNOWFLAKE_COMMIT"
export CGO_ENABLED=0 GOOS=$goos GOARCH=$goarch GOFLAGS=-trimpath
(cd "$work/lyrebird" && go build -ldflags="-s -w -X main.lyrebirdVersion=$LYREBIRD_TAG" -o "$out/lyrebird$suffix" ./cmd/lyrebird)
(cd "$work/snowflake/client" && go build -ldflags="-s -w" -o "$out/snowflake-client$suffix" .)
cp "$work/lyrebird/LICENSE" "$out/LICENSE.lyrebird"
cp "$work/snowflake/LICENSE" "$out/LICENSE.snowflake"
ls -l "$out"
