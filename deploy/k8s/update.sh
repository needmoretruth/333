#!/bin/sh
# The nodes' update job (nodes.yaml, daily 01:33 UTC): packaging/node's 333-update with the Deployments in place of
# the user services. The newest release of needmoretruth/333, checked against its SHA256SUMS and its own
# --version, goes into the bin volume beside the one it replaces; the three nodes roll onto it, and if one does
# not come back the old binary returns and that tag is not tried again (until a newer one). On a new cluster the
# volume is empty: the first run installs the newest release.
set -eu
repo=needmoretruth/333 asset=333-x86_64-linux bin=/bin333/333 previous=/bin333/333.previous failed=/bin333/FAILED_TAG
say() { printf '333-update: %s\n' "$*"; }
version_of() { "$1" --language en --version 2>/dev/null | awk 'NR == 1 && $1 == "333" { print $2 }'; }
newer() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]; }
roll() {
  kubectl -n the333 rollout restart deploy/node-1 deploy/node-2 deploy/node-3 >/dev/null
  for d in node-1 node-2 node-3; do kubectl -n the333 rollout status "deploy/$d" --timeout=180s || return 1; done
}
current=""
[ -x "$bin" ] && current=$(version_of "$bin")
tag=$(curl -fsS --max-time 30 -H 'Accept: application/vnd.github+json' -A 333-update \
  "https://api.github.com/repos/$repo/releases/latest" | grep -o '"tag_name": *"[^"]*"' | head -n 1 | sed 's/.*"\([^"]*\)"$/\1/')
latest=${tag#v}
echo "$latest" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { say "latest tag '$tag' is not vX.Y.Z"; exit 1; }
say "running ${current:-nothing}, latest release $latest"
if [ -n "$current" ] && ! newer "$latest" "$current"; then say "already current"; exit 0; fi
if [ "$(cat "$failed" 2>/dev/null || true)" = "$tag" ]; then say "skipping $tag: it failed here before"; exit 0; fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
base="https://github.com/$repo/releases/download/$tag"
curl -fsSL --max-time 60 -o "$work/SHA256SUMS" "$base/SHA256SUMS" || { say "$tag has no SHA256SUMS yet"; exit 0; }
grep -q "  $asset\$" "$work/SHA256SUMS" || { say "$tag lists no $asset yet"; exit 0; }
curl -fsSL --max-time 600 -o "$work/$asset" "$base/$asset"
(cd "$work" && grep "  $asset\$" SHA256SUMS | sha256sum -c --status -) || { say "$asset does not match SHA256SUMS"; exit 1; }
chmod 0755 "$work/$asset"
said=$(version_of "$work/$asset") || said=""
[ "$said" = "$latest" ] || { say "the new file says '$said', not $latest"; echo "$tag" >"$failed"; exit 1; }
[ -n "$current" ] && ln -f "$bin" "$previous"
cp "$work/$asset" /bin333/.333.new && mv -f /bin333/.333.new "$bin"
say "installed $latest"
roll && { say "the nodes run $latest"; exit 0; }
echo "$tag" >"$failed"
[ -n "$current" ] || { say "$latest does not come up and there is nothing to go back to"; exit 1; }
cp "$previous" /bin333/.333.new && mv -f /bin333/.333.new "$bin"
roll || true
say "$latest did not come up; $current runs again and $tag is not tried again"
exit 1
