#!/bin/sh
# Puts 333-nano on this machine, and does nothing else.
#
#   curl -fsSL https://the333.dev/install.sh | sh
#
# It works out which file fits this machine, fetches that file and the release's SHA256SUMS
# from github.com/needmoretruth/333, refuses unless the two agree, and puts the file at
# ~/.local/bin/333-nano. It starts nothing, installs no service, asks for no password and
# touches no file outside ~/.local/bin. Read it before you run it; it is short on purpose.
#
# FOR TESTING ONLY: THE333_RELEASE_BASE replaces the release address and THE333_VERSION the
# version, so that this script can be run against a directory served on this machine.
# Nobody installing needs them.

set -eu

releases=https://github.com/needmoretruth/333/releases
# Only the real address is held to https. A test base is a server on this machine.
if [ -n "${THE333_RELEASE_BASE:-}" ]; then proto='=http,https'; else proto='=https'; fi

say() { printf '%s\n' "$*"; }
fail() {
  printf '%s\n' "$@" >&2
  exit 1
}

for arg in "$@"; do
  case "$arg" in
    -h | --help)
      say "usage: install.sh"
      say ""
      say "Fetches 333-nano for this machine from the latest release, checks it against that"
      say "release's SHA256SUMS, and puts it at ~/.local/bin/333-nano. It starts nothing."
      exit 0
      ;;
    *) fail "refused  '$arg' is not something this script understands. It takes nothing." ;;
  esac
done

[ -n "${HOME:-}" ] || fail "refused  HOME is not set, so there is no ~/.local/bin to put the file in."

# Which file fits. The names are the ones the release attaches, and nothing else is built.
system=$(uname -s)
machine=$(uname -m)
case "$system" in
  Linux)
    os=linux
    case "$machine" in
      x86_64 | amd64) arch=x86_64 ;;
      aarch64 | arm64) arch=aarch64 ;;
      *) fail "refused  No 333-nano is built for Linux on $machine." ;;
    esac
    # A 64-bit kernel under a 32-bit system: the kernel says aarch64 and nothing on the disk
    # can run a 64-bit program.
    if [ "$arch" = aarch64 ] && [ "$(getconf LONG_BIT 2>/dev/null || echo 64)" = 32 ]; then
      fail "refused  This system is 32-bit, and 333-nano is built for 64-bit ARM only."
    fi
    ;;
  Darwin)
    os=macos
    case "$machine" in
      arm64 | aarch64) arch=aarch64 ;;
      x86_64)
        arch=x86_64
        # A shell running under Rosetta on Apple silicon says x86_64. The chip is still arm64,
        # and the arm64 file is the one that runs without a translator in between.
        if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then arch=aarch64; fi
        ;;
      *) fail "refused  No 333-nano is built for macOS on $machine." ;;
    esac
    ;;
  MINGW* | MSYS* | CYGWIN*)
    fail "refused  This is Windows. Run this in WSL2, or take 333 Standard, which carries 333-nano:" \
      "         https://the333.dev/start"
    ;;
  *) fail "refused  No 333-nano is built for $system." ;;
esac

# Whichever of the two fetchers this system has. Both fail on an HTTP error rather than
# saving the error page under the name of the file.
if command -v curl >/dev/null 2>&1; then
  fetch() { curl --proto "$proto" --tlsv1.2 -fsSL -o "$2" "$1"; }
  latest() { curl --proto "$proto" --tlsv1.2 -fsSLI -o /dev/null -w '%{url_effective}' "$1"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -q -O "$2" "$1"; }
  latest() { wget -q -S --spider "$1" 2>&1 | awk '/^ *[Ll]ocation: /{u=$2} END{print u}'; }
else
  fail "refused  Neither curl nor wget is on this system, so there is nothing to fetch the file with."
fi

# The system's own hashing tool, not one this script carries.
if command -v sha256sum >/dev/null 2>&1; then
  hash_of() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
  hash_of() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
  fail "refused  Neither sha256sum nor shasum is on this system, so the file could not be checked," \
    "         and a file that has not been checked is not installed."
fi

# The file name carries the version, so the latest release is asked which version it is.
if [ -n "${THE333_RELEASE_BASE:-}" ]; then
  base=$THE333_RELEASE_BASE
  version=${THE333_VERSION:?THE333_VERSION goes with THE333_RELEASE_BASE}
else
  tag=$(latest "$releases/latest" | tr -d '\r') || tag=""
  tag=${tag##*/}
  case "$tag" in
    v[0-9]*) version=${tag#v} ;;
    *) fail "refused  Could not find out which release is the latest: $releases/latest" ;;
  esac
  base="$releases/download/$tag"
fi

asset="333-nano-${version}-${arch}-${os}"

work=$(mktemp -d 2>/dev/null || mktemp -d -t 333)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM

say "release  $version, file $asset"

# The sums first, so that a release without them costs one small request rather than a
# download that is then thrown away.
fetch "$base/SHA256SUMS" "$work/SHA256SUMS" ||
  fail "refused  Could not fetch $base/SHA256SUMS. Without it there is nothing to check the" \
    "         file against, and an unchecked file is not installed."

expected=$(awk -v name="$asset" '$2 == name || $2 == "*" name { print tolower($1); exit }' "$work/SHA256SUMS")
[ -n "$expected" ] ||
  fail "refused  SHA256SUMS in this release has no line for $asset, so it is not installed."

say "fetch    $base/$asset"
fetch "$base/$asset" "$work/$asset" ||
  fail "failed   Could not fetch $base/$asset. Nothing was installed."

actual=$(hash_of "$work/$asset" | tr 'A-F' 'a-f')
if [ "$actual" != "$expected" ]; then
  fail "refused  The file that arrived does not match SHA256SUMS, and it was not installed." \
    "         expected $expected" \
    "         arrived  $actual"
fi
say "checked  sha256 $actual, which is what SHA256SUMS says."

bin="$HOME/.local/bin"
dest="$bin/333-nano"
mkdir -p "$bin" || fail "failed   Could not make $bin. Nothing was installed."
# Copied in beside the old one and renamed over it, so a node already running from the old
# file keeps the file it started with, and nobody ever sees a half-written 333-nano.
cp "$work/$asset" "$dest.new" || fail "failed   Could not write $dest.new. Nothing was installed."
chmod 755 "$dest.new" || fail "failed   Could not make $dest.new executable. Nothing was installed."
mv -f "$dest.new" "$dest" || fail "failed   Could not put the file at $dest. Nothing was installed."
say "put      $dest"
say "         Nothing has been started, and nothing here will start on its own."

case ":${PATH:-}:" in
  *":$bin:"*) run=333-nano ;;
  *)
    run="$dest"
    say "path     $bin is not on your PATH, so until it is, the command is the whole path."
    say "         To put it there, add this line to your shell's startup file (~/.profile, or"
    say "         ~/.zshrc on a Mac) and open a new terminal:"
    say "         export PATH=\"\$HOME/.local/bin:\$PATH\""
    ;;
esac

say "next     $run enter   (makes your node and finds the network)"
say "         $run start   (runs it now and every time this machine starts)"
