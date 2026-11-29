//! `333-nano status`: the local API's status lines as a table.

use crate::catalog::say;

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

/// The lines above the table: whether the node is connected, how, and what it saw.
fn head(lines: &str, out: &mut String) {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' '))).unwrap_or("-");
    let mut line = |text: String| {
        out.push_str(&text);
        out.push('\n');
    };
    // Connected: a node this one dialled answered within two epochs (after that the
    // node asks its entry sources again). A chosen neighbour alone proves nothing:
    // after a restart it is only remembered.
    let (neighbours, dht) = (value("neighbours"), value("dht-nodes"));
    let age = value("contact-age").parse::<u64>().ok();
    let net = value("net").parse::<u64>().unwrap_or(19_980);
    line(match age {
        Some(a) if a < 2 * net => say("status.connected", &[neighbours, dht]),
        Some(a) => say("status.lost", &[&(a / 60).to_string(), dht]),
        None => say("status.alone", &[dht]),
    });
    if let Some(t) = lines.lines().find_map(|l| l.strip_prefix("transport ")) {
        let name = t.split(' ').next().unwrap_or("-");
        let ready = t.split(' ').any(|w| w == "ready=1");
        line(if ready { say("status.tor_ready", &[name, value("address")]) } else { say("status.tor_wait", &[name]) });
    }
    line(say("status.head", &[value("epoch"), value("net")]));
    line(say("status.took", &[value("took-leaf"), value("took-leaf-before")]));
    line(say("status.believers", &[value("watched"), value("active"), value("limit")]));
    if value("exact") == "0" {
        line(say("status.estimate", &[value("held"), value("estimate")]));
    }
    let first: Vec<&str> = lines.lines().filter_map(|l| l.strip_prefix("first-contacts ")).collect();
    if !first.is_empty() {
        line(say("status.first", &[&first.join(", ")]));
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
    let rows: Vec<&str> = lines.lines().filter_map(|l| l.strip_prefix("identity ")).collect();
    let id_width = rows.iter().map(|l| l.split(' ').next().unwrap_or("-").len()).max().unwrap_or(8).max(8);
    let columns = say("status.columns", &[]);
    let mut names = columns.split('|');
    let first = names.next().unwrap_or_default();
    let rest: Vec<&str> = names.collect();
    out.push_str(&row(first, id_width, &rest, ""));
    for l in rows {
        let id = l.split(' ').next().unwrap_or("-");
        let dialable = if field(l, "reachable") == "1" { "yes" } else { "no" };
        let mut tail = Vec::new();
        if field(l, "local") == "1" {
            tail.push(say("status.you", &[]));
        }
        if field(l, "duplicity") == "1" {
            tail.push(say("status.twice", &[]));
        }
        out.push('\n');
        out.push_str(&row(id, id_width, &[field(l, "seen"), field(l, "present"), field(l, "absent"), dialable], &tail.join(", ")));
    }
    out
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_identity_line_becomes_a_row() {
        let lines = "now 1\nepoch 9\nnet 20\ngenesis 3331g\nactive 3\nwatched 4\nlimit 3000\nfile 1\njoining 0\nidentity 3331abc local=1 seen=4 present=5 absent=0 standing=1 now=1 reachable=1 duplicity=0\n";
        let t = show(lines);
        assert!(t.starts_with("Not connected"), "{t}");
        assert!(t.contains("Believers seen: 4 (present last epoch: 3, up to 3000)."), "{t}");
        let rows: Vec<&str> = t.lines().collect();
        let header = rows.iter().position(|r| r.starts_with("IDENTITY")).unwrap();
        assert_eq!(rows[header].find("SEEN").map(|i| i + 4), rows[header + 1].find(" 4 ").map(|i| i + 2), "columns line up: {t}");
        assert!(t.trim_end().ends_with("you"));
    }

    #[test]
    fn the_head_says_connected_how_and_what_was_seen() {
        let lines = "epoch 9\nnet 20\nactive 3\nwatched 4\nlimit 3000\nneighbours 2\ncontact-age 30\ndht-nodes 7\ntook-leaf 2\ntook-leaf-before 3\naddress abc.onion:3333\n\
            transport tor ready=1 socks=127.0.0.1:9050\nmodule tor version=0.1.0 state=running ready=1 restarts=0\n\
            module meet version=0.1.0 state=waiting ready=0 restarts=3\nmodule-problem meet cannot listen\n";
        let t = show(lines);
        assert!(t.starts_with("Connected. Neighbours: 2."), "{t}");
        assert!(t.contains("Through tor: ready. Address: abc.onion:3333"), "{t}");
        assert!(t.contains("Nodes that took your leaf: 2 this epoch, 3 in the last."), "{t}");
        assert!(t.contains("Module tor 0.1.0: ready") && t.contains("Module meet 0.1.0: stopped"), "{t}");
        assert!(t.contains("  meet: cannot listen"), "{t}");
        let waiting = show("neighbours 0\ntransport tor ready=0\n");
        assert!(waiting.contains("Through tor: waiting"), "{waiting}");
        let remembered = show("net 20\nneighbours 3\ncontact-age -\n");
        assert!(remembered.starts_with("Not connected: no node has answered yet"), "{remembered}");
        let lost = show("net 20\nneighbours 3\ncontact-age 600\n");
        assert!(lost.starts_with("Not connected: the last answer came 10 minutes ago"), "{lost}");
    }

    #[test]
    fn a_refused_join_says_why() {
        let t = show("epoch 1\nnet 20\ngenesis -\njoining 0\nrefused genesis\n");
        assert!(t.contains("another network"), "{t}");
    }
}
