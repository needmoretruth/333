//! `333-nano status`: the local API's status lines as a table.

use crate::catalog::say;

/// The value of `key=` in a member line.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ').find_map(|w| w.strip_prefix(key).and_then(|r| r.strip_prefix('='))).unwrap_or("-")
}

/// The table for the answer to `status`.
pub(crate) fn show(lines: &str) -> String {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' '))).unwrap_or("-");
    let mut out = say("status.head", &[value("epoch"), value("net"), value("active")]);
    out.push('\n');
    if value("joining") == "1" {
        out.push_str(&say("status.joining", &[]));
        out.push('\n');
    }
    if let Some(r) = lines.lines().find_map(|l| l.strip_prefix("refused ")) {
        out.push_str(&say("status.refused", &[r]));
        out.push('\n');
    }
    out.push_str(&say("status.columns", &[]));
    for l in lines.lines().filter_map(|l| l.strip_prefix("member ")) {
        let id = l.split(' ').next().unwrap_or("-");
        let you = if field(l, "local") == "1" { say("status.you", &[]) } else { String::new() };
        let dialable = if field(l, "reachable") == "1" { "yes" } else { "no" };
        out.push_str(&format!("\n{id}  {:>8}  {:>7}  {:>6}  {dialable:>8}  {you}", field(l, "enrolled"), field(l, "present"), field(l, "absent")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_line_becomes_a_row() {
        let lines = "now 1\nepoch 9\nnet 20\ngenesis -\nactive 3\njoining 0\nmember 3331abc local=1 enrolled=4 live=9 candidate=1 eligible=1 present=5 absent=0 reachable=1\n";
        let t = show(lines);
        assert!(t.starts_with("Epoch 9 (20 seconds). Active members: 3."));
        assert!(t.contains("3331abc"));
        assert!(t.trim_end().ends_with("you"));
    }
}
