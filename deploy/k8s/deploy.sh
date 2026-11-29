#!/bin/sh
# The deploy job (site.yaml, every five minutes): 333-site deploy, the same program the systemd timer in packaging/site runs, on
# the clone and the releases of this namespace's volumes. The first run on a new cluster has no release yet: it
# clones main and builds the deploy program itself once. The build stays in the clone's target/ (on the work volume),
# where 333-site deploy takes the binaries from.
set -eu
[ -d /work/repo/.git ] || git clone --quiet https://github.com/needmoretruth/333 /work/repo
bin=/releases/current/333-site
if [ ! -x "$bin" ]; then
  cargo build --quiet --release --locked -p n333-site --manifest-path /work/repo/Cargo.toml
  bin=/work/repo/target/release/333-site
fi
# --listen is the Service's fixed address (site.yaml): deploy asks it for the home page after the switch.
exec "$bin" deploy --repo /work/repo --releases /releases --unit site --listen 10.43.10.82:8080
