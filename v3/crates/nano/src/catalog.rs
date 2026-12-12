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
    const KEYS: [&str; 146] = [
        "restore.looking",
        "restore.found",
        "restore.not_found",
        "restore.done",
        "restore.done_moved",
        "rotate.moved",
        "rotate.not_yet",
        "status.ahead",
        "status.ahead_ready",
        "time.days",
        "time.years",
        "name.bad_threes",
        "name.looking",
        "name.progress",
        "name.found",
        "name.stopped",
        "status.threes",
        "begin.bad_file",
        "status.tag_own",
        "status.tags",
        "status.tag_row",
        "status.tag_affiliation",
        "status.tag_place",
        "status.tag_message",
        "tag.affiliation",
        "tag.message",
        "tag.none",
        "tag.bad_place",
        "tag.bad_word",
        "tag.bad_number",
        "tag.node_told",
        "tag.not_running",
        "begin.done",
        "begin.exists",
        "begin.no_file",
        "enter.done",
        "enter.no_genesis",
        "enter.no_source",
        "error",
        "invite.none",
        "join.bad_invite",
        "join.done",
        "meet.moved",
        "module.already",
        "module.bad_key",
        "module.bad_setting",
        "module.bad_url",
        "module.current",
        "module.file_changed",
        "module.file_unlisted",
        "module.installed",
        "module.no_source",
        "module.official_on",
        "module.official_off",
        "module.node_restarted",
        "module.node_told",
        "module.none",
        "module.no_previous",
        "module.rolled_back",
        "module.not_installed",
        "module.not_module",
        "module.one_transport",
        "module.reinstall_gone",
        "module.removed",
        "module.restart_failed",
        "module.set",
        "module.on",
        "module.off",
        "status.module_off",
        "module.source_added",
        "module.tor_old_identity",
        "module.tor_wait",
        "module.usage",
        "module.wrong_target",
        "module.fetch_failed",
        "module.too_large",
        "module.need_curl",
        "module.no_downloader",
        "module.manifest_unsigned",
        "module.manifest_malformed",
        "module.manifest_digests",
        "module.manifest_old",
        "module.file_mismatch",
        "module.no_trusted_key",
        "module.no_build",
        "no_identity",
        "not_running",
        "start.done",
        "start.no_service",
        "start.running",
        "start.ended",
        "start.service",
        "start.service_failed",
        "start.warning",
        "status.alone",
        "status.lost",
        "status.believers",
        "status.estimate",
        "status.counted",
        "status.watched",
        "status.your_nodes",
        "status.same",
        "node.bad_count",
        "node.added",
        "node.exists",
        "node.copied",
        "node.made",
        "status.columns",
        "status.connected",
        "status.reached",
        "status.neighbours",
        "status.none_yet",
        "status.no_address",
        "status.address_next",
        "status.door_next",
        "status.address_none_next",
        "time.seconds",
        "time.minutes",
        "time.hours",
        "status.first",
        "status.head",
        "status.module",
        "status.module_busy",
        "status.module_down",
        "status.module_ready",
        "status.took",
        "status.tor_ready",
        "status.encrypt",
        "status.tor_wait",
        "status.twice",
        "status.you",
        "stop.done",
        "stop.unregistered",
        "unknown",
        "update.current",
        "update.done",
        "update.restarted",
        "update.no_previous",
        "update.rolled_back",
        "usage",
        "with.failed",
        "status.joining",
        "status.no_file",
        "status.refused.pin",
        "status.refused.genesis",
        "status.refused.no-network",
    ];

    #[test]
    fn every_key_is_in_the_catalog() {
        for k in KEYS {
            assert_ne!(say(k, &[]), k, "{k} missing from catalog.txt");
        }
        assert_eq!(say("stop.done", &[]), "The node stopped.");
        assert!(say("status.head", &["5", "60"]).starts_with("Epoch 5 (60 seconds)"));
    }
}
