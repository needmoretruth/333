#!/usr/bin/env bash
# Releases to try an update with (v3/spec/modules.md, section 8): this source with
# keys of its own in the place of 333's, built as version after version and laid out
# as a release server has them. Nothing in the source is there for a test: what runs
# is what ships, with other keys and another number.
#
#   make.sh prepare WORK            a copy of the source with keys made for this test
#   make.sh build WORK VERSION      its programs
#   make.sh as WORK FROM VERSION    the programs of FROM under another number: a
#                                   version that does not start as itself
#   make.sh pack WORK VERSION KIND  an installer: deb, rpm, arch, windows or macos
#   make.sh release WORK VERSION    the signed list of what was packed, on the server
#   make.sh latest WORK VERSION     what the server gives as its newest
#   make.sh serve WORK              the server, at http://127.0.0.1:8333
#
# SPEED="--config ..." is given to every cargo build.
set -euo pipefail
[ $# -ge 2 ] || { sed -n 7,17p "$0"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd) root=$(git -C "$(dirname "$0")" rev-parse --show-toplevel 2>/dev/null || true)
do=$1; mkdir -p "$2"; work=$(cd "$2" && pwd); version=${3:-} other=${4:-}
src=$work/src server=$work/server/releases
exe= ; case $(uname -s) in
  Linux) os=linux ;; Darwin) os=macos ;; *) os=windows exe=.exe ;;
esac
case $(uname -m) in arm64 | aarch64) arch=aarch64 ;; *) arch=x86_64 ;; esac
target=$arch-$os
python=$(command -v python3 || command -v python || true)
sign=$work/n333-sign$exe pack=$work/n333-pack$exe
# shellcheck disable=SC2086
build() { (cd "$src/$1" && shift && cargo build --release --locked ${SPEED:-} "$@"); }

case $do in
prepare)
  rm -rf "$src"; mkdir -p "$src"
  (cd "$root" && git ls-files -co --exclude-standard -z | tar --null -T - -cf -) | tar -xf - -C "$src"
  build v3 -p n333-sign
  cp "$src/v3/target/release/n333-sign$exe" "$sign"
  rm -f "$work"/seed*
  "$sign" keygen "$work/seed" >/dev/null
  "$python" - "$src/v3/crates/modkit/src" "$("$sign" key "$work/seed")" "$("$sign" keys "$work/seed")" <<'PY'
import pathlib, re, sys
at, one, three = sys.argv[1:]
for name, key, said in (("lib.rs", "OFFICIAL_KEY", one), ("keyset.rs", "OFFICIAL_KEYS", three)):
    f = pathlib.Path(at, name)
    new, n = re.subn(r'(pub const %s: Option<&str> = Some\(\s*(?://[^\n]*\n\s*)*)"[^"]*"' % key, lambda m: m[1] + '"' + said.strip() + '"', f.read_text(encoding="utf-8"))
    assert n == 1, name
    f.write_text(new, encoding="utf-8")
PY
  build v3/standard -p n333-pack
  cp "$src/v3/standard/target/release/n333-pack$exe" "$pack"
  ;;
build)
  "$python" - "$src/v3" "$version" <<'PY'
import os, pathlib, re, sys
at, version = pathlib.Path(sys.argv[1]), sys.argv[2]
now = re.search(r'^version = "([^"]+)"', (at / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
for d, dirs, names in os.walk(at):
    dirs[:] = [n for n in dirs if n != "target"]
    for name in {"Cargo.toml", "Cargo.lock"} & set(names):
        f = pathlib.Path(d, name)
        f.write_text(f.read_text(encoding="utf-8").replace(f'version = "{now}"', f'version = "{version}"'), encoding="utf-8")
PY
  build v3 -p n333-nano
  build v3/modules -p n333-mod-update -p n333-plugin-run
  build v3/standard -p n333-standard -p n333-install
  v=$work/$version; rm -rf "$v"; mkdir -p "$v/bin" "$v/modules"
  cp "$src/v3/target/release/333-nano$exe" "$src/v3/standard/target/release/333-standard$exe" "$src/v3/standard/target/release/333-install$exe" "$src/v3/modules/target/release/333-plugin$exe" "$v/bin/"
  cp "$src/v3/modules/target/release/333-mod-update$exe" "$v/modules/333-mod-update-$version-$target"
  "$sign" manifest "$work/seed" "$v/modules" >/dev/null
  ;;
as)
  rm -rf "${work:?}/$other"; mkdir -p "$work/$other"
  cp -R "$work/$version/bin" "$work/$version/modules" "$work/$other/"
  ;;
pack)
  v=$work/$version into=$work/$version/copy/install; mkdir -p "$into"
  case $other in
  deb | rpm | arch)
    rm -rf "$v/out"; mkdir -p "$v/out"
    # In the place of the Tor bridge programs, which nothing here runs.
    mkdir -p "$v/bridges"; for f in lyrebird snowflake-client LICENSE.lyrebird NOTICES.lyrebird; do printf "#!/bin/sh\n" > "$v/bridges/$f"; done
    "$pack" tree "$v/bin" "$v/modules" "$v/bridges" - - "$v/tree"
    if [ "$other" = deb ]; then "$pack" deb "$v/tree" "$version" "$v/out/333.deb"; else "$pack" "$other" "$v/tree" "$version" "$v/out"; fi
    case $other in deb) name=333-standard_amd64.deb ;; rpm) name=333-standard-x86_64.rpm ;; arch) name=333-standard-x86_64.pkg.tar.zst ;; esac
    mv "$v"/out/*333* "$into/$name"
    ;;
  windows)
    "$pack" windows "$v/bin" "$v/modules" - - - "$version" "$v/out" "${ISCC:-C:/Program Files (x86)/Inno Setup 6/ISCC.exe}"
    mv "$v"/out/*setup.exe "$into/333-Standard-windows-x86_64-setup.exe"
    ;;
  macos)
    "$pack" macos "$v/bin" "$v/modules" - - - "$version" "$v/app"
    hdiutil create -volname "333 Standard" -srcfolder "$v/app" -ov -format UDZO "$into/333-Standard-macos-$arch.dmg"
    ;;
  esac
  rm -rf "$v/out" "$v/tree" "$v/bridges" "$v/app"
  ;;
release)
  copy=$work/$version/copy; mkdir -p "$copy/read"
  # The words of the next real release, said of this one.
  sed "s/^version .*/version $version/" "$root/packaging/copy/333-news.txt" > "$copy/read/333-news.txt"
  rm -f "$copy"/333-copy.*
  "$python" - "$copy" "$version" <<'PY'
import hashlib, pathlib, sys, time
at, version = pathlib.Path(sys.argv[1]), sys.argv[2]
said = [f"333-copy 1\nversion {version}\nissued {int(time.time())}\n"]
for f in sorted(p for p in at.rglob("*") if p.is_file()):
    b = f.read_bytes()
    said.append(f"file {len(b)} {hashlib.sha256(b).hexdigest()} {hashlib.sha3_256(b).hexdigest()} {hashlib.blake2s(b).hexdigest()} {f.relative_to(at).as_posix()}\n")
(at / "333-copy.txt").write_bytes("".join(said).encode())
PY
  "$sign" copy "$work/seed" "$copy"
  at=$server/download/v$version; rm -rf "$at"; mkdir -p "$at"
  cp "$copy"/install/* "$copy"/read/* "$copy"/333-copy.* "$at/"
  ;;
latest)
  rm -rf "$server/latest"; mkdir -p "$server/latest"
  cp -R "$server/download/v$version" "$server/latest/download"
  ;;
serve) exec "$python" "$here/serve.py" "$work/server" ;;
*) exit 2 ;;
esac
