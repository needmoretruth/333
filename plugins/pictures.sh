#!/usr/bin/env bash
# Takes the pictures the cards of needmoretruth's plugins show, in English and in Korean, from
# the app itself: `plugins/*/pictures/first.*.png`. Run it when the look of the app changed,
# before the tag, for the pictures are signed with the plugins.
#
#   plugins/pictures.sh APP [OUT]
#
# APP is a folder as a package installs it: 333-standard, 333-nano, 333-plugin, modules/.
# OUT takes the place of `plugins/` for a look first. It runs in a network of its own with
# nothing outside, so no node of a picture is ever seen. KEY is the source key the modules of
# APP are signed with, where it is not 333's own. Needs unshare, Xvfb, xdotool,
# ImageMagick and python3.
set -Eeuo pipefail
[ $# -ge 1 ] || { sed -n 6p "$0"; exit 2; }
if [ -z "${ALONE:-}" ]; then
  ALONE=1 exec unshare --user --map-root-user --net --mount --pid --fork --kill-child --mount-proc "$0" "$@"
fi
app=$(realpath "$1") root=$(realpath "$(dirname "$0")/..") out=$(realpath -m "${2:-$root/plugins}")
# Nor through a program of this computer: a name asked of its resolver would go out.
mount -t tmpfs none /run
[ -z "$(ip -o route)" ] || { echo "this network has a way out" >&2; exit 1; }
trap 'echo "stopped at line $LINENO" >&2; tail -n 20 "${work:-/dev/null}/log" >&2' ERR
ip link set lo up
work=$(mktemp -d) screen=:$((RANDOM % 400 + 100)) 
x=
trap 'kill "$x" 2>/dev/null; rm -rf "$work"' EXIT
export HOME=$work TZ=Asia/Seoul DISPLAY=$screen LIBGL_ALWAYS_SOFTWARE=1
unset WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR
Xvfb "$screen" -screen 0 1600x800x24 -nolisten tcp >/dev/null 2>&1 &
x=$!
sleep 2

# on HOME PLUGIN: the plugin is on there, read from its folder, so no key is needed.
on() {
  mkdir -p "$1/plugins/open"
  "$app/333-plugin" pack "$root/plugins/$2" "$work/$2.333plugin" >>"$work/log"
  "$app/333-plugin" open "$work/$2.333plugin" "$1/plugins/open/$2" >>"$work/log"
  printf '[[plugin]]\nid = "%s"\non = true\nmaking = "%s"\n' "$2" "$root/plugins/$2" >"$1/plugins/list.toml"
}

# take HOME PLUGIN LANGUAGE [WORDS]: the window of that home, once it has settled.
take() {
  local home=$1 plugin=$2 lang=$3 to win= p size=1240x620
  shift 3
  # The list at the left of Anon needs a taller window.
  [ "$plugin" = anon ] && size=1480x740
  to=$out/$plugin/pictures/first.$lang.png
  "$app/333-standard" --home "$home" --nano "$app/333-nano" --no-start --lang "$lang" --theme dark --size "$size" "$@" >>"$work/log" 2>&1 &
  p=$!
  for _ in $(seq 90); do
    win=$(xdotool search --name '333 Standard' 2>/dev/null | tail -n 1) && [ -n "$win" ] && break
    sleep 1
  done
  [ -n "$win" ] || { cat "$work/log" >&2; exit 1; }
  xdotool windowmove "$win" 0 0 mousemove 1590 790
  sleep "${SETTLE:-15}"
  # The question about notices is answered, and the letter opened.
  if [ "$plugin" = letters ]; then
    for at in "350 330" "396 205"; do
      xdotool mousemove $at
      sleep 0.5
      xdotool click 1
      sleep 2
    done
    xdotool mousemove 1590 790
    sleep 1
  fi
  mkdir -p "$(dirname "$to")"
  import -window "$win" -resize 1240x620 -strip "$to"
  kill "$p"
  wait "$p" 2>/dev/null || true
  echo "$to $(identify -format '%wx%h' "$to")"
}

# Anon and Light: the first screen of a node among 30,000, which a stand-in tells of.
for plugin in anon light; do
  home=$work/$plugin
  mkdir -m 700 "$home"
  on "$home" "$plugin"
  python3 -I "$root/plugins/stand-in-node.py" "$home" "$plugin" &
  sleep 3
  for lang in en ko; do take "$home" "$plugin" "$lang"; done
done

# Letters: two nodes that write to each other.
nano() { local who=$1; shift; "$app/333-nano" --home "$work/$who" "$@" 2>&1; }
name() { nano "$1" status | sed -n 's/^\(333[^ ]*\) .*you$/\1/p' | head -n 1; }
alone=(--epoch-seconds 20 --no-nearby --no-mainline)
for lang in en ko; do
  a=a-$lang b=b-$lang
  if [ $lang = en ]; then
    port=3340 friend=Mina asked='Still up? The next round is at five.' said='I am. This computer goes off soon, but letters come when it is back on.'
  else
    port=3350 friend=민아 asked='아직 안 주무세요? 다음 회차가 다섯 시예요.' said='깨어 있어요. 컴퓨터는 곧 끄지만 편지는 다시 켤 때 받아요.'
  fi
  printf 333 >"$work/333.txt"
  nano "$a" "${alone[@]}" --listen 127.0.0.1:$port begin "$work/333.txt" >>"$work/log"
  nano "$a" start >>"$work/log"
  invite=$(nano "$a" invite | grep -o '333[0-9a-f]*@[0-9.:]*' | head -n 1)
  genesis=$(sed -n 's/^genesis //p' "$work/$a/settings")
  nano "$b" "${alone[@]}" --genesis "$genesis" --listen 127.0.0.1:$((port + 1)) join "$invite" >>"$work/log"
  nano "$b" start >>"$work/log"
  for who in "$a" "$b"; do
    mail=$(find "$app/modules" -name '333-mod-mail-*' ! -name '*.sig' | head -n 1)
    [ -z "${KEY:-}" ] || nano "$who" module source add http://localhost "$KEY" >>"$work/log"
    nano "$who" module add "$mail" >>"$work/log"
    nano "$who" module set mail wait 2 >>"$work/log" || true
  done
  # sent FROM TO TEXT: written, and there.
  sent() {
    local to
    to=$(name "$2")
    for _ in $(seq 30); do nano "$1" mail send "$to" "$3" >>"$work/log" && break; sleep 3; done
    for _ in $(seq 40); do nano "$2" mail read | grep -qF "$3" && return; sleep 3; done
    tail -n 20 "$work/log" >&2
    exit 1
  }
  sent "$b" "$a" "$asked"
  sent "$a" "$b" "$said"
  nano "$a" mail call "$(name "$b")" "$friend" >>"$work/log"
  sleep 10
  on "$work/$a" letters
  take "$work/$a" letters "$lang" --page letters
  for who in "$a" "$b"; do nano "$who" stop >>"$work/log" || true; done
done
