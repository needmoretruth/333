//! `333-nano status`: the local API's status lines as a table.

use crate::catalog::say;
use n333_tags::{Lang, affiliation_name, parse_affiliation, parse_word, places, word_name, words};

/// The value of `key=` in an identity line.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ').find_map(|w| w.strip_prefix(key).and_then(|r| r.strip_prefix('='))).unwrap_or("-")
}

/// Column widths after the identity column; the identity column is as wide as the
/// longest identity text.
const WIDTHS: [usize; 4] = [6, 7, 6, 8];

/// One table row: the identity padded to `id_width`, then the columns right-aligned.
fn row(id: &str, id_width: usize, cols: &[&str], tail: &str) -> String {
    let mut out = format!("{id:<id_width$}");
    for (c, w) in cols.iter().zip(WIDTHS) {
        out.push_str(&format!("  {c:>w$}"));
    }
    if !tail.is_empty() {
        out.push_str("  ");
        out.push_str(tail);
    }
    out
}

/// A span of seconds as a person says it: seconds, minutes, or hours and minutes.
fn ago(s: u64) -> String {
    match s {
        0..120 => say("time.seconds", &[&s.to_string()]),
        120..7200 => say("time.minutes", &[&(s / 60).to_string()]),
        _ => say("time.hours", &[&(s / 3600).to_string(), &(s % 3600 / 60).to_string()]),
    }
}

/// Serving recent records is on by default: says what it cost once it cost anything.
fn served(lines: &str, line: &mut impl FnMut(String)) {
    if let Some(sv) = lines.lines().find_map(|l| l.strip_prefix("served ")) {
        let n = |k: &str| field(sv, k).parse::<u64>().unwrap_or(0);
        let (now, before, refused) = (n("bytes"), n("bytes-before"), n("refused") + n("refused-before"));
        if now + before + refused > 0 {
            let kb = |b: u64| b.div_ceil(1000).to_string();
            line(say("status.served", &[&kb(now), &kb(before), &refused.to_string()]));
        }
    }
}

/// The lines above the table: whether the node is connected, how, and what it saw.
fn head(lines: &str, out: &mut String) {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' '))).unwrap_or("-");
    let mut line = |text: String| {
        out.push_str(&text);
        out.push('\n');
    };
    // Connected: within two epochs this node reached a node of the network, or one
    // reached it (the entry logic trusts only the first; status tells both). A
    // chosen neighbour alone proves nothing: after a restart it is only remembered.
    let (neighbours, dht) = (value("neighbours"), value("dht-nodes"));
    let age = |k: &str| value(k).parse::<u64>().ok();
    let (dialled, reached) = (age("contact-age"), age("reached-age"));
    let net = value("net").parse::<u64>().unwrap_or(19_980);
    // What stops everything first: a node held back, or the VPN of the VPN lock.
    let held = crate::direct::in_status(lines);
    // With the kill switch off: the way it goes instead while its own is gone.
    let kill = crate::kill::in_status(lines);
    let instead = kill.as_ref().and_then(|k| k.instead.clone());
    let own = held.is_none() && instead.is_none();
    if let Some(v) = instead.or_else(|| vpn(lines).filter(|_| own)) {
        line(v);
    }
    let tor = transport(lines).filter(|_| own);
    line(match (dialled, reached) {
        _ if let Some(h) = held => h,
        (a, Some(r)) | (Some(r), a) if shut(lines) => say("status.lost", &[&ago(a.map_or(r, |a| a.min(r)))]),
        (Some(a), _) if a < 2 * net => say("status.connected", &[&ago(a)]),
        (_, Some(r)) if r < 2 * net => say("status.reached", &[&ago(r)]),
        (None, None) => say("status.alone", &[]),
        (a, r) => say("status.lost", &[&ago(a.into_iter().chain(r).min().unwrap_or(0))]),
    });
    let neighbours = if neighbours == "0" { say("status.none_yet", &[]) } else { neighbours.to_string() };
    line(say("status.neighbours", &[&neighbours, dht]));
    let count = |a: &str, b: &str| (value(a).parse::<u64>().unwrap_or(0) + value(b).parse::<u64>().unwrap_or(0)).to_string();
    line(say("status.encrypt", &[value("encrypt"), &count("sealed-in", "sealed-out"), &count("plain-in", "plain-out")]));
    tor.into_iter().chain(kill.map(|k| k.line)).for_each(&mut line);
    reach(lines, &mut line);
    if let Some(old) = lines.lines().find_map(|l| l.strip_prefix("stated-address ")) {
        let (now, epoch) = (value("now").parse::<u64>().unwrap_or(0), value("epoch").parse::<u64>().unwrap_or(0));
        let left = (epoch + 1).saturating_mul(net).saturating_sub(now);
        let old = if old == "-" { say("status.no_address", &[]) } else { old.to_string() };
        line(next_address(lines, &old, &ago(left)));
    }
    line(say("status.head", &[value("epoch"), value("net")]));
    line(say("status.took", &[value("took-leaf"), value("took-leaf-before")]));
    counts(lines, &mut line);
    served(lines, &mut line);
    let first: Vec<&str> = lines.lines().filter_map(|l| l.strip_prefix("first-contacts ")).collect();
    if !first.is_empty() {
        line(say("status.first", &[&first.join(", ")]));
    }
    tags(lines, &mut line);
}

/// The name of a code of the API's tag lines (`CN-3`, `TRUTH`, `none`).
fn tag_name(kind: &str, code: &str) -> String {
    let name = if kind == "tag-message" {
        parse_word(code, &words()).map(|w| word_name(w, &words(), Lang::En)).unwrap_or_default()
    } else {
        parse_affiliation(code, &places()).map(|(p, n)| affiliation_name(p, n, &places(), Lang::En)).unwrap_or_default()
    };
    if name.is_empty() { say("tag.none", &[]) } else { name }
}

/// This node's tag and those its sample shows (spec/stable.md 11), when there
/// is any: each ranking as the API lists it, with the share and the weight.
fn tags(lines: &str, line: &mut impl FnMut(String)) {
    let Some(own) = lines.lines().find_map(|l| l.strip_prefix("tag ")) else { return };
    let (affiliation, message) = (field(own, "affiliation"), field(own, "message"));
    if (affiliation, message) != ("-", "-") {
        line(say("status.tag_own", &[&tag_name("tag-affiliation", affiliation), &tag_name("tag-message", message)]));
    }
    let counts = lines.lines().find_map(|l| l.strip_prefix("tags ")).unwrap_or("");
    if field(counts, "tagged").parse::<u64>().unwrap_or(0) == 0 {
        return;
    }
    line(say("status.tags", &[field(counts, "counted"), field(counts, "tagged")]));
    for (kind, key) in [("tag-affiliation", "status.tag_affiliation"), ("tag-place", "status.tag_place"), ("tag-message", "status.tag_message")] {
        for l in lines.lines().filter_map(|l| l.strip_prefix(kind).and_then(|r| r.strip_prefix(' '))) {
            let code = l.split(' ').next().unwrap_or("-");
            let row = say("status.tag_row", &[&say(key, &[]), &tag_name(kind, code), field(l, "count"), field(l, "share"), field(l, "weight")]);
            line(format!("  {row}"));
        }
    }
}

/// The official counts (spec/stable.md 8), by this node's sample or counted
/// when it watches everybody it heard of; what it watches; how many nodes of
/// its identity this program runs, when more than one.
fn counts(lines: &str, line: &mut impl FnMut(String)) {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' '))).unwrap_or("-");
    if value("counts") != "-" {
        line(say("status.believers", &[value("believers"), value("praying")]));
        line(if value("exact") == "0" { say("status.estimate", &[value("held")]) } else { say("status.counted", &[]) });
    }
    line(say("status.watched", &[value("watched"), value("limit")]));
    let here = lines.lines().filter(|l| l.starts_with("identity ") && l.contains(" local=1 ")).count();
    if here > 1 {
        line(say("status.your_nodes", &[&here.to_string()]));
    }
    // The name a crossing will make, searched ahead (spec/stable.md 4.4).
    for l in lines.lines().filter_map(|l| l.strip_prefix("name-ahead ")) {
        let old = l.split(' ').next().unwrap_or("-");
        match field(l, "name") {
            "-" | "" => line(say("status.ahead", &[old, field(l, "want"), field(l, "threes")])),
            name => line(say("status.ahead_ready", &[old, name, field(l, "threes")])),
        }
    }
}

/// What the record of the next epoch states instead of `old`, in `left`: the
/// node's address, else the address its router sends here, else its door, else
/// nothing yet (a `-` is never shown as an address).
fn next_address(lines: &str, old: &str, left: &str) -> String {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' '))).filter(|v| *v != "-");
    match (value("address"), value("mapped"), value("door")) {
        (Some(a), _, _) | (None, Some(a), _) => say("status.address_next", &[old, a, left]),
        (None, None, Some(d)) => say("status.door_next", &[old, d, left]),
        (None, None, None) => say("status.address_none_next", &[old, left]),
    }
}

/// How others reach this node when it has no address of its own: the address its
/// router sends here (`mapped`), else the node holding its door (`door`), and the
/// doors it holds for others. Nothing when the node listens on an address it was
/// given or runs through Tor (it then sends no such lines, or only dashes).
fn reach(lines: &str, line: &mut impl FnMut(String)) {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' ')));
    let (Some(mapped), Some(door)) = (value("mapped"), value("door")) else { return };
    if value("transport").is_some() {
        return;
    }
    let held = value("doors-held").unwrap_or("0");
    match (mapped, door) {
        _ if value("listens") == Some("1") => line(say("status.listens", &[value("address").unwrap_or("-")])),
        ("-", "-") => line(say("status.reach_none", &[])),
        ("-", d) => line(say("status.door", &[d])),
        (m, _) => line(say("status.mapped", &[m])),
    }
    if held != "0" {
        line(say("status.doors_held", &[held]));
    }
}

/// The module lines: each attached module, its state, and what it reports.
fn modules(lines: &str, out: &mut String) {
    for l in lines.lines() {
        if let Some(m) = l.strip_prefix("module ") {
            let name = m.split(' ').next().unwrap_or("-");
            let state = match (field(m, "state"), field(m, "ready")) {
                ("running", "1") => say("status.module_ready", &[]),
                ("running", _) => say("status.module_busy", &[]),
                ("off", _) => say("status.module_off", &[name]),
                _ => say("status.module_down", &[field(m, "restarts")]),
            };
            out.push_str(&say("status.module", &[name, field(m, "version"), &state]));
            out.push('\n');
        } else if let Some((name, text)) = l.strip_prefix("module-problem ").and_then(|r| r.split_once(' ')) {
            out.push_str(&format!("  {name}: {text}\n"));
        } else if let Some((name, text)) = l.strip_prefix("module-notice ").and_then(|r| r.split_once(' ')) {
            out.push_str(&format!("  {name}: {text}\n"));
        }
    }
}

/// The line on the Tor module the node goes through, when it does.
fn transport(lines: &str) -> Option<String> {
    let t = lines.lines().find_map(|l| l.strip_prefix("transport "))?;
    let name = t.split(' ').next().unwrap_or("-");
    let address = lines.lines().find_map(|l| l.strip_prefix("address ")).unwrap_or("-");
    Some(if t.split(' ').any(|w| w == "ready=1") { say("status.tor_ready", &[name, address]) } else { say("status.tor_wait", &[name]) })
}

/// Whether nothing of 333 leaves now, whoever answered a moment ago: the Tor module
/// it goes through is not ready or the VPN of the VPN lock is off, and it goes no other way.
fn shut(lines: &str) -> bool {
    let says = |k: &str, w: &str| lines.lines().any(|l| l.starts_with(k) && l.split(' ').any(|x| x == w));
    (says("transport ", "ready=0") || says("vpn ", "up=0")) && !says("way-now ", "direct") && !says("way-now ", "vpn")
}

/// The VPN lock's line, when the lock is on.
fn vpn(lines: &str) -> Option<String> {
    let v = lines.lines().find_map(|l| l.strip_prefix("vpn "))?;
    let name = v.rsplit_once(" up=").map_or(v, |(n, _)| n);
    Some(say(if v.contains(" up=1") { "status.vpn_on" } else { "status.vpn_off" }, &[name]))
}

/// The table for the answer to `status`.
pub(crate) fn show(lines: &str) -> String {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' '))).unwrap_or("-");
    let mut out = String::new();
    head(lines, &mut out);
    modules(lines, &mut out);
    let mut note = |key: &str| {
        out.push_str(&say(key, &[]));
        out.push('\n');
    };
    if value("joining") == "1" {
        note("status.joining");
    }
    if let Some(r) = lines.lines().find_map(|l| l.strip_prefix("refused ")) {
        note(&format!("status.refused.{r}"));
    }
    if value("file") == "0" && value("genesis") != "-" {
        note("status.no_file");
    }
    if let Some(n) = Some(value("retired")).filter(|n| *n != "-" && *n != "0") {
        out.push_str(&say("status.retired", &[n]));
        out.push('\n');
    }
    table(lines, &mut out);
    out
}

/// The identity table: one row a watched node, the nodes of one identity
/// together.
fn table(lines: &str, out: &mut String) {
    let mut rows: Vec<&str> = lines.lines().filter_map(|l| l.strip_prefix("identity ")).collect();
    // The nodes of one identity (one owner) stand together, the first one seen
    // naming the group.
    let owners: Vec<&str> = rows.iter().map(|l| field(l, "owner")).collect();
    let first_of = |o: &str| owners.iter().position(|x| *x == o).unwrap_or(0);
    rows.sort_by_key(|l| first_of(field(l, "owner")));
    let name = |o: &str| rows.iter().find(|l| field(l, "owner") == o).and_then(|l| l.split(' ').next()).unwrap_or("-");
    let id_width = rows.iter().map(|l| l.split(' ').next().unwrap_or("-").len()).max().unwrap_or(8).max(8);
    let columns = say("status.columns", &[]);
    let mut names = columns.split('|');
    let first = names.next().unwrap_or_default();
    let rest: Vec<&str> = names.collect();
    out.push_str(&row(first, id_width, &rest, ""));
    for l in rows.iter().copied() {
        let id = l.split(' ').next().unwrap_or("-");
        let dialable = if field(l, "reachable") == "1" { "yes" } else { "no" };
        let mut tail = Vec::new();
        if field(l, "local") == "1" {
            tail.push(say("status.you", &[]));
        }
        if field(l, "duplicity") == "1" {
            tail.push(say("status.twice", &[]));
        }
        if let Some(e) = Some(field(l, "rotated")).filter(|e| !e.is_empty() && *e != "-") {
            tail.push(say("status.rotated", &[e]));
        }
        // A name whose hash starts with six threes or more carries a mark
        // (spec/stable.md 4.4): the digits themselves, for the name's own text
        // starts with three whatever their count.
        if let Some(threes) = field(l, "threes").parse::<usize>().ok().filter(|t| t / usize::from(n333_wire::MARK_STEP) >= 2) {
            tail.push(say("status.threes", &[&"3".repeat(threes)]));
        }
        let owner = field(l, "owner");
        if owner != "-" && name(owner) != id {
            tail.push(say("status.same", &[name(owner)]));
        }
        out.push('\n');
        out.push_str(&row(id, id_width, &[field(l, "seen"), field(l, "present"), field(l, "absent"), dialable], &tail.join(", ")));
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_identity_line_becomes_a_row() {
        let lines = "now 1\nepoch 9\nnet 20\ngenesis 3331g\nactive 3\nwatched 4\nlimit 3000\nfile 1\njoining 0\nexact 1\ncounts 1\nbelievers 4\npraying 2\nidentity 3331abc local=1 seen=4 present=5 absent=0 standing=1 now=1 reachable=1 duplicity=0\n";
        let t = show(lines);
        assert!(t.starts_with("Not connected"), "{t}");
        assert!(
            t.contains("Believers in the network: 4. Praying now: 2.\nCounted from every node this node heard of.\nNodes this node watches: 4 (up to 3000)."),
            "{t}"
        );
        let rows: Vec<&str> = t.lines().collect();
        let header = rows.iter().position(|r| r.starts_with("NAME")).unwrap();
        assert_eq!(rows[header].find("SEEN").map(|i| i + 4), rows[header + 1].find(" 4 ").map(|i| i + 2), "columns line up: {t}");
        assert!(t.trim_end().ends_with("you"));
    }

    #[test]
    fn the_head_says_connected_how_and_what_was_seen() {
        let lines = "epoch 9\nnet 20\nactive 3\nwatched 4\nlimit 3000\nneighbours 2\ncontact-age 30\ndht-nodes 7\ntook-leaf 2\ntook-leaf-before 3\naddress abc.onion:3333\n\
            transport tor ready=1 socks=127.0.0.1:9050\nmodule tor version=0.1.0 state=running ready=1 restarts=0\n\
            module meet version=0.1.0 state=waiting ready=0 restarts=3\nmodule-problem meet cannot listen\n";
        let t = show(lines);
        assert!(t.starts_with("Connected: this node reached a node of the network 30 seconds ago."), "{t}");
        assert!(t.contains("Neighbours this round: 2. Nodes in the DHT table: 7."), "{t}");
        assert!(t.contains("Through tor: ready. Address: abc.onion:3333"), "{t}");
        assert!(t.contains("Nodes that took your prayer: 2 this round, 3 in the last."), "{t}");
        assert!(t.contains("Module tor 0.1.0: ready") && t.contains("Module meet 0.1.0: stopped"), "{t}");
        assert!(t.contains("  meet: cannot listen"), "{t}");
        assert!(show("vpn Proton VPN up=0 socks=127.0.0.1:9\n").contains("VPN lock: Proton VPN is off"), "the lock holds back");
        assert!(show("vpn wg0 up=1 socks=127.0.0.1:9\n").contains("VPN lock: through wg0 only"), "the lock lets through");
        let held = show("neighbours 0\ntransport tor ready=0\nway-held tor\nmodule tor version=1 state=off ready=0 restarts=0\n");
        assert!(held.starts_with("Not connected: Tor is off") && held.contains("333-nano module on tor") && !held.contains("waiting"), "{held}");
        let waiting = show("neighbours 0\ntransport tor ready=0\n");
        assert!(waiting.contains("Through tor: waiting"), "{waiting}");
        let remembered = show("net 20\nneighbours 3\ncontact-age -\nreached-age -\n");
        assert!(remembered.starts_with("Not connected: no node of the network has answered yet"), "{remembered}");
        let lost = show("net 20\nneighbours 3\ncontact-age 600\nreached-age 900\n");
        assert!(lost.starts_with("Not connected: a node of the network was last heard from 10 minutes ago"), "{lost}");
        for gone in ["transport tor ready=0\n", "vpn wg0 up=0 socks=127.0.0.1:9\n"] {
            let t = show(&format!("net 20\nneighbours 3\ncontact-age 5\nreached-age 9\n{gone}"));
            assert!(!t.contains("Connected:") && t.contains("last heard from 5 seconds ago"), "nothing leaves: {t}");
        }
        let served = show("served bytes=2097152 refused=314 bytes-before=0 refused-before=0\n");
        assert!(served.contains("Served to archives: 2098 KB this round, 0 KB in the last; asks refused: 314."), "{served}");
        assert!(!show("served bytes=0 refused=0 bytes-before=0 refused-before=0\n").contains("Served"), "nothing served, nothing said");
    }

    #[test]
    fn a_node_that_was_dialled_says_so() {
        // An inviter, or a founder others dial: nobody it dialled answered, but a
        // node of the network reached it.
        let t = show("net 19980\nneighbours 0\ndht-nodes 1\ncontact-age -\nreached-age 75\n");
        assert!(t.starts_with("Connected: a node of the network reached this node 75 seconds ago."), "{t}");
        assert!(t.contains("Neighbours this round: none yet. Nodes in the DHT table: 1."), "{t}");
        let old = show("net 19980\ncontact-age 9000\nreached-age 50000\n");
        assert!(old.starts_with("Connected: this node reached a node of the network 2 h 30 min ago."), "{old}");
    }

    #[test]
    fn an_address_that_waits_for_the_next_epoch_says_when() {
        let t = show("now 1798\nepoch 89\nnet 20\naddress abc.onion:3333\nstated-address 10.0.0.1:3333\n");
        assert!(t.contains("still names 10.0.0.1:3333. The address abc.onion:3333 takes over when the next round begins, in 2 seconds."), "{t}");
        let none = show("now 1798\nepoch 89\nnet 20\naddress abc.onion:3333\nstated-address -\n");
        assert!(none.contains("still names no address."), "{none}");
        // Behind a router: no address of its own, so never "the address -".
        let door = show("now 1798\nepoch 89\nnet 20\naddress -\nmapped -\ndoor 1.2.3.4:3333\nstated-address 1.2.3.4:3333\n");
        assert!(door.contains("The door at 1.2.3.4:3333 takes over"), "{door}");
        let nothing = show("now 1798\nepoch 89\nnet 20\naddress -\nmapped -\ndoor -\nstated-address 1.2.3.4:3333\n");
        assert!(nothing.contains("names no address until the router opens a port or a door opens."), "{nothing}");
        assert!(!door.contains("address -") && !nothing.contains("address -"), "{door}{nothing}");
        assert!(!show("now 1\naddress abc.onion:3333\n").contains("still names"));
    }

    #[test]
    fn the_router_mapping_and_the_door_are_shown() {
        let mapped = show("net 20\nmapped 203.0.113.7:3333\ndoor -\ndoors-held 2\n");
        assert!(mapped.contains("Reachable: the router sends 203.0.113.7:3333 to this node."), "{mapped}");
        assert!(mapped.contains("Doors this node holds for nodes behind routers: 2."), "{mapped}");
        let door = show("net 20\nmapped -\ndoor 198.51.100.4:3333\ndoors-held 0\n");
        assert!(door.contains("Reachable through a door: the node at 198.51.100.4:3333 holds"), "{door}");
        assert!(!door.contains("Doors this node holds"), "{door}");
        assert!(show("net 20\nmapped -\ndoor -\ndoors-held 0\n").contains("No port from the router and no door yet."));
        let listens = show("net 20\naddress 10.33.0.10:3333\nlistens 1\nmapped -\ndoor -\ndoors-held 1\n");
        assert!(listens.contains("Reachable at its own address 10.33.0.10:3333."), "{listens}");
        assert!(!show("net 20\nmapped -\ndoor -\ntransport tor ready=1\n").contains("door"), "through Tor neither applies");
    }

    #[test]
    fn the_tags_of_the_sample_are_ranked_by_name() {
        let lines = "tag affiliation=CN-3 message=-\ntags counted=40 tagged=12 estimate=4000 places=1 words=1\n\
            tag-affiliation CN-3 count=5 share=12.5 weight=500\ntag-affiliation none count=28 share=70.0 weight=2800\n\
            tag-place CN count=5 share=12.5 weight=500\ntag-message TRUTH count=7 share=17.5 weight=700\n";
        let t = show(lines);
        assert!(t.contains("Your affiliation: China 3. Your message: none."), "{t}");
        assert!(t.contains("Of the 40 names present last round in this node's sample, 12 show an affiliation or a message."), "{t}");
        assert!(t.contains("  Affiliation China 3: 5 (12.5%, about 500 in the network)"), "{t}");
        assert!(t.contains("  Affiliation none: 28 (70.0%, about 2800 in the network)"), "{t}");
        assert!(t.contains("  Place China: 5") && t.contains("  Message Truth: 7 (17.5%"), "{t}");
        let quiet = show("tag affiliation=- message=-\ntags counted=40 tagged=0 estimate=40 places=1 words=1\n");
        assert!(!quiet.contains("ffiliation"), "nothing tagged, nothing said: {quiet}");
    }

    #[test]
    fn the_nodes_of_one_identity_stand_together() {
        let lines = "watched 4\nlimit 3000\nexact 0\nheld 4\ncounts 1\nbelievers 812\npraying 790\n\
            identity 3331aa local=1 seen=4 present=4 absent=0 standing=1 now=1 reachable=1 duplicity=0 owner=0a\n\
            identity 3331bb local=0 seen=4 present=4 absent=0 standing=1 now=1 reachable=1 duplicity=0 owner=0b\n\
            identity 3331cc local=1 seen=4 present=4 absent=0 standing=1 now=1 reachable=1 duplicity=0 owner=0a\n";
        let t = show(lines);
        assert!(t.contains("Believers in the network: 812. Praying now: 790.\nEstimated from the 4 nearest nodes"), "{t}");
        assert!(t.contains("Nodes of your name in this program: 2."), "{t}");
        let rows: Vec<&str> = t.lines().filter(|l| l.starts_with("3331")).collect();
        assert_eq!(rows.len(), 3, "{t}");
        assert!(rows[0].starts_with("3331aa") && rows[1].starts_with("3331cc") && rows[2].starts_with("3331bb"), "{t}");
        assert!(rows[1].ends_with("you, same name as 3331aa"), "{t}");
        assert!(!rows[0].contains("same name") && !rows[2].contains("same name"), "{t}");
    }

    #[test]
    fn a_refused_join_says_why() {
        let t = show("epoch 1\nnet 20\ngenesis -\njoining 0\nrefused genesis\n");
        assert!(t.contains("another network"), "{t}");
    }
}
