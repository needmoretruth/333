//! The user's text, read from `catalog.txt` so that wording changes never touch code.

const CATALOG: &str = include_str!("../catalog.txt");

/// The message `key` with each `{}` replaced by the next of `values`. An unknown key
/// shows as itself, which a test rules out for every key the program uses.
pub(crate) fn say(key: &str, values: &[&str]) -> String {
    let raw = CATALOG.lines().find_map(|l| l.strip_prefix(key).and_then(|r| r.trim_start().strip_prefix('=')).map(str::trim)).unwrap_or(key);
    let mut out = String::new();
    let mut parts = raw.split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for (i, part) in parts.enumerate() {
        out.push_str(values.get(i).copied().unwrap_or(""));
        out.push_str(part);
    }
    out.replace("\\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key the program uses (kept with the code that uses them).
    const KEYS: [&str; 30] = [
        "usage",
        "unknown",
        "begin.done",
        "begin.exists",
        "begin.no_file",
        "begin.bad_file",
        "join.done",
        "join.bad_invite",
        "enter.done",
        "enter.no_genesis",
        "enter.no_source",
        "meet.no_listen",
        "status.links",
        "status.estimate",
        "status.first",
        "no_identity",
        "start.done",
        "stop.done",
        "not_running",
        "invite.none",
        "status.head",
        "status.joining",
        "status.no_file",
        "status.refused.pin",
        "status.refused.genesis",
        "status.refused.no-network",
        "status.twice",
        "status.columns",
        "status.you",
        "error",
    ];

    #[test]
    fn every_key_is_in_the_catalog() {
        for k in KEYS {
            assert_ne!(say(k, &[]), k, "{k} missing from catalog.txt");
        }
        assert_eq!(say("stop.done", &[]), "The node stopped.");
        assert!(say("status.head", &["5", "60", "3"]).starts_with("Epoch 5 (60 seconds)"));
    }
}
