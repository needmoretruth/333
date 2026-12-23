#!/usr/bin/env bash
# The same on a Mac: mac.sh WORK, with the releases of make.sh in WORK and its server
# running. Puts 333 Standard in /Applications, so for a computer nobody uses.
set -euo pipefail
work=$(cd "$1" && pwd) old=0.333.98 new=0.333.99 bad=0.333.100
here=$(cd "$(dirname "$0")" && pwd) site=$work/server/releases
app="/Applications/333 Standard.app" bin="/Applications/333 Standard.app/Contents/MacOS"
H=$(mktemp -d)/node V=$H/modules/update/app
say() { printf -- '-- %s\n' "$*"; }
die() { printf 'FAILED: %s\n' "$*" >&2; exit 1; }
is() { [ "$("$bin/333-nano" version)" = "333-nano $1" ] || die "$("$bin/333-nano" version), not $1"
       case $("$bin/333-standard" --version) in *"$1") ;; *) die "the window is $("$bin/333-standard" --version), not $1" ;; esac
       codesign --verify --deep --strict "$app" || die "the seal is broken"; }
refused() { local want=$1 now; now=$("$bin/333-nano" version); shift
  if out=$("$@" 2>&1); then die "$* worked"; fi
  case $out in *"trouble $want"*) say "refused: $want" ;; *) die "$*: $out" ;; esac
  is "${now#333-nano }"; }
nano() { "$bin/333-nano" --home "$H" "$@"; }

"$here/make.sh" latest "$work" $old
hdiutil attach -nobrowse -mountpoint "$work/image" "$site"/download/v$old/*.dmg >/dev/null
rm -rf "$app"; ditto "$work/image/333 Standard.app" "$app"; hdiutil detach "$work/image" >/dev/null
is $old; say "installed $old"
mkdir -m 700 "$H"; nano enter --direct >/dev/null
echo 'mod.update.mirror http://127.0.0.1:8333/releases/latest/download' >> "$H/settings"
nano module add "$app"/Contents/Resources/modules/333-mod-update-*
echo "official off" >> "$H/modules/sources"
name() { (cd "$H" && find identities* backup* -type f -exec shasum -a 256 {} + | sort); }
before=$(name); [ -n "$before" ] || die "no name was made"
"$here/make.sh" latest "$work" $new
nano update --lines look >/dev/null; nano update --lines get | tail -2
D=$V/$new O=$V/$old
dmg=$(basename "$D"/*.dmg)
rm -rf /tmp/evil; cp -R "$D" /tmp/evil; printf x | dd of="/tmp/evil/$dmg" bs=1 seek=5000 conv=notrunc 2>/dev/null
refused changed "$bin/333-install" put /tmp/evil --app "$app"
refused older "$bin/333-install" put "$O" --app "$app"
"$bin/333-install" put "$D" --app "$app"; is $new; say "$old to $new"
"$bin/333-install" back "$O" --app "$app"; is $old; say "and back"
say "by itself, with no window open"
nano module set update auto yes >/dev/null
"$bin/333-standard" --home "$H" --update-now; is $new
"$here/make.sh" latest "$work" $bad
nano update --lines look >/dev/null; nano update --lines get >/dev/null
refused unfit "$bin/333-install" put "$V/$bad" --app "$app"
[ -z "$(ls -A /Applications | grep '^\.333')" ] || die "something was left beside the app"
[ "$before" = "$(name)" ] || die "the name changed"
echo "PASSED: macos"
