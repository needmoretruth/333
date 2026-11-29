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

/// The table for the answer to `status`.
pub(crate) fn show(lines: &str) -> String {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' '))).unwrap_or("-");
    let mut out = say("status.head", &[value("epoch"), value("net"), value("active"), value("watched"), value("limit")]);
    out.push('\n');
    out.push_str(&say("status.links", &[value("neighbours"), value("dht-nodes")]));
    out.push('\n');
    if value("exact") == "0" {
        out.push_str(&say("status.estimate", &[value("held"), value("estimate")]));
        out.push('\n');
    }
    let first: Vec<&str> = lines.lines().filter_map(|l| l.strip_prefix("first-contacts ")).collect();
    if !first.is_empty() {
        out.push_str(&say("status.first", &[&first.join(", ")]));
        out.push('\n');
    }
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
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn an_identity_line_becomes_a_row() {
        let lines = "now 1\nepoch 9\nnet 20\ngenesis 3331g\nactive 3\nwatched 4\nlimit 3000\nfile 1\njoining 0\nidentity 3331abc local=1 seen=4 present=5 absent=0 standing=1 now=1 reachable=1 duplicity=0\n";
        let t = show(lines);
        assert!(t.starts_with("Epoch 9 (20 seconds). Present last epoch: 3. Watching 4 of up to 3000."), "{t}");
        let rows: Vec<&str> = t.lines().collect();
        assert_eq!(rows[1].find("SEEN").map(|i| i + 4), rows[2].find(" 4 ").map(|i| i + 2), "columns line up: {t}");
        assert!(t.trim_end().ends_with("you"));
    }

    #[test]
    fn a_refused_join_says_why() {
        let t = show("epoch 1\nnet 20\ngenesis -\njoining 0\nrefused genesis\n");
        assert!(t.contains("another network"), "{t}");
    }
}
