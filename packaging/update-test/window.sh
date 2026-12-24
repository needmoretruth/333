#!/usr/bin/env bash
# The way a person goes, on a desk of its own (Containerfile.fedora) with no network:
# 0.333.98 is installed and open, says 0.333.99 is out, its button is pressed, the
# system's own password window is answered, and the new window opens with the same name.
#
#   window.sh WORK IMAGE PICTURES
#
# The desk stays for a look around; `podman rm -f 333-desk` takes it away.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) work=$(cd "$1" && pwd) image=$2; mkdir -p "$3"; out=$(cd "$3" && pwd)
desk=333-desk
box() { podman exec "$desk" bash -c "$1"; }
podman rm -f "$desk" >/dev/null 2>&1 || true
podman run -d --name "$desk" --systemd=always --cap-add=SYS_ADMIN --security-opt label=disable --network none \
  -v "$work:/w:ro" -v "$here:/t:ro" -v "$out:/out" "$image" /sbin/init >/dev/null
sleep 3
podman exec -i "$desk" bash -s <<'IN'
set -e
ip link set lo up 2>/dev/null || true
useradd -m sun; echo sun:333 | chpasswd 2>/dev/null; usermod -aG wheel sun
printf 'auth sufficient pam_permit.so\naccount sufficient pam_permit.so\nsession required pam_systemd.so\n' > /etc/pam.d/desk
rpm -U --nosignature /w/server/releases/download/v0.333.98/*.rpm
cp -R /w/server /srv/333; cd /srv/333/releases; rm -rf latest; mkdir latest; cp -R download/v0.333.99 latest/download
systemd-run --unit=server -q python3 /t/serve.py /srv/333
H=/home/sun/.333-nano; sun="runuser -u sun -- env HOME=/home/sun"
$sun mkdir -m 700 $H; $sun 333-nano --home $H enter --direct >/dev/null
echo 'mod.update.mirror http://127.0.0.1:8333/releases/latest/download' >> $H/settings
(cd $H && find identities* backup* -type f -exec sha256sum {} + | sort) > /tmp/name
cat > /tmp/session.sh <<'S'
export DISPLAY=:9 LANG=C.UTF-8
Xvfb :9 -screen 0 1280x960x24 & sleep 1
systemctl --user import-environment DISPLAY
openbox & dunst & /usr/libexec/polkit-mate-authentication-agent-1 & sleep 2
333-standard; sleep infinity
S
# A session of its own: polkit shows its window only to one.
systemd-run --unit=desk -q --uid=sun -p PAMName=desk -p StandardInput=null -E XDG_SESSION_TYPE=x11 -E XDG_SESSION_CLASS=user -E HOME=/home/sun bash /tmp/session.sh
IN
shot() { box "DISPLAY=:9 import -window root /out/$1.png"; }
window() { box 'DISPLAY=:9 xdotool search --name "^333 Standard$" | tail -1'; }
for _ in $(seq 60); do box 'grep -q "found 0.333.99" /home/sun/.333-nano/modules/update/app/state 2>/dev/null' && break; sleep 1; done
sleep 4; shot 1-found
# The main button stands at the window's foot, at its right end.
box "export DISPLAY=:9; eval \$(xdotool getwindowgeometry --shell $(window)); xdotool mousemove \$((X + WIDTH - 60)) \$((Y + HEIGHT - 42)) click 1"
sleep 0.5; shot 2-pressed
# By the window itself: a word looked for with `pgrep -f` is also in the line that looks.
for _ in $(seq 120); do box 'DISPLAY=:9 xdotool search --name "^Authenticate$" >/dev/null' && break; sleep 0.5; done
sleep 1; shot 3-password
box 'DISPLAY=:9 xdotool type 333; DISPLAY=:9 xdotool key Return'
for _ in $(seq 120); do box 'rpm -q 333-standard | grep -q 0.333.99 && [ -e /home/sun/.333-nano/modules/update/app/opened ]' && break; sleep 0.5; done
sleep 1; shot 4-new
box 'rpm -q 333-standard; rpm -q 333-standard | grep -q 0.333.99 && cd /home/sun/.333-nano && find identities* backup* -type f -exec sha256sum {} + | sort | cmp - /tmp/name && pgrep -a 333-standard' && echo "PASSED: the window"
