//! Setting a home's settings back to how they are at first (`333-nano reset settings`).
//!
//! Not every line of `settings` is a setting to put back. What says which network a name
//! belongs to, how the home connects and what the name says of itself stays: a name
//! whose `net` or `genesis` changed is a name of nowhere, and a home that went through
//! Tor or a VPN and then goes directly has shown its address for good.
//!
//! | stays | why |
//! |---|---|
//! | `net`, `genesis`, `height`, `switch`, `join` | the network of the name, and its way in |
//! | `vpn`, `vpn-dns`, `mod.arti.*`, `mod.tor.*` | how the home connects |
//! | `affiliation`, `message` | what the name says to others |
//! | `mod.archive.*`, `mod.esp32.images` | where the history this home keeps lies and how much of it; where the app's own files are |
//! | in a network of its own: `seed`, `meet`, `mainline`, `contacts`, `pin`, `default-sources`, `mainline-dht`, `nearby`, `listen`, `bind` | nothing else leads there, and the public places to ask would learn of it |
//!
//! All else is as at first, the kill switch on among it. Which modules are installed and
//! on is not in this file, and stays.

use crate::home::{Home, Settings};
use crate::node::PINNED_GENESIS;
use n333_modkit::way;
use std::io;
use std::path::PathBuf;

/// The settings of modules that stay.
const KEPT: [&str; 4] = ["mod.arti.", "mod.tor.", "mod.archive.", "mod.esp32.images"];

/// Whether `s` is a home of the network this program was built to enter.
fn of_the_network(s: &Settings) -> bool {
    let named = s.genesis.as_deref();
    s.net == n333_rules::MAIN_EPOCH_SECONDS && PINNED_GENESIS.is_some_and(|g| named.is_none_or(|n| n == g.text()))
}

/// `s` with every setting that is one as at first. `history` is what this app keeps of
/// what its node saw: the nano none, 333 Standard [`n333_engine::HISTORY_STANDARD`].
#[must_use]
pub fn as_at_first(s: &Settings, history: u32) -> Settings {
    let s = s.clone();
    let first = Settings {
        net: s.net,
        genesis: s.genesis.clone(),
        height: s.height,
        switch: s.switch,
        join: s.join.clone(),
        vpn: s.vpn.clone(),
        vpn_dns: s.vpn_dns.clone(),
        affiliation: s.affiliation.clone(),
        message: s.message.clone(),
        modules: s.modules.iter().filter(|(k, _)| KEPT.iter().any(|p| k.starts_with(p))).cloned().collect(),
        history,
        ..Settings::default()
    };
    if of_the_network(&s) {
        return first;
    }
    Settings {
        seeds: s.seeds,
        meets: s.meets,
        mainline: s.mainline,
        contacts: s.contacts,
        pinned: s.pinned,
        default_sources: s.default_sources,
        mainline_dht: s.mainline_dht,
        nearby: s.nearby,
        listen: s.listen,
        bind: s.bind,
        ..first
    }
}

/// The lines `s` is saved as, but for those of modules.
fn lines(s: &Settings) -> Vec<(&'static str, String)> {
    let word = |b: bool| if b { "on".to_string() } else { "off".to_string() };
    let one = |v: &Option<String>| v.clone().unwrap_or_default();
    let many = |v: &[String]| v.join(", ");
    vec![
        ("listen", one(&s.listen)),
        ("bind", one(&s.bind)),
        ("websocket", one(&s.websocket)),
        ("pin", many(&s.pinned)),
        ("watch", s.watch.to_string()),
        ("inherit-age", word(s.inherit_age)),
        ("neighbours", s.neighbours.to_string()),
        ("nearby", word(s.nearby)),
        ("seed", many(&s.seeds)),
        ("meet", many(&s.meets)),
        ("mainline", many(&s.mainline)),
        ("contacts", one(&s.contacts)),
        ("default-sources", word(s.default_sources)),
        ("mainline-dht", word(s.mainline_dht)),
        ("encrypt", s.encrypt.word().to_string()),
        ("serve", word(s.serve)),
        ("push", word(s.push)),
        ("relay", word(s.relay)),
        ("lookups", word(s.lookups)),
        ("history", s.history.to_string()),
    ]
}

/// A setting that changes: its name, what it says now and what it says at first. Empty:
/// it is not set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Its name in the file (`neighbours`, `mod.update.auto`).
    pub key: String,
    /// What it says now.
    pub now: String,
    /// What it says at first.
    pub first: String,
}

/// What [`as_at_first`] and the kill switch change in `home`.
///
/// # Errors
/// When its settings or how it connects cannot be read.
pub fn changes(home: &Home, history: u32) -> io::Result<Vec<Change>> {
    let s = home.settings()?;
    let first = as_at_first(&s, history);
    let mut out: Vec<Change> = Vec::new();
    if way::state(&home.dir).is_ok_and(|w| w.has_kill_switch() && !w.kill_switch) {
        out.push(Change { key: way::KILL_SWITCH.into(), now: "off".into(), first: "on".into() });
    }
    let both = lines(&s).into_iter().zip(lines(&first));
    out.extend(both.filter(|(a, b)| a != b).map(|((key, now), (_, first))| Change { key: key.into(), now, first }));
    let gone = s.modules.iter().filter(|m| !first.modules.contains(m));
    out.extend(gone.map(|(k, v)| Change { key: k.clone(), now: v.clone(), first: String::new() }));
    Ok(out)
}

/// Sets the settings of `home` back. How it connects is written down before anything
/// changes, so a home of an older release, whose settings alone said it, keeps to it.
///
/// # Errors
/// When a file cannot be read or written; the settings are then as they were.
pub fn settings(home: &Home, history: u32) -> io::Result<()> {
    let s = home.settings()?;
    let state = way::state(&home.dir)?;
    if state.has_kill_switch() {
        way::settle(&home.dir)?;
        way::set_kill_switch(&home.dir, true)?;
    }
    home.save_settings(&as_at_first(&s, history))?;
    // The list the window wrote for `contacts`: nothing names it any more.
    let own = home.dir.join("contacts");
    if as_at_first(&s, history).contacts.is_none() && s.contacts.map(PathBuf::from) == Some(own.clone()) {
        let _ = std::fs::remove_file(own);
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Settings with nothing as at first.
    fn all(net: u32) -> Settings {
        let v = |s: &str| vec![s.to_string()];
        let m = |k: &str| (k.to_string(), "x".to_string());
        Settings {
            net,
            listen: Some("192.0.2.1:3333".into()),
            bind: Some("10.0.0.1:3333".into()),
            websocket: Some("127.0.0.1:1".into()),
            height: 12,
            join: Some("p@192.0.2.2:1".into()),
            pinned: v("a"),
            watch: 7,
            inherit_age: false,
            genesis: None,
            neighbours: 20,
            nearby: false,
            seeds: v("192.0.2.3:1"),
            meets: v("m:1"),
            mainline: v("n:1"),
            default_sources: false,
            mainline_dht: false,
            contacts: Some("/x/contacts".into()),
            modules: vec![m("mod.arti.bridge"), m("mod.archive.mode"), m("mod.update.auto"), m("mod.meet.listen"), m("mod.esp32.images")],
            encrypt: crate::seal::Encrypt::Off,
            serve: false,
            push: false,
            relay: false,
            lookups: false,
            history: 5,
            affiliation: "KR".into(),
            message: "TRUTH".into(),
            switch: None,
            vpn: crate::vpn::Choice::parse("wg0"),
            vpn_dns: v("192.0.2.9:53"),
        }
    }

    #[test]
    fn a_reset_keeps_the_network_the_connection_and_what_the_name_says() {
        let s = all(n333_rules::MAIN_EPOCH_SECONDS);
        let r = as_at_first(&s, 333);
        assert_eq!((r.net, &r.genesis, r.height, &r.join, r.switch), (s.net, &s.genesis, s.height, &s.join, s.switch));
        assert_eq!((&r.vpn, &r.vpn_dns, &r.affiliation, &r.message), (&s.vpn, &s.vpn_dns, &s.affiliation, &s.message));
        assert_eq!(r.modules.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["mod.arti.bridge", "mod.archive.mode", "mod.esp32.images"]);
        let d = Settings::default();
        assert_eq!(
            (r.watch, r.neighbours, r.history, r.serve, r.push, r.relay, r.lookups, r.encrypt),
            (d.watch, d.neighbours, 333, true, true, true, true, d.encrypt)
        );
        // A lab build pins no network: there every home is of one of its own.
        if PINNED_GENESIS.is_some() {
            assert_eq!(
                (&r.listen, &r.bind, &r.seeds, &r.meets, r.nearby, r.default_sources, &r.contacts),
                (&None, &None, &d.seeds, &d.meets, true, true, &None)
            );
        }
        assert_eq!(as_at_first(&r, 333), r, "twice is once");
    }

    #[test]
    fn a_network_of_its_own_keeps_what_leads_there() {
        let s = all(60);
        let r = as_at_first(&s, 0);
        assert_eq!((&r.listen, &r.bind, &r.seeds, &r.meets, &r.mainline, &r.contacts), (&s.listen, &s.bind, &s.seeds, &s.meets, &s.mainline, &s.contacts));
        assert_eq!((r.default_sources, r.mainline_dht, r.nearby, &r.pinned), (false, false, false, &s.pinned));
        assert_eq!((r.neighbours, r.push), (8, true));
    }

    #[test]
    fn a_home_through_a_vpn_or_tor_stays_there_with_its_kill_switch_on() {
        let dir = std::env::temp_dir().join(format!("n333-reset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("identities")).unwrap();
        let home = Home::new(dir.clone());
        // Its settings alone say the VPN, as an older release left them.
        home.save_settings(&all(n333_rules::MAIN_EPOCH_SECONDS)).unwrap();
        way::set_kill_switch(&dir, false).unwrap();
        assert!(!way::state(&dir).unwrap().kill_switch);
        let said = changes(&home, 0).unwrap();
        assert_eq!(said.first().map(|c| (c.key.as_str(), c.now.as_str(), c.first.as_str())), Some(("kill-switch", "off", "on")));
        assert!(said.iter().any(|c| c.key == "mod.update.auto" && c.first.is_empty()) && !said.iter().any(|c| c.key.starts_with("vpn")));
        settings(&home, 0).unwrap();
        let after = way::state(&dir).unwrap();
        assert_eq!((after.way, after.vpn.as_deref(), after.kill_switch), (way::Way::Vpn, Some("wg0"), true));
        assert_eq!(changes(&home, 0).unwrap(), []);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
