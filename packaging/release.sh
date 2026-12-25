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
stop() { echo "$*" >&2; exit 1; }
# A signature cannot be taken back: what is signed is what the tag has, here and on GitHub,
# and nothing that only lies in this folder.
at=$(git -C "$root" rev-parse --verify --quiet "refs/tags/$tag^{commit}") || stop "$tag: no such tag here"
[ "$(git -C "$root" rev-parse HEAD)" = "$at" ] || stop "HEAD is not the commit of $tag ($at)"
there=$(git -C "$root" ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}" | tail -n 1 | cut -f 1)
[ "$there" = "$at" ] || stop "$tag is another commit on origin (${there:-none})"
changed=$(git -C "$root" status --porcelain --untracked-files=all -- plugins v3 packaging
  git -C "$root" status --porcelain --untracked-files=all --ignored -- plugins)
[ -z "$changed" ] || stop "not committed:
$changed"
[ ! -e "$work/plugins" ] || stop "$work/plugins is there already"
# What is signed says the version of the tag.
for p in anon letters light; do
  grep -qx "version = \"${tag#v}\"" "$root/plugins/$p/plugin.toml" || stop "plugins/$p/plugin.toml: not version ${tag#v}"
done
(cd "$root/v3" && cargo build --release --locked -p n333-sign)
(cd "$root/v3/modules" && cargo build --release --locked -p n333-plugin-run)
mkdir -p "$work/release"
"$root/v3/modules/target/release/333-plugin" release "$seed" "$work/plugins" "$root/plugins/anon" "$root/plugins/letters" "$root/plugins/light"
"$root/v3/target/release/n333-sign" release "$tag" "$seed" "$work/release" "$work/plugins"
