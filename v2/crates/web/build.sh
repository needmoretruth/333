#!/bin/sh
# Builds the node a browser tab runs (n333-web) into site/assets/web, where the
# site serves it: the WebAssembly and wasm-bindgen's module that loads it. The
# two files are committed, as the site's deploy job has no WebAssembly target;
# `build.sh --check` builds into a scratch folder and fails when they differ
# from what this source gives.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
v2=$(cd "$here/../.." && pwd)
site=$(cd "$v2/../site" && pwd)/assets/web
out=$site
if [ "${1:-}" = "--check" ]; then
  out=$(mktemp -d "${TMPDIR:-/tmp}/n333-web.XXXXXX")
fi
cd "$v2"
# The paths of this machine stay out of the binary, so any checkout builds the same bytes.
RUSTFLAGS="--remap-path-prefix=$v2=/333 --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" \
  cargo build --offline --release --locked -p n333-web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir "$out" "$v2/target/wasm32-unknown-unknown/release/n333_web.wasm"
if [ "$out" != "$site" ]; then
  status=0
  for f in n333_web.js n333_web_bg.wasm; do
    cmp -s "$out/$f" "$site/$f" || { echo "$f differs from what the source builds: run v2/crates/web/build.sh" >&2; status=1; }
  done
  rm -rf "$out"
  exit $status
fi
ls -l "$site"
