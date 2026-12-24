//! `333-site observe`: the site's v3 node, written down for the public pages.
//!
//! Run by the node's owner (the site process cannot enter the node's home), every
//! 15 seconds, from a timer. One run asks the running node over its local API
//! (`status`, `nodes`, `invite`, and `tags` where it has them) and replaces `--out`
//! atomically, readable by everybody.
//!
//! WHAT IT NEVER DOES. Open the node's seed or anything else in its home but the
//! socket; publish an address. A node's stated address is turned into a country
//! and whole degrees (`geo`) and dropped. Holder lines are drawn only to nodes that
//! state an address themselves: the holders of a key are the nodes whose routing
//! ids (a hash of their address) lie nearest it, so a line to a node that states
//! none would tell something about where it runs.
//!
//! # The file (`format` 2)
//!
//! Fields are only ever added while `format` is 2.
//!
//! ```text
//! {
//!   "format": 2,
//!   "as_of": <ms since 1970, when this was written>,
//!   "epoch": <the node's current epoch>, "net": <epoch length, seconds>,
//!   "epoch_ends": <ms since 1970 when that epoch ends>,
//!   "running": <did the node answer>,
//!   "site_node": <the oldest node the site's process runs> | null,
//!   "invitation": <what `333-nano join` takes> | null,
//!   "genesis": <the network's first node> | null,
//!   "counts": { "believers", "praying", "exact", "estimate", "held", "watched", "limit" },
//!   "nodes": [{
//!     "id", "created": <epoch> | null, "site": <run by the site's process>,
//!     "seen", "present", "absent": <epochs>, "believer", "praying",
//!     "duplicity", "rotated": <epoch> | null,
//!     "group": <the key's mark, only when the identity runs more than one node>,
//!     "threes": <how many hex 3s its name's hash starts with, spec/stable.md 4.4>
//!               (only when the node says),
//!     "reach": "direct" | "door" | "tor" | "none", "country": <ISO code> | null,
//!     "holders": [<id>]
//!   }],                                     oldest first
//!   "places": [{ "lon", "lat", "n" }],     whole degrees, added up
//!   "countries": [{ "c", "n" }],           most first
//!   "tags": <the spread of tags, spec/stable.md 11.5> | null
//! }
//! ```
//!
//! While the node does not answer, the last file's nodes and counts are kept with
//! `running` false. The first run in a new epoch also writes one line about the
//! epoch that ended into the history beside the file (see [`crate::history`]).

mod control;
mod geo;
mod read;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use n333_core::epoch::unix_now_millis;
use serde::Serialize;
use serde_json::Value;

use crate::{atomic, history};

/// Which shape of file this writes.
pub(crate) const FORMAT: u64 = 2;

/// The main network's epoch, for a file written before any node answered.
const MAIN_EPOCH_SECONDS: u64 = 19_980;

/// The file is public: the site reads it, and so may anybody on the machine.
const OUT_MODE: u32 = 0o644;

/// What `observe` is told.
#[derive(clap::Args)]
pub(crate) struct Args {
    /// The node's home, where its `control.sock` is. Nothing else in it is read.
    #[arg(long)]
    node: PathBuf,
    /// Where the observation goes.
    #[arg(long)]
    out: PathBuf,
    /// A MaxMind DB file that places IP addresses (DB-IP's "IP to City Lite").
    /// Without it no node is placed on the map.
    #[arg(long, env = "THE333_GEO")]
    geo: Option<PathBuf>,
    /// The invitation pages give out, with the site's host name rather than its IP
    /// address. Wins over the node's own `invite`, which is used only when it names
    /// a host or an onion: the site never shows an IP address. Empty is unset.
    #[arg(long, env = "THE333_INVITATION")]
    invitation: Option<String>,
}

/// The file, as documented above.
#[derive(Serialize)]
struct Observation {
    format: u64,
    as_of: u64,
    epoch: u64,
    net: u64,
    epoch_ends: u64,
    running: bool,
    site_node: Option<String>,
    invitation: Option<String>,
    genesis: Option<String>,
    counts: read::Counts,
    nodes: Vec<Node>,
    places: Vec<Place>,
    countries: Vec<Country>,
    tags: Option<read::Tags>,
}

/// One node, as documented above.
#[derive(Serialize)]
struct Node {
    id: String,
    created: Option<u64>,
    site: bool,
    seen: u64,
    present: u64,
    absent: u64,
    believer: bool,
    praying: bool,
    duplicity: bool,
    rotated: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    threes: Option<u64>,
    reach: geo::Reach,
    country: Option<String>,
    holders: Vec<String>,
}

/// Nodes at one whole degree.
#[derive(Serialize)]
struct Place {
    lon: i32,
    lat: i32,
    n: u64,
}

/// Nodes in one country.
#[derive(Serialize)]
struct Country {
    c: String,
    n: u64,
}

/// Observe once and write the file.
///
/// # Errors
/// Fails if the file cannot be written. A node that does not answer is written down
/// as not running rather than stopping the page from updating.
pub(crate) fn run(args: &Args) -> anyhow::Result<()> {
    let previous = std::fs::read(&args.out).ok();
    let now_ms = unix_now_millis();
    let mut finder = geo::Finder::new(args.geo.as_deref(), &args.out);
    let bytes = match observe(&args.node, args.invitation.as_deref(), &mut finder, now_ms) {
        Some(observation) => {
            finder.keep();
            serde_json::to_vec(&observation).context("writing the observation as JSON")?
        }
        None => kept_while_down(previous.as_deref(), now_ms),
    };
    if let (Some(previous), Some(epoch)) = (previous, epoch_of(&bytes)) {
        remember(&args.out, &previous, epoch);
    }
    atomic::write(&args.out, &bytes, OUT_MODE)
        .with_context(|| format!("writing {}", args.out.display()))
}

/// Whether an invitation (`pin@host:port`) gives its host as an IP address.
fn names_an_ip(invitation: &str) -> bool {
    let at = invitation.rsplit_once('@').map_or(invitation, |(_, at)| at);
    let host = at.rsplit_once(':').map_or(at, |(host, _)| host);
    host.trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok()
}

/// What the node at `home` says at `now_ms`, or `None` if it does not answer.
fn observe(
    home: &Path,
    invitation: Option<&str>,
    finder: &mut geo::Finder,
    now_ms: u64,
) -> Option<Observation> {
    let status = read::status(&control::ask(home, "status")?);
    let drawn = control::ask(home, "nodes")
        .map(|a| read::nodes(&a))
        .unwrap_or_default();
    let tags = control::ask(home, "tags").and_then(|a| read::tags(&a));
    let invitation = invitation
        .filter(|i| !i.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| {
            let said = control::ask(home, "invite")?;
            let text = said.lines().find_map(|l| l.strip_prefix("invite "))?.trim();
            (text != "-" && !names_an_ip(text)).then(|| text.to_owned())
        });
    let net = status.net.unwrap_or(MAIN_EPOCH_SECONDS).max(1);
    let epoch = status.epoch.unwrap_or(now_ms / 1000 / net);
    let mut owners: BTreeMap<&str, usize> = BTreeMap::new();
    for identity in &status.identities {
        *owners.entry(identity.owner.as_str()).or_default() += 1;
    }
    let stated = |id: &str| drawn.get(id).is_some_and(|d| d.address.is_some());
    let watched: BTreeMap<&str, ()> = status
        .identities
        .iter()
        .map(|i| (i.id.as_str(), ()))
        .collect();
    let mut nodes = Vec::with_capacity(status.identities.len());
    let mut spots = Vec::new();
    for identity in &status.identities {
        let d = drawn.get(&identity.id).cloned().unwrap_or_default();
        let reach = geo::reach(d.address.as_deref(), d.door);
        let spot = match (reach, &d.address) {
            (geo::Reach::Direct, Some(address)) => finder.place(address),
            _ => None,
        };
        let many = owners.get(identity.owner.as_str()).copied().unwrap_or(0) > 1;
        nodes.push(Node {
            id: identity.id.clone(),
            created: d.created,
            site: identity.local,
            seen: identity.seen,
            present: identity.present,
            absent: identity.absent,
            believer: identity.standing,
            praying: identity.now,
            duplicity: identity.duplicity,
            rotated: identity.rotated,
            group: many.then(|| identity.owner.clone()),
            threes: identity.threes,
            reach,
            country: spot.as_ref().map(|s| s.country.clone()),
            holders: keepers(identity, d.holders, &status.identities)
                .into_iter()
                .filter(|h| watched.contains_key(h.as_str()) && stated(h))
                .collect(),
        });
        spots.extend(spot);
    }
    nodes.sort_by(|a, b| {
        (a.created.unwrap_or(u64::MAX), &a.id).cmp(&(b.created.unwrap_or(u64::MAX), &b.id))
    });
    let (places, countries) = added_up(&spots);
    let site_node = nodes.iter().find(|n| n.site).map(|n| n.id.clone());
    Some(Observation {
        format: FORMAT,
        as_of: now_ms,
        epoch,
        net,
        epoch_ends: (epoch + 1).saturating_mul(net).saturating_mul(1000),
        running: true,
        site_node,
        invitation,
        genesis: status.genesis,
        counts: status.counts,
        nodes,
        places,
        countries,
        tags,
    })
}

/// The nodes that keep the prayer of `of`: those its pushes go to by this node's table
/// (`table`), which never names this node itself, and what this node saw: it keeps the
/// prayer of every other that prays, and the others said that they took its own.
fn keepers(of: &read::Identity, table: Vec<String>, all: &[read::Identity]) -> Vec<String> {
    let seen = all
        .iter()
        .filter(|other| other.id != of.id && ((of.now && other.local) || (of.local && other.took)));
    let mut out = table;
    for other in seen {
        if !out.contains(&other.id) {
            out.push(other.id.clone());
        }
    }
    out
}

/// Places added up per whole degree, and countries, most first.
fn added_up(spots: &[geo::Spot]) -> (Vec<Place>, Vec<Country>) {
    let mut at: BTreeMap<(i32, i32), u64> = BTreeMap::new();
    let mut by_country: BTreeMap<&str, u64> = BTreeMap::new();
    for spot in spots {
        *at.entry((spot.lon, spot.lat)).or_default() += 1;
        *by_country.entry(spot.country.as_str()).or_default() += 1;
    }
    let places = at
        .into_iter()
        .map(|((lon, lat), n)| Place { lon, lat, n })
        .collect();
    let mut countries: Vec<Country> = by_country
        .into_iter()
        .map(|(c, n)| Country { c: c.to_owned(), n })
        .collect();
    countries.sort_by(|a, b| b.n.cmp(&a.n).then_with(|| a.c.cmp(&b.c)));
    (places, countries)
}

/// The last file again with `running` false and the time and epoch of now, or a
/// file that says only that, when the node does not answer.
fn kept_while_down(previous: Option<&[u8]>, now_ms: u64) -> Vec<u8> {
    let mut kept = previous
        .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
        .filter(|v| v.get("format").and_then(Value::as_u64) == Some(FORMAT))
        .unwrap_or_else(|| serde_json::json!({ "format": FORMAT, "nodes": [] }));
    let net = kept
        .get("net")
        .and_then(Value::as_u64)
        .unwrap_or(MAIN_EPOCH_SECONDS)
        .max(1);
    let epoch = now_ms / 1000 / net;
    if let Some(fields) = kept.as_object_mut() {
        fields.insert("as_of".to_owned(), now_ms.into());
        fields.insert("epoch".to_owned(), epoch.into());
        fields.insert("net".to_owned(), net.into());
        fields.insert("epoch_ends".to_owned(), ((epoch + 1) * net * 1000).into());
        fields.insert("running".to_owned(), false.into());
    }
    kept.to_string().into_bytes()
}

/// The epoch a file as written is in.
fn epoch_of(bytes: &[u8]) -> Option<u64> {
    serde_json::from_slice::<Value>(bytes)
        .ok()?
        .get("epoch")?
        .as_u64()
}

/// Write down the epoch the previous observation was made in, if it has ended. A
/// failure is logged and goes no further: the history is worth less than the page's
/// view of now.
fn remember(out: &Path, previous: &[u8], epoch: u64) {
    let Some(sample) = history::ended(previous, epoch) else {
        return;
    };
    let path = history::beside(out);
    if let Err(error) = history::record(&path, &sample) {
        tracing::warn!(
            "epoch {} could not be added to {}: {error}",
            sample.epoch,
            path.display()
        );
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::os::unix::net::UnixListener;

    use super::*;

    /// A node that answers the local API from fixed answers, as many times as asked.
    fn fake_node(home: &Path, answers: BTreeMap<&'static str, &'static str>) {
        let listener = UnixListener::bind(home.join("control.sock")).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut asked = [0u8; 64];
                let n = stream.read(&mut asked).unwrap_or(0);
                let request = String::from_utf8_lossy(&asked[..n]).trim().to_owned();
                let answer = answers
                    .get(request.as_str())
                    .copied()
                    .unwrap_or("error unknown request\n");
                let _ = stream.write_all(format!("api 1\n{answer}").as_bytes());
            }
        });
    }

    #[test]
    fn a_v3_node_is_written_down_without_addresses_and_kept_while_down() {
        let base = std::env::temp_dir().join(format!("n333-site-observe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("node");
        std::fs::create_dir_all(&home).unwrap();
        let out = base.join("network.json");
        fake_node(
            &home,
            BTreeMap::from([
                (
                    "status",
                    "now 2000\nepoch 100\nnet 20\ngenesis 3331g\nwatched 3\nlimit 3000\nexact 1\ncounts 1\nbelievers 2\npraying 3\n\
                     identity 3331g local=1 seen=60 present=59 absent=1 standing=1 now=1 reachable=1 duplicity=0 rotated=- owner=000000000000000a\n\
                     identity 3331h local=0 seen=30 present=30 absent=0 standing=1 now=1 reachable=0 duplicity=0 rotated=- owner=000000000000000b threes=6 took=1\n\
                     identity 3331i local=0 seen=2 present=1 absent=1 standing=0 now=1 reachable=0 duplicity=0 rotated=- owner=000000000000000b\n",
                ),
                (
                    "nodes",
                    "net 20\nnode 3331g created=40 key=00 address=192.0.2.7:3333 door=0 holders=3331i\n\
                     node 3331h created=70 key=01 address=xyz.onion:3333 door=0 holders=\n\
                     node 3331i created=98 key=02 address=- door=0 holders=3331g,3331h\n",
                ),
                ("invite", "invite 3331g@192.0.2.7:3333\n"),
            ]),
        );
        let args = Args {
            node: home.clone(),
            out: out.clone(),
            geo: None,
            invitation: None,
        };
        run(&args).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(!text.contains("192.0.2"), "no IP address anywhere: {text}");
        let written: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(written["format"], 2);
        assert_eq!(
            (written["epoch"].as_u64(), written["net"].as_u64()),
            (Some(100), Some(20))
        );
        assert_eq!(written["counts"]["believers"], 2);
        assert_eq!(written["site_node"], "3331g");
        assert_eq!(written["invitation"], Value::Null);
        let nodes = written["nodes"].as_array().unwrap();
        assert_eq!(nodes[0]["id"], "3331g");
        assert_eq!(nodes[1]["reach"], "tor");
        assert_eq!(nodes[2]["reach"], "none");
        assert_eq!(nodes[2]["group"], "000000000000000b");
        assert!(nodes[0].get("group").is_none());
        assert_eq!(nodes[1]["threes"], 6);
        assert!(nodes[0].get("threes").is_none());
        // 3331i states no address, so no line is drawn to it; 3331h said that it took
        // the prayer of this node, which keeps those of the others.
        assert_eq!(nodes[0]["holders"], serde_json::json!(["3331h"]));
        assert_eq!(nodes[1]["holders"], serde_json::json!(["3331g"]));
        assert_eq!(nodes[2]["holders"], serde_json::json!(["3331g", "3331h"]));
        assert_eq!(written["tags"], Value::Null);
        assert!(names_an_ip("3331g@[2001:db8::1]:3333"));
        assert!(!names_an_ip("3331g@the333.dev:3333"));

        std::fs::remove_file(home.join("control.sock")).unwrap();
        run(&args).unwrap();
        let down: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        assert_eq!(down["running"], false);
        assert_eq!(down["nodes"].as_array().unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(&base);
    }
}
