//! The engine's part of the local API's `status` answer (spec/stable.md 10):
//! one `key value` line each, then one `identity` line per watched node.

use crate::node::Node;
use n333_engine::JoinFailure;

/// The answer to `status` in the local API (the engine's part).
#[must_use]
pub fn status_lines(engine: &Node) -> String {
    let s = engine.status();
    let mut out = format!("now {}\nepoch {}\nnet {}\n", s.now, s.epoch, s.net);
    out.push_str(&format!("genesis {}\nactive {}\nwatched {}\nlimit {}\n", s.genesis.map_or("-".into(), |g| g.text()), s.active, s.watched, s.limit));
    out.push_str(&format!("file {}\njoining {}\nbytes-per-identity {}\n", u8::from(s.file), u8::from(s.joining), s.bytes_per_identity));
    if let Some(r) = s.refused {
        let why = match r {
            JoinFailure::Pin => "pin",
            JoinFailure::Genesis => "genesis",
            JoinFailure::NoNetwork => "no-network",
        };
        out.push_str(&format!("refused {why}\n"));
    }
    out.push_str(&format!(
        "neighbours {}\ndht-nodes {}\ntook-leaf {}\ntook-leaf-before {}\n",
        s.neighbours.len(),
        s.dht_nodes,
        s.took_leaf,
        s.took_leaf_before
    ));
    if let Some(at) = s.took_leaf_at {
        out.push_str(&format!("took-leaf-at {at}\n"));
    }
    out.push_str(&format!("address {}\n", engine.listen().unwrap_or("-")));
    if let Some(sw) = engine.switch() {
        out.push_str(&format!("switch {} {}\n", sw.epoch, sw.suite.number()));
    }
    let age = |t: Option<u64>| t.map_or_else(|| "-".into(), |t| s.now.saturating_sub(t).to_string());
    out.push_str(&format!("contact-age {}\nreached-age {}\n", age(s.last_contact), age(s.last_reached)));
    if let Some(before) = &s.stated_before {
        out.push_str(&format!("stated-address {}\n", before.as_deref().unwrap_or("-")));
    }
    out.push_str(&format!("estimate {}\nheld {}\nexact {}\n", s.estimate.present, s.estimate.held, u8::from(s.estimate.exact)));
    // The official counts, counts version 1 (spec/stable.md 8).
    out.push_str(&format!("counts 1\nbelievers {}\npraying {}\n", s.counts.believers, s.counts.present));
    out.push_str(&crate::serving::served_line(engine));
    for (source, n) in &s.first_contacts {
        out.push_str(&format!("first-contacts {} {n}\n", format!("{source:?}").to_lowercase()));
    }
    out.push_str(&identity_lines(&s.identities));
    out.push_str(&ahead_lines(engine));
    out.push_str(&format!("retired {}\n", s.retired));
    out.push_str(&crate::tags::tag_lines(engine, STATUS_TAGS));
    out
}

/// One `identity` line per watched node (spec/stable.md 10).
fn identity_lines(identities: &[n333_engine::IdentityStatus]) -> String {
    let mut out = String::new();
    for m in identities {
        out.push_str(&format!(
            "identity {} local={} seen={} present={} absent={} standing={} now={} reachable={} duplicity={} rotated={} owner={:016x} threes={} praying={} last={} took={} guest={} was={}\n",
            m.id.text(),
            u8::from(m.local),
            m.seen_for,
            m.present,
            m.absent,
            u8::from(m.standing),
            u8::from(m.now),
            u8::from(m.reachable),
            u8::from(m.duplicity),
            m.rotated.map_or_else(|| "-".to_string(), |e| e.to_string()),
            m.owner,
            m.id.threes(),
            u8::from(m.praying),
            m.last.map_or_else(|| "-".to_string(), |e| e.to_string()),
            u8::from(m.took),
            u8::from(m.guest),
            if m.was.is_empty() { "-".to_string() } else { m.was.iter().map(n333_wire::Identity::text).collect::<Vec<_>>().join(",") }
        ));
    }
    out
}

/// One `node-holds` line per node of this process (spec/stable.md 10): what it
/// holds of its own, `files` being the bytes of each one's files beside the journal,
/// in the order the process runs them.
#[must_use]
pub(crate) fn holds_lines(engine: &Node, files: &[u64]) -> String {
    let mut out = String::new();
    for (i, h) in engine.held().iter().enumerate() {
        out.push_str(&format!("node-holds {} memory={} disk={}\n", h.id.text(), h.memory, h.disk + files.get(i).copied().unwrap_or(0)));
    }
    out
}

/// One `name-ahead` line per name searched ahead of a named switch
/// (spec/stable.md 4.4 and 10).
fn ahead_lines(engine: &Node) -> String {
    let mut out = String::new();
    for a in engine.names_ahead() {
        let f = a.found;
        out.push_str(&format!(
            "name-ahead {} created={} want={} threes={} nonce={} complete={} name={}\n",
            a.old.text(),
            a.created,
            a.want,
            f.map_or(0, |f| f.threes),
            f.map_or_else(|| "-".to_string(), |f| f.nonce.to_string()),
            u8::from(f.is_some_and(|f| f.complete)),
            f.and_then(|f| f.name).map_or_else(|| "-".to_string(), |n| n.text())
        ));
    }
    out
}

/// The answer to `nodes` in the local API: the network, then one `node` line per
/// watched node with what a picture of the network needs (`n333_engine::Drawn`).
#[must_use]
pub fn nodes_lines(engine: &Node) -> String {
    let s = engine.status();
    let mut out = format!("net {}\ngenesis {}\nepoch {}\n", s.net, s.genesis.map_or("-".into(), |g| g.text()), s.epoch);
    for d in engine.drawing() {
        let holders: Vec<String> = d.holders.iter().map(|h| h.text()).collect();
        out.push_str(&format!(
            "node {} created={} key={:016x} address={} door={} holders={}\n",
            d.id.text(),
            d.created.map_or_else(|| "-".to_string(), |e| e.to_string()),
            d.key,
            d.address.as_deref().unwrap_or("-"),
            u8::from(d.door),
            if holders.is_empty() { "-".to_string() } else { holders.join(",") }
        ));
    }
    out
}

/// How many entries of each tag ranking `status` lists; `tags` lists all.
const STATUS_TAGS: usize = 5;
