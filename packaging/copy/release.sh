#!/usr/bin/env bash
# The whole copy of 333 (v3/spec/modules.md, section 6) of a release: made from
# the files attached to it, signed with the key set, checked, and attached as
# 333-copy.zip, 333-copy.txt and 333-copy.sig. Run where the release seed is,
# after the packages workflow attached every installer.
#
#   packaging/copy/release.sh TAG SEEDFILE [WORKDIR]
set -euo pipefail
[ $# -ge 2 ] || { sed -n 7p "$0"; exit 2; }
tag=$1 seed=$(realpath "$2") repo=needmoretruth/333
root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
version=${tag#v}
work=${3:-$(mktemp -d)}
mkdir -p "$work/release"
gh release download "$tag" --repo "$repo" --dir "$work/release" --clobber
rm -f "$work"/release/333-copy.*
# Only what this repository's workflows built goes into a copy people hand on:
# the manifest and its signatures come from the seed, everything else from there.
for f in "$work"/release/*; do
  case ${f##*/} in 333-manifest*) continue ;; esac
  gh attestation verify "$f" --repo "$repo" >/dev/null || { echo "$f: not built by $repo" >&2; exit 1; }
done
(cd "$root/v3" && cargo build --release --locked -p n333-sign)
(cd "$root/v3/modules" && cargo build --release --locked -p n333-mod-share)
(cd "$root/v3/standard" && cargo build --release --locked -p n333-pack)
"$root/v3/target/release/n333-sign" verify "$work/release"
"$root/v3/standard/target/release/n333-pack" copy "$work/release" "$root" "$tag" "$version" "$work/333-$version"
"$root/v3/target/release/n333-sign" copy "$seed" "$work/333-$version"
"$root/v3/modules/target/release/333-mod-share" pack "$work/333-$version" "$work/333-copy.zip"
# As the person given it checks it, with the keys the module carries.
"$root/v3/modules/target/release/333-mod-share" check "$work/333-copy.zip"
gh release upload "$tag" --repo "$repo" --clobber "$work/333-copy.zip" "$work/333-$version/333-copy.txt" "$work/333-$version/333-copy.sig"
