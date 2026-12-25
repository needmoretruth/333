#!/bin/sh
# Puts the 333 Standard this file lies beside among your apps, for you alone:
#
#   sh install.sh
#
# The app goes to ~/.local/share/333-standard, with an entry in the desktop's
# menu. It asks for no password and needs no internet. Run again from a newer
# app, it takes the older one's place; your 333 itself (~/.333-nano) stays as it
# is. To take the app away, use the end of its settings, or run
# ~/.local/share/333-standard/333-nano uninstall
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
data=${XDG_DATA_HOME:-$HOME/.local/share}
to=$data/333-standard

for p in 333-standard 333-nano modules/333-manifest.txt; do
  if [ ! -f "$here/$p" ]; then
    echo "install.sh: $here/$p is missing. Unpack the whole file you were given first." >&2
    exit 1
  fi
done

mkdir -p "$data"
if [ "$here" != "$(CDPATH='' cd -- "$to" 2>/dev/null && pwd -P || :)" ]; then
  # Whole under another name first: cut short, the app there stays as it was.
  rm -rf -- "$to.new"
  mkdir -- "$to.new"
  for p in 333-standard 333-nano 333-plugin lyrebird snowflake-client install.sh 333-standard.png modules esp32 plugins licenses; do
    if [ -e "$here/$p" ]; then cp -R -- "$here/$p" "$to.new/"; fi
  done
  # The signed list that came with it, for whoever gets the app from here.
  for p in 333-app.txt 333-app.sig; do
    if [ -f "$here/$p" ]; then cp -- "$here/$p" "$to.new/"; elif [ -f "$here/../$p" ]; then cp -- "$here/../$p" "$to.new/"; fi
  done
  rm -rf -- "$to.old"
  if [ -e "$to" ]; then mv -- "$to" "$to.old"; fi
  mv -- "$to.new" "$to"
  rm -rf -- "$to.old"
fi
for p in 333-standard 333-nano 333-plugin lyrebird snowflake-client; do
  if [ -f "$to/$p" ]; then chmod 755 "$to/$p"; fi
done

if [ -f "$to/333-standard.png" ]; then
  icons=$data/icons/hicolor/256x256/apps
  mkdir -p "$icons"
  cp -- "$to/333-standard.png" "$icons/333-standard.png"
fi
mkdir -p "$data/applications"
# In a desktop entry a quoted path escapes these four signs.
exec_path=$(printf '%s' "$to/333-standard" | sed 's/[\\"$`]/\\\\&/g; s/%/%%/g')
cat > "$data/applications/333-standard.desktop" <<END
[Desktop Entry]
Type=Application
Name=333 Standard
Comment=Run a 333 node and see whether it is in touch
Comment[ko]=333 노드 실행과 연결 상태
Comment[de]=Einen 333-Knoten betreiben und sehen, ob er verbunden ist
Comment[es]=Usa un nodo de 333 y mira si está conectado
Comment[eo]=Funkciigu nodon de 333 kaj vidu, ĉu ĝi estas konektita
Comment[fr]=Faire tourner un nœud 333 et voir s’il est connecté
Comment[ru]=Узел 333 на этом компьютере и его связь с другими
Comment[ja]=333のノードを動かし、つながり具合を見る
Comment[zh_CN]=运行 333 节点，查看连接状态
Comment[zh_TW]=執行 333 節點，查看連線狀態
Comment[zh_HK]=執行 333 節點，查看連線狀態
Exec="$exec_path"
Icon=333-standard
Terminal=false
Categories=Network;
StartupWMClass=333-standard
END
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database "$data/applications" >/dev/null 2>&1 || :; fi

echo "333 Standard is among your apps now. It can also be opened from $to/333-standard"
