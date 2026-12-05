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
    out.push_str(&format!("address {}\n", engine.listen().unwrap_or("-")));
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
    for m in &s.identities {
        out.push_str(&format!(
            "identity {} local={} seen={} present={} absent={} standing={} now={} reachable={} duplicity={} rotated={} owner={:016x}\n",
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
            m.owner
        ));
    }
    out.push_str(&format!("retired {}\n", s.retired));
    out.push_str(&crate::tags::tag_lines(engine, STATUS_TAGS));
    out
}

/// How many entries of each tag ranking `status` lists; `tags` lists all.
const STATUS_TAGS: usize = 5;
