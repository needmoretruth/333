#!/usr/bin/env bash
# The Fedora package, from linux-tree.sh's folder.
# Usage: rpm.sh <tree> <version> <output folder>
set -euo pipefail

tree=$(cd "$1" && pwd)
version=$2
out=$3
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$out"
rpmbuild -bb --quiet \
  --define "_topdir $work" \
  --define "_tree $tree" \
  --define "_version $version" \
  --define "_rpmdir $(cd "$out" && pwd)" \
  --define "_build_name_fmt %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" \
  "$here/333-standard.spec"
