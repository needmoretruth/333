#!/usr/bin/env bash
# An installed 333 Standard brought to newer versions and back on a real system, as
# root in a container with no network: linux.sh KIND, with the releases of make.sh at
# /w (0.333.98; 0.333.99; 0.333.100, whose programs are not of that version).
#
#   podman run --rm --network none -v WORK:/w:ro -v "$PWD/packaging/update-test:/t:ro" IMAGE bash /t/linux.sh rpm
set -euo pipefail
kind=$1 old=0.333.98 new=0.333.99 bad=0.333.100
ip link set lo up 2>/dev/null || true
# A server of its own, since files on it are changed on the way.
cp -R /w/server /srv/333; at=/srv/333 site=/srv/333/releases
say() { printf -- '-- %s\n' "$*"; }
die() { printf 'FAILED: %s\n' "$*" >&2; exit 1; }
runs() { [ "$(333-nano version | sed 's|.* ||')" = "$1" ] || die "333-nano is $(333-nano version), not $1"
         [ "$(333-standard --version | sed 's|.* ||')" = "$1" ] || die "333-standard is $(333-standard --version), not $1"; }
known() { # the version the system's own package manager says is installed
  case $kind in
  rpm) rpm -q --qf '%{VERSION}\n' 333-standard ;;
  deb) dpkg-query -W -f '${Version} ${db:Status-Status}\n' 333-standard | sed 's/ installed$//' ;;
  arch) pacman -Q 333-standard | sed 's/.* //; s/-[0-9]*$//' ;;
  esac
}
is() { runs "$1"; [ "$(known)" = "$1" ] || die "the system says $(known), not $1"; }
refused() { # what it says, and that nothing changed
  local want=$1 now; now=$(known); shift
  if out=$("$@" 2>&1); then die "$* worked"; fi
  case $out in *"trouble $want"*) say "refused: $want" ;; *) die "$*: $out" ;; esac
  is "$now"
}
latest() { rm -rf "$site/latest"; mkdir -p "$site/latest"; cp -R "$site/download/v$1" "$site/latest/download"; }
update=/usr/lib/333/update

latest $old
case $kind in
rpm) dnf -y -q --disablerepo='*' install $site/download/v$old/*.rpm ;;
deb) dpkg -i $site/download/v$old/*.deb >/dev/null ;;
arch) pacman -U --noconfirm $site/download/v$old/*.pkg.tar.zst >/dev/null ;;
esac
is $old; say "installed $old"
python3 /t/serve.py $at 2>/tmp/server &
sleep 1

useradd -m sun
H=/home/sun/node
sun() { runuser -u sun -- env HOME=/home/sun "$@"; }
nano() { sun 333-nano --home $H "$@"; }
sun mkdir -m 700 $H
nano enter --direct >/dev/null
echo 'mod.update.mirror http://127.0.0.1:8333/releases/latest/download' >> $H/settings
nano module add /usr/lib/333/modules/333-mod-update-*
# The server of this test alone.
echo 'official off' >> $H/modules/sources
name() { (cd $H && find identities* backup* -type f -exec sha256sum {} + | sort); }
before=$(name); [ -n "$before" ] || { ls -R $H; die "no name was made"; }

find_new() { nano update --lines look >/dev/null; }
find_new; if nano update --lines get 2>&1 | tail -1 | grep -v "trouble newest"; then die "nothing is newer than $old"; fi
latest $new; find_new
say "a changed installer on the way is not kept"
case $kind in rpm) f=333-standard-x86_64.rpm ;; deb) f=333-standard_amd64.deb ;; arch) f=333-standard-x86_64.pkg.tar.zst ;; esac
f=$site/download/v$new/$f; cp "$f" /tmp/whole
printf 'x' | dd of="$f" bs=1 seek=100000 conv=notrunc status=none
out=$(nano update --lines get 2>&1) && die "$out"; case $out in *"trouble changed"*) ;; *) die "$out" ;; esac
cp /tmp/whole "$f"
say "a download cut short goes on from there"
echo 3000000 > $at/slow
(timeout 2 runuser -u sun -- env HOME=/home/sun 333-nano --home $H update --lines get >/dev/null 2>&1) || true
rm $at/slow; : > $at/asked
nano update --lines get >/tmp/got
grep -q "got $new" /tmp/got && grep -q "old $old" /tmp/got || die "$(tail -3 /tmp/got)"
grep -qE "v$new/.*(rpm|deb|zst) [1-9]" $at/asked || die "it began again: $(cat $at/asked)"
D=$(dirname "$(find $H -name 333-copy.txt -path "*$new*")") O=$(dirname "$(find $H -name 333-copy.txt -path "*$old*")")
file=$(basename "$f")

say "only root, and only what the release key signed"
if sun $update "$D" "$O" 2>/tmp/e; then die "a user installed it"; fi; grep -q "trouble not-root" /tmp/e || die "$(cat /tmp/e)"
cp -R "$D" /tmp/evil; printf 'x' | dd of="/tmp/evil/$file" bs=1 seek=5000 conv=notrunc status=none
refused changed $update /tmp/evil
rm -rf /tmp/evil; cp -R "$D" /tmp/evil; head -c 200000 "$D/$file" > "/tmp/evil/$file"; refused changed $update /tmp/evil
rm -rf /tmp/evil; cp -R "$D" /tmp/evil; sed -i "s/^version .*/version 0.333.200/" /tmp/evil/333-copy.txt; refused unsigned $update /tmp/evil
refused older $update "$O"

say "changes cut off by a power cut, at every fifth of a second"
for wait in $(seq 0.2 0.2 4); do
  if [ "$(known)" = $new ]; then /usr/lib/333/333-install back >/dev/null || die "no way back"; is $old; fi
  setsid $update "$D" "$O" >/tmp/cut 2>&1 & p=$!
  sleep $wait
  if kill -9 -- -$p 2>/dev/null; then cut=yes; else cut=no; fi
  wait $p 2>/dev/null || true
  # As old as a lock is once the computer is on again.
  [ ! -e /var/lib/pacman/db.lck ] || touch -d 2001-01-01 /var/lib/pacman/db.lck
  [ "$before" = "$(name)" ] || die "the name changed"
  for p in "333-nano version" "333-standard --version"; do case $($p 2>&1) in *$old | *$new) ;; 
    # pacman writes over the files where they lie, one after the other; the other two
    # put them in place at once.
    *) [ $kind = arch ] && say "$p: half written" || die "$p does not run after a cut" ;; esac; done
  say "cut after ${wait}s ($cut): the system says $(known | tr '\n' ' ')"
  [ $cut = yes ] || break
  # What a person does next: the same button.
  if [ $kind = arch ] && ! /usr/lib/333/333-install --version >/dev/null 2>&1; then
    say "its installer is half written too: the package by hand, as after any cut of pacman"
    # The three commands of spec/modules.md, section 8.
    rm -f /var/lib/pacman/db.lck; rm -rf /var/lib/pacman/local/333-standard-*
    pacman -U --noconfirm --overwrite 'usr/*' "$D/$file" >/tmp/hand 2>&1 || die "by hand it does not go in either: $(cat /tmp/hand)"
    /usr/lib/333/333-install back >/dev/null 2>&1 || true
    [ "$(known)" = $old ] || pacman -U --noconfirm $site/download/v$old/$file >/dev/null
  fi
  again=$update; [ -e $update ] || again="/usr/lib/333/333-install put"
  # A container's fuse-overlayfs can refuse one file right after a kill; pressed
  # once more it goes in.
  finish() { $again "$D" "$O" >/tmp/cut 2>&1; }
  finish || { grep -q "trouble manager" /tmp/cut && say "again: $(tail -1 /tmp/cut)" && finish; } || { [ "$(known)" = $new ] && grep -q "trouble older" /tmp/cut; } || die "it cannot be finished: $(cat /tmp/cut)"
  is $new
done
is $new; say "$old to $new"
if [ $kind = arch ]; then
  say "cut off after pacman made its entry and before the package's own word was written"
  /usr/lib/333/333-install back; is $old
  rm /usr/lib/333/package; mkdir /var/lib/pacman/local/333-standard-$new-1; rm -r /var/lib/pacman/local/333-standard-$old-*
  $update "$D" "$O" >/tmp/cut 2>&1 || die "it cannot be finished: $(cat /tmp/cut)"
  is $new; [ -s /usr/lib/333/package ] || die "the word is still missing"
fi
[ -z "$(find /usr/bin /usr/lib/333 -name '*;*')" ] || die "half-written files stayed: $(find /usr/bin /usr/lib/333 -name '*;*')"
[ "$before" = "$(name)" ] || die "the name changed"

say "back, by root alone, to the one before"
/usr/lib/333/333-install back; is $old
$update "$D"; is $new
refused older $update "$O"

say "a version that does not start gives way to the one that did"
latest $bad; find_new; nano update --lines get >/dev/null
refused unfit $update "$(dirname "$(find $H -name 333-copy.txt -path "*$bad*")")" "$D"
is $new

say "without a password only for the one who chose it, and only this"
PKEXEC_UID=$(id -u sun) /usr/lib/333/333-install auto on
grep -qs '"sun"' /etc/polkit-1/rules.d/49-333-standard-*.rules || die "no rule"
PKEXEC_UID=$(id -u sun) /usr/lib/333/333-install auto off
! ls /etc/polkit-1/rules.d/49-333* 2>/dev/null || die "the rule stayed"

say "nothing of it stays when the package goes, and the name does"
case $kind in rpm) dnf -y -q remove 333-standard >/dev/null ;; deb) apt-get -y -q remove 333-standard >/dev/null ;; arch) pacman -R --noconfirm 333-standard >/dev/null ;; esac
[ ! -e /var/lib/333-standard ] || die "/var/lib/333-standard stayed"
[ "$before" = "$(name)" ] || die "the name changed"
echo "PASSED: $kind"
