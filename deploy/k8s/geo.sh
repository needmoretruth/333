#!/bin/sh
# Keeps the map's IP database current (nodes.yaml, the container geo beside the observer in node-1): DB-IP's free
# "IP to City Lite" (CC BY 4.0; the network page links back to DB-IP as its terms ask), a new edition at the start
# of each month at a URL named by that month. The observer reads it at $top/geo/dbip-city-lite.mmdb (THE333_GEO).
#
# Once an hour: if the copy here is not this month's edition, fetch it, check it whole, and swap it in. A fetch that
# fails leaves the last copy where it is and is tried again the next hour; until a first copy exists the observer
# simply places no node. A new edition also drops the places the observer kept from the old one (places-found.json,
# crates/site/src/observe/geo.rs), so each node is looked up again in the new one.
set -u
top=${OBSERVATION:-/observation}
dir=$top/geo db=$top/geo/dbip-city-lite.mmdb
say() { printf '333-geo: %s\n' "$*"; }
mkdir -p "$dir"

# fetch EDITION (YYYY-MM): download, check and install it; fails without touching the copy in use.
fetch() {
  url="https://download.db-ip.com/free/dbip-city-lite-$1.mmdb.gz"
  rm -f "$dir/.new.gz" "$dir/.new"
  curl -fsSL --max-time 900 -o "$dir/.new.gz" "$url" || { say "$url could not be fetched"; return 1; }
  # gzip checks the whole stream; the MaxMind DB metadata marker sits in the file's last 128 KiB.
  if ! gzip -dc "$dir/.new.gz" >"$dir/.new" || ! tail -c 131072 "$dir/.new" | grep -qa 'MaxMind\.com'; then
    say "$url is not a whole MaxMind DB file"
    rm -f "$dir/.new.gz" "$dir/.new"
    return 1
  fi
  rm -f "$dir/.new.gz"
  chmod 0644 "$dir/.new" && mv -f "$dir/.new" "$db" && printf '%s\n' "$1" >"$dir/EDITION"
  rm -f "$top/places-found.json"
  say "installed the $1 edition"
}

while :; do
  month=$(date -u +%Y-%m)
  have=$(cat "$dir/EDITION" 2>/dev/null || true)
  if [ "$have" != "$month" ]; then
    # Early on the 1st the new edition may not be out yet: with no copy at all, last month's is better than none.
    fetch "$month" || { [ -s "$db" ] || fetch "$(date -u -d "$(date -u +%Y-%m-15) -1 month" +%Y-%m)"; } || true
  fi
  sleep 3600
done
