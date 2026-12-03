#!/usr/bin/env bash
# The modules a package carries, laid out as a module source: each program
# named <program>-<version>-<arch>-<os>, and a manifest signed with the source
# key's seed. 333 Standard installs them into the user's home with
# `333-nano module add`, which checks each file against the manifest and the
# manifest against a key the node trusts: at a release the official key (kept
# offline by the owner), in a test a key the test home trusts.
#
# Usage: modules.sh <folder of built programs> <arch-os> <version> <seed file> <n333-sign> <output folder>
# The official modules every package carries: update, archive, meet, and arti
# (Tor built in). Standard installs arti switched off: a node with a Tor module
# on connects only through it, so turning it on is the user's choice, made
# after the warning where Tor is blocked. 333-mod-tor needs a tor program and
# stays for those who install one.
set -euo pipefail

bin=$1
target=$2
version=$3
seed=$4
sign=$5
out=$6
suffix=
[[ $target == *-windows ]] && suffix=.exe

rm -rf "$out"
mkdir -p "$out"
for m in update archive meet arti; do
  cp "$bin/333-mod-$m$suffix" "$out/333-mod-$m-$version-$target"
done
"$sign" manifest "$seed" "$out" >/dev/null
