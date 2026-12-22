//! `333-nano direct`: a node that ran through Tor connects without it only when
//! its user says so here, told first what others then see
//! (`n333_modkit::way`). `direct` alone says that and changes nothing; `direct
//! yes` does it. Everything else that takes Tor away (its module switched off,
//! removed, lost) leaves the node held back, and says so with the same words.

use crate::catalog::say;
use crate::io_error;
use crate::life::ask;
use n333_modkit::{Registry, TRANSPORTS, Way, way};
use n333_run_std::Home;

/// The last release that goes out directly once its Tor is off.
const LAST_WITHOUT: &str = "0.333.0";

/// The command that brings Tor back: `installed` says whether `name` is there to
/// switch on.
fn back(name: &str, installed: bool) -> String {
    format!("333-nano module {} {name}", if installed { "on" } else { "add" })
}

fn back_here(home: &Home, name: &str) -> String {
    let have = Registry::of_home(&home.dir).modules().unwrap_or_default();
    // Another Tor module that is still there does as well as the one used last.
    let there = have.iter().map(|m| m.name.as_str()).filter(|n| TRANSPORTS.contains(n)).max_by_key(|n| *n == name);
    back(there.unwrap_or(name), there.is_some())
}

/// The line that says the node is held back, on a line of its own, or nothing.
pub(crate) fn held_line(home: &Home) -> String {
    n333_run_std::held(home).map_or_else(String::new, |t| format!("\n{}", say("direct.held", &[&back_here(home, &t)])))
}

/// Refuses what needs the network while the node is held back.
pub(crate) fn not_held(home: &Home) -> Result<(), String> {
    let line = held_line(home);
    if line.is_empty() { Ok(()) } else { Err(line.trim_start().to_string()) }
}

/// The same line from a `status` answer, when it says the node is held back.
pub(crate) fn in_status(lines: &str) -> Option<String> {
    let name = lines.lines().find_map(|l| l.strip_prefix("tor-held "))?;
    let there = lines.lines().any(|l| l.starts_with(&format!("module {name} ")));
    Some(say("direct.held", &[&back(name, there)]))
}

/// Before a Tor module is switched off or removed: a node running through one
/// has the home remember it. A node of this release did as it started; the one
/// running may be older.
pub(crate) fn leaving(home: &Home, reg: &Registry) -> Result<(), String> {
    let Some(t) = reg.transport().map_err(|e| e.to_string())? else { return Ok(()) };
    let runs = ask(home, "status").is_some_and(|s| s.lines().any(|l| l.starts_with(&format!("transport {t} "))));
    if runs { way::ran_through_tor(&home.dir, &t).map_err(|e| io_error(&home.dir, &e)) } else { Ok(()) }
}

/// Before `333-nano update rollback` puts `version` back: a release that does not
/// hold a node back would send this one out directly at once, so it is refused
/// while the node is held.
pub(crate) fn rolls_back_to(home: &Home, version: &str) -> Result<(), String> {
    let holds = n333_modkit::manifest::newer(version, LAST_WITHOUT);
    if holds || !matches!(way::way(&home.dir), Ok(Way::Held(_)) | Err(_)) { Ok(()) } else { Err(say("direct.old", &[version])) }
}

/// The warning that comes with putting back a release that does not hold a node
/// back, for a home that runs through Tor.
pub(crate) fn rolled_back_to(home: &Home, version: &str) -> String {
    let holds = n333_modkit::manifest::newer(version, LAST_WITHOUT);
    if !holds && matches!(way::way(&home.dir), Ok(Way::Tor(_))) { format!("\n{}", say("direct.old_tor", &[version])) } else { String::new() }
}

/// `direct`: what connecting without Tor shows. `direct yes`: connects without it.
pub(crate) fn command(home: &Home, rest: &[&str]) -> Result<String, String> {
    let now = way::way(&home.dir).map_err(|e| io_error(&home.dir, &e))?;
    let name = match (&now, rest) {
        (_, [_, _, ..]) => return Err(say("usage", &[])),
        (_, [w]) if *w != "yes" => return Err(say("usage", &[])),
        (Way::Direct, _) => return Ok(say("direct.now", &[])),
        (Way::Tor(t) | Way::Held(t), _) => t.clone(),
    };
    if rest.is_empty() {
        let stay = if matches!(now, Way::Tor(_)) { say("direct.stays", &[]) } else { say("direct.back", &[&back_here(home, &name)]) };
        return Ok(say("direct.what", &[]) + "\n" + &stay);
    }
    let reg = Registry::of_home(&home.dir);
    // Off first: cut short in between, the node is held back, not sent out.
    for m in reg.modules().map_err(|e| e.to_string())?.iter().filter(|m| TRANSPORTS.contains(&m.name.as_str())) {
        reg.set_off(&m.name, true).map_err(|e| e.to_string())?;
    }
    way::choose_direct(&home.dir).map_err(|e| io_error(&home.dir, &e))?;
    let told = crate::manage::tell(home).map(|t| format!("\n{t}")).unwrap_or_default();
    Ok(say("direct.done", &[&back_here(home, &name)]) + &told)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_modkit::{Installed, SourceKey};

    fn home(tag: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("n333-nano-direct-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let home = Home::new(dir);
        let key = SourceKey::of_seed(&n333_crypto::Seed::from_bytes([1; 32]));
        let reg = Registry::of_home(&home.dir);
        reg.record(Installed { name: "arti".into(), version: "0.333.0".into(), sha256: n333_modkit::manifest::sha256(b"arti"), key }).unwrap();
        std::fs::write(reg.program("arti"), b"arti").unwrap();
        way::ran_through_tor(&home.dir, "arti").unwrap();
        home
    }

    fn module(home: &Home, words: &[&str]) -> Result<String, String> {
        crate::manage::command(home, words)
    }

    #[test]
    fn tor_off_holds_until_the_user_says_yes() {
        let h = home("yes");
        let now = || way::way(&h.dir).unwrap();
        let said = module(&h, &["off", "arti"]).unwrap();
        assert!(said.contains("nothing of 333 leaves") && said.contains("333-nano module on arti"), "{said}");
        assert_eq!(now(), Way::Held("arti".into()));
        let what = command(&h, &[]).unwrap();
        assert!(what.contains("IP address") && what.contains("333-nano direct yes"), "{what}");
        assert_eq!(now(), Way::Held("arti".into()), "asking changes nothing");
        for wrong in [&["no"][..], &["Yes"], &["yes", "yes"]] {
            assert!(command(&h, wrong).is_err() && now() == Way::Held("arti".into()), "{wrong:?}");
        }
        command(&h, &["yes"]).unwrap();
        assert_eq!(now(), Way::Direct);
        assert!(held_line(&h).is_empty() && not_held(&h).is_ok());
        assert_eq!(command(&h, &[]).unwrap(), say("direct.now", &[]));
        // Straight from a Tor that is on: one command, and Tor is off with it.
        module(&h, &["on", "arti"]).unwrap();
        way::ran_through_tor(&h.dir, "arti").unwrap();
        assert!(command(&h, &[]).unwrap().contains(&say("direct.stays", &[])));
        command(&h, &["yes"]).unwrap();
        assert_eq!((now(), Registry::of_home(&h.dir).off().unwrap()), (Way::Direct, vec!["arti".to_string()]));
        let _ = std::fs::remove_dir_all(&h.dir);
    }

    #[test]
    fn a_held_home_downloads_nothing_and_gets_its_tor_back_without_a_download() {
        let h = home("back");
        let said = module(&h, &["remove", "arti"]).unwrap();
        assert!(said.contains("333-nano module add arti"), "{said}");
        for words in [&["add", "meet"][..], &["add", "tor"]] {
            assert!(module(&h, words).unwrap_err().contains("333-nano direct"), "{words:?}");
        }
        assert!(crate::manage::update_self(&h).unwrap_err().contains("333-nano direct"));
        module(&h, &["add", "arti"]).unwrap();
        assert_eq!(way::way(&h.dir).unwrap(), Way::Tor("arti".into()), "the copy kept as it was removed");
        let _ = std::fs::remove_dir_all(&h.dir);
    }

    #[test]
    fn a_release_that_does_not_hold_comes_back_only_while_nothing_is_held() {
        let h = home("old");
        assert!(rolls_back_to(&h, "0.333.0").is_ok() && rolled_back_to(&h, "0.333.0").contains("0.333.0"), "Tor carries it");
        assert!(rolled_back_to(&h, "0.334.0").is_empty());
        module(&h, &["off", "arti"]).unwrap();
        assert!(rolls_back_to(&h, "0.33.3").is_err() && rolls_back_to(&h, "0.333.0").is_err() && rolls_back_to(&h, "0.333.1").is_ok());
        command(&h, &["yes"]).unwrap();
        assert!(rolls_back_to(&h, "0.333.0").is_ok());
        let _ = std::fs::remove_dir_all(&h.dir);
    }

    #[test]
    fn a_vpn_is_a_way_of_its_own() {
        let h = home("vpn");
        module(&h, &["off", "arti"]).unwrap();
        let mut s = h.settings().unwrap();
        s.vpn = n333_run_std::vpn::Choice::parse("wg-none0");
        h.save_settings(&s).unwrap();
        assert!(held_line(&h).is_empty(), "the VPN lock carries it, or nothing does");
        s.vpn = None;
        h.save_settings(&s).unwrap();
        assert!(!held_line(&h).is_empty(), "the lock taken off");
        let _ = std::fs::remove_dir_all(&h.dir);
    }

    #[test]
    fn status_says_how_to_get_tor_back() {
        assert!(in_status("tor-held arti\nmodule arti version=1 state=off\n").unwrap().contains("module on arti"));
        assert!(in_status("tor-held tor\n").unwrap().contains("module add tor"));
        assert!(in_status("transport arti ready=0\n").is_none());
    }
}
