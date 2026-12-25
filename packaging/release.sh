#!/usr/bin/env bash
# The step of a release that needs its key (`crates/sign/src/release.rs`), run where the key
# is once release.yml has made the draft: the plugins needmoretruth made are signed first, for
# the packages carry them, then the manifest of the programs. Both are attached and the
# packages workflow starts.
#
#   packaging/release.sh TAG SEEDFILE [WORKDIR]
set -euo pipefail
[ $# -ge 2 ] || { sed -n 7p "$0"; exit 2; }
tag=$1 seed=$(realpath "$2") root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
work=${3:-$(mktemp -d)}
# What is signed says the version of the tag.
for p in anon letters light; do
  grep -qx "version = \"${tag#v}\"" "$root/plugins/$p/plugin.toml" || { echo "plugins/$p/plugin.toml: not version ${tag#v}" >&2; exit 1; }
done
(cd "$root/v3" && cargo build --release --locked -p n333-sign)
(cd "$root/v3/modules" && cargo build --release --locked -p n333-plugin-run)
mkdir -p "$work/release"
"$root/v3/modules/target/release/333-plugin" release "$seed" "$work/plugins" "$root/plugins/anon" "$root/plugins/letters" "$root/plugins/light"
"$root/v3/target/release/n333-sign" release "$tag" "$seed" "$work/release" "$work/plugins"
