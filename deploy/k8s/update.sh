#!/bin/sh
# The nodes' update job (nodes.yaml, daily 01:33 UTC). The bin volume holds the 333-nano the three nodes run.
#
# A newer one comes through `333-nano update`, run on a copy of the running nano: it takes the newest release's
# manifest, checks its signature with the release key the nano carries, downloads the file it lists for this
# system and checks its hash. The three nodes then roll onto it (each node's own modules follow in its init
# container: `333-nano module update`); if one does not come back, the old nano returns and that version is not
# tried again until a newer one.
#
# On a new volume there is no nano to check with yet. Then the first one is the file whose SHA-256 the release
# day wrote into public.env (NANO_SHA256, read off the signed manifest where it was signed), and nothing else.
set -eu
repo=needmoretruth/333 bin=/bin333/333-nano previous=/bin333/333-nano.previous failed=/bin333/FAILED_VERSION
say() { printf '333-update: %s\n' "$*"; }
version_of() { "$1" version 2>/dev/null | awk 'NR == 1 && $1 == "333-nano" { print $2 }'; }
roll() {
  kubectl -n the333 rollout restart deploy/node-1 deploy/node-2 deploy/node-3 >/dev/null
  for d in node-1 node-2 node-3; do kubectl -n the333 rollout status "deploy/$d" --timeout=300s || return 1; done
}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

if [ ! -x "$bin" ]; then
  tag=$(curl -fsS --max-time 30 -H 'Accept: application/vnd.github+json' -A 333-update \
    "https://api.github.com/repos/$repo/releases/latest" | grep -o '"tag_name": *"[^"]*"' | head -n 1 | sed 's/.*"\([^"]*\)"$/\1/')
  asset="333-nano-${tag#v}-x86_64-linux"
  curl -fsSL --max-time 600 -o "$work/333-nano" "https://github.com/$repo/releases/download/$tag/$asset"
  echo "${NANO_SHA256:?public.env names no NANO_SHA256}  $work/333-nano" | sha256sum -c --status - \
    || { say "$asset of $tag is not the file release day named"; exit 1; }
  chmod 0755 "$work/333-nano"
  cp "$work/333-nano" /bin333/.333-nano.new && mv -f /bin333/.333-nano.new "$bin"
  say "installed $(version_of "$bin") from $tag"
  roll || { say "the nodes did not come up on the first nano"; exit 1; }
  exit 0
fi

current=$(version_of "$bin")
cp "$bin" "$work/333-nano"
mkdir -m 700 "$work/home"
said=$("$work/333-nano" --home "$work/home" update 2>&1) || { say "$said"; exit 1; }
say "$said"
next=$(version_of "$work/333-nano")
[ -n "$next" ] && [ "$next" != "$current" ] || exit 0
if [ "$(cat "$failed" 2>/dev/null || true)" = "$next" ]; then say "skipping $next: it failed here before"; exit 0; fi
ln -f "$bin" "$previous"
cp "$work/333-nano" /bin333/.333-nano.new && mv -f /bin333/.333-nano.new "$bin"
say "installed $next"
roll && { say "the nodes run $next"; exit 0; }
echo "$next" >"$failed"
cp "$previous" /bin333/.333-nano.new && mv -f /bin333/.333-nano.new "$bin"
roll || true
say "$next did not come up; $current runs again and $next is not tried again"
exit 1
