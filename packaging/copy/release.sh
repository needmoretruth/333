#!/usr/bin/env bash
# What a release needs so that people can hand 333 on (v3/spec/modules.md, sections
# 6 and 7). First 333-app.txt and 333-app.sig, the signed list of the files installed
# apps are made of: with it a 333 tells an app handed over as it was installed from
# a changed one. Then the whole copy: made from
# the files attached to it, signed with the key set, checked, and attached as
# 333-copy.zip, 333-copy.txt and 333-copy.sig, with the plugins the release has
# (packaging/release.sh signed them) in it, and 333-news.txt: what this version
# made better, in the words of packaging/copy/333-news.txt, as an app says it before
# it updates itself. Run where the release seed is, after the packages workflow
# attached every installer.
#
#   packaging/copy/release.sh TAG SEEDFILE [WORKDIR]
set -euo pipefail
[ $# -ge 2 ] || { sed -n 13p "$0"; exit 2; }
tag=$1 seed=$(realpath "$2") repo=needmoretruth/333
root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
version=${tag#v}
work=${3:-$(mktemp -d)}
mkdir -p "$work/release"
gh release download "$tag" --repo "$repo" --dir "$work/release" --clobber
rm -f "$work"/release/333-copy.* "$work"/release/333-app.* "$work"/release/333-news.txt
# Only what this repository's workflows built goes into a copy people hand on:
# the manifest, its signatures and the plugins come from the seed, everything else from there.
for f in "$work"/release/*; do
  case ${f##*/} in 333-manifest* | 333-plugins.txt | *.333plugin | *.png) continue ;; esac
  gh attestation verify "$f" --repo "$repo" >/dev/null || { echo "$f: not built by $repo" >&2; exit 1; }
done
(cd "$root/v3" && cargo build --release --locked -p n333-sign)
(cd "$root/v3/modules" && cargo build --release --locked -p n333-mod-share -p n333-plugin-run)
(cd "$root/v3/standard" && cargo build --release --locked -p n333-pack)
"$root/v3/target/release/n333-sign" verify "$work/release"
# The lists the packages workflow made of each system's app, as one signed list.
"$root/v3/target/release/n333-sign" app "$seed" "$work/release"
# The plugins inside the packages are these files: signed again, they would differ.
key=$("$root/v3/target/release/n333-sign" key "$seed")
for p in "$work"/release/*.333plugin; do
  "$root/v3/modules/target/release/333-plugin" check "$p" | grep -qF "$key" || { echo "$p: not signed with the release key" >&2; exit 1; }
done
"$root/v3/standard/target/release/n333-pack" copy "$work/release" "$root" "$tag" "$version" "$work/333-$version"
"$root/v3/target/release/n333-sign" copy "$seed" "$work/333-$version"
"$root/v3/modules/target/release/333-mod-share" pack "$work/333-$version" "$work/333-copy.zip"
# As the person given it checks it, with the keys the module carries.
"$root/v3/modules/target/release/333-mod-share" check "$work/333-copy.zip"
gh release upload "$tag" --repo "$repo" --clobber "$work/release/333-app.txt" "$work/release/333-app.sig" \
  "$work/333-copy.zip" "$work/333-$version/333-copy.txt" "$work/333-$version/333-copy.sig" \
  "$work/333-$version/read/333-news.txt"
