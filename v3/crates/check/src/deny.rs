//! What `333-nano` must not carry: crates whose measured memory would break the
//! 10 MB a nano process is held to (owner 12-02 B250, `CLAUDE.md`).
//!
//! The list holds only what a measurement put there (2026-12-05, release
//! builds, resident memory over a tokio runtime with a listener, 2.5 MB):
//! a crate is denied when it alone would take more than half of what is left
//! under 10 MB once a node watching 3,000 runs: a running `333-nano` measured
//! 3.7 to 4.4 MB resident and the table of 3,000 is 375 KB (spec/sample.md 7),
//! which leaves about 5.4 MB, so more than about 2.7 MB. Measured and left off
//! the list: rustls with ring and
//! the web roots, a client config and one connection 0.9 MB; ratatui drawing
//! 120 by 40 0.8 MB; fluent with nano's 137 messages 0.45 MB. They cost little;
//! nano does not need them, which is a reason not to add them, not a rule.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

/// Denied crates (a name ending in `-` denies every crate it starts) and the
/// measurement that put each there.
pub(crate) const DENIED: [(&str, &str); 4] = [
    ("openssl", "OpenSSL, a connector and one session: 4.9 MB resident and 1.0 MB private over the runtime, its shared libraries counted"),
    ("eframe", "the egui window of 333-standard: 126 MB resident, 41 MB private, rendered in software"),
    ("arti-client", "Tor inside the process (333-mod-arti, before it reached any relay): see tor-"),
    ("tor-", "the crates of arti: 333-mod-arti with no network held 12.5 to 13.1 MB resident, 1.6 MB private, before it had any directory (a lower bound)"),
];

/// Each package of a `Cargo.lock` and the names it depends on.
fn packages(lock: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut name = String::new();
    let mut in_deps = false;
    for line in lock.lines() {
        let line = line.trim();
        if line == "[[package]]" {
            (name, in_deps) = (String::new(), false);
        } else if let Some(n) = line.strip_prefix("name = ") {
            name = n.trim_matches('"').to_string();
            out.entry(name.clone()).or_default();
        } else if line.starts_with("dependencies = [") {
            in_deps = true;
        } else if in_deps && line == "]" {
            in_deps = false;
        } else if in_deps {
            let dep = line.trim_matches([',', '"']).split(' ').next().unwrap_or_default().to_string();
            out.entry(name.clone()).or_default().push(dep);
        }
    }
    out
}

/// The denial `name` falls under, if any.
fn denied(name: &str) -> Option<&'static (&'static str, &'static str)> {
    DENIED.iter().find(|(d, _)| if d.ends_with('-') { name.starts_with(d) } else { name == *d || name.starts_with(&format!("{d}-")) })
}

/// Every denied crate in the dependency tree of `root` in `lock`.
fn found(lock: &str, root: &str) -> Vec<String> {
    let all = packages(lock);
    let (mut seen, mut todo, mut out) = (BTreeSet::new(), vec![root.to_string()], Vec::new());
    while let Some(p) = todo.pop() {
        if !seen.insert(p.clone()) {
            continue;
        }
        if let Some((d, why)) = denied(&p) {
            out.push(format!("Cargo.lock: 333-nano depends on {p} (denied as {d}: {why})"));
        }
        todo.extend(all.get(&p).into_iter().flatten().cloned());
    }
    out
}

/// Every denied crate `333-nano` would carry.
pub(crate) fn check(root: &Path) -> io::Result<Vec<String>> {
    Ok(found(&fs::read_to_string(root.join("Cargo.lock"))?, "n333-nano"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_denied_crate_anywhere_in_the_tree_and_only_there() {
        let lock = "[[package]]\nname = \"n333-nano\"\ndependencies = [\n \"a\",\n]\n\n[[package]]\nname = \"a\"\ndependencies = [\n \"tor-rtcompat 0.1.0\",\n \"rustls\",\n]\n\n[[package]]\nname = \"tor-rtcompat\"\n\n[[package]]\nname = \"rustls\"\n\n[[package]]\nname = \"other\"\ndependencies = [\n \"openssl-sys\",\n]\n\n[[package]]\nname = \"openssl-sys\"\n";
        let got = found(lock, "n333-nano");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got.first().is_some_and(|g| g.contains("tor-rtcompat")));
        assert!(denied("openssl-sys").is_some() && denied("eframe").is_some() && denied("rustls").is_none() && denied("ring").is_none());
    }
}
