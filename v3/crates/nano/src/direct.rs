//! `333-nano direct`: a node that ran through Tor or a VPN connects directly only
//! when its user says so here, told first what others then see
//! (`n333_modkit::way`). `direct` alone says that and changes nothing; `direct
//! yes` does it. Everything else that takes Tor or the VPN away leaves the node
//! held back, and says so with the same words.

use crate::catalog::say;
use crate::io_error;
use crate::life::ask;
use n333_modkit::{Registry, TRANSPORTS, Way, way};
use n333_run_std::Home;

/// The last release that goes out directly once its Tor is off.
const LAST_WITHOUT: &str = "0.333.0";

/// The command that brings Tor back: `there` says whether `name` is installed.
fn back(name: &str, there: bool) -> String {
    format!("333-nano module {} {name}", if there { "on" } else { "add" })
}

fn back_here(home: &Home, name: Option<&str>) -> String {
    let have = Registry::of_home(&home.dir).modules().unwrap_or_default();
    // Another Tor module that is still there does as well as the one used last.
    let there = have.iter().map(|m| m.name.as_str()).filter(|n| TRANSPORTS.contains(n)).max_by_key(|n| Some(*n) == name);
    back(there.or(name).unwrap_or("arti"), there.is_some())
}

/// Why nothing leaves and what brings it back: Tor is off, or (no `name`) how the
/// node connected cannot be read.
fn why(name: Option<&str>, back: &str) -> String {
    say(if name.is_some() { "direct.held" } else { "direct.lost" }, &[back])
}

/// The line that says the node is held back, on a line of its own, or nothing. With
/// its kill switch off it is not held: it says that it connects directly.
pub(crate) fn held_line(home: &Home) -> String {
    match way::state(&home.dir).map(|s| (s.way, s.kill_switch)) {
        Ok((Way::Held(t), false)) => format!("\n{}", say("status.direct_held", &[&back_here(home, t.as_deref())])),
        Ok((Way::Held(t), true)) => format!("\n{}", why(t.as_deref(), &back_here(home, t.as_deref()))),
        Ok(_) => String::new(),
        Err(e) => format!("\n{}", io_error(&home.dir.join("modules"), &e)),
    }
}

/// Refuses what needs the network while the node is held back.
pub(crate) fn not_held(home: &Home) -> Result<(), String> {
    let line = held_line(home);
    if line.is_empty() || way::state(&home.dir).is_ok_and(|s| !s.kill_switch) { Ok(()) } else { Err(line.trim_start().to_string()) }
}

/// The same line from a `status` answer, when it says the node is held back.
pub(crate) fn in_status(lines: &str) -> Option<String> {
    let back = tor_back(lines)?;
    if lines.lines().any(|l| l == "kill-switch off") {
        return None;
    }
    Some(why(Some("arti").filter(|_| !lines.lines().any(|l| l == "way-held -")), &back))
}

/// The command that brings Tor back, when a `status` answer says that none is on.
pub(crate) fn tor_back(lines: &str) -> Option<String> {
    let name = Some(lines.lines().find_map(|l| l.strip_prefix("way-held "))?).filter(|n| *n != "-");
    let there = |n: &str| lines.lines().any(|l| l.starts_with(&format!("module {n} ")));
    let first = TRANSPORTS.into_iter().filter(|n| there(n)).max_by_key(|n| Some(*n) == name);
    Some(back(first.or(name).unwrap_or("arti"), first.is_some()))
}

/// Before a Tor module is switched off or removed: a node running through one
/// has the home remember it. A node of this release did as it started; the one
/// running may be older.
pub(crate) fn leaving(home: &Home, reg: &Registry) -> Result<(), String> {
    let Some(t) = reg.transport().map_err(|e| e.to_string())? else { return Ok(()) };
    let runs = ask(home, "status").is_some_and(|s| s.lines().any(|l| l.starts_with(&format!("transport {t} "))));
    if runs { way::settle(&home.dir).map(drop).map_err(|e| io_error(&home.dir, &e)) } else { Ok(()) }
}

/// Before `333-nano update rollback` puts `version` back: a release that does not
/// hold a node back would send this one out directly at once, so it is refused
/// while the node is held.
pub(crate) fn rolls_back_to(home: &Home, version: &str) -> Result<(), String> {
    let holds = n333_modkit::manifest::newer(version, LAST_WITHOUT);
    if holds || !matches!(way::way(&home.dir), Ok(Way::Held(_)) | Err(_)) { Ok(()) } else { Err(say("direct.old", &[version])) }
}

/// The warning that comes with putting back a release that does not hold a node
/// back, for a home that runs through Tor or a VPN.
pub(crate) fn rolled_back_to(home: &Home, version: &str) -> String {
    let holds = n333_modkit::manifest::newer(version, LAST_WITHOUT);
    if !holds && !matches!(way::way(&home.dir), Ok(Way::Direct)) { format!("\n{}", say("direct.old_way", &[version])) } else { String::new() }
}

/// Refuses to bring a name used before into a home that does not say how it
/// connects: whether others may see this computer's address with that name is
/// for its owner to say first (`--with arti`, `--vpn NAME`, `--direct`).
pub(crate) fn chosen_for_a_used_name(home: &Home) -> Result<(), String> {
    not_held(home)?;
    let open = way::way(&home.dir).map_err(|e| io_error(&home.dir, &e))? == Way::Direct;
    if open && !way::recorded(&home.dir) { Err(say("direct.choose", &[])) } else { Ok(()) }
}

/// Writes down how a home whose name is being made connects, and says it when
/// that is directly.
pub(crate) fn first_way(home: &Home) -> Result<String, String> {
    let s = way::settle(&home.dir).map_err(|e| io_error(&home.dir, &e))?;
    Ok(if s.way == Way::Direct { format!("\n\n{}", say("direct.first", &[])) } else { String::new() })
}

/// Goes directly from now on: every Tor module off and no VPN named, then the
/// choice written down. Cut short in between, the node is held back, not sent out.
pub(crate) fn choose(home: &Home) -> Result<(), String> {
    let reg = Registry::of_home(&home.dir);
    for m in reg.modules().map_err(|e| e.to_string())?.iter().filter(|m| TRANSPORTS.contains(&m.name.as_str())) {
        reg.set_off(&m.name, true).map_err(|e| e.to_string())?;
    }
    crate::vpn::unname(home)?;
    way::choose_direct(&home.dir).map_err(|e| io_error(&home.dir, &e))
}

/// `direct`: what connecting directly shows. `direct yes`: connects so.
pub(crate) fn command(home: &Home, rest: &[&str]) -> Result<String, String> {
    if !matches!(rest, [] | ["yes"]) {
        return Err(say("usage", &[]));
    }
    let now = way::state(&home.dir).map_err(|e| io_error(&home.dir, &e))?;
    let vpn = now.vpn.as_deref().and_then(n333_run_std::vpn::Choice::parse).map(|c| c.name).unwrap_or_default();
    // What it went through, and what stays or comes back unless its user says yes.
    let (what, stay) = match &now.way {
        Way::Direct => {
            if !rest.is_empty() {
                choose(home)?;
            }
            return Ok(say("direct.now", &[]));
        }
        Way::Tor(_) => ("direct.what_tor", say("direct.stays_tor", &[])),
        Way::Vpn => ("direct.what_vpn", say("direct.stays_vpn", &[&vpn])),
        Way::Held(Some(t)) => ("direct.what_tor", say("direct.back", &[&back_here(home, Some(t))])),
        Way::Held(None) => ("direct.what_lost", say("direct.back", &[&back_here(home, None)])),
    };
    if rest.is_empty() {
        return Ok([say(what, &[]), say("direct.yes", &[]), stay].join("\n"));
    }
    choose(home)?;
    let told = crate::manage::tell(home).map(|t| format!("\n{t}")).unwrap_or_default();
    let again = match &now.way {
        Way::Vpn => format!("333-nano vpn {vpn}"),
        Way::Tor(t) | Way::Held(Some(t)) => back_here(home, Some(t)),
        _ => back_here(home, None),
    };
    Ok(say("direct.done", &[&again]) + &told)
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
        home.save_settings(&n333_run_std::Settings::default()).unwrap();
        let key = SourceKey::of_seed(&n333_crypto::Seed::from_bytes([1; 32]));
        let reg = Registry::of_home(&home.dir);
        reg.record(Installed { name: "arti".into(), version: "0.333.0".into(), sha256: n333_modkit::manifest::sha256(b"arti"), key }).unwrap();
        std::fs::write(reg.program("arti"), b"arti").unwrap();
        way::settle(&home.dir).unwrap();
        home
    }

    fn held() -> Way {
        Way::Held(Some("arti".into()))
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
        assert_eq!(now(), held());
        let what = command(&h, &[]).unwrap();
        assert!(what.contains("IP address") && what.contains("333-nano direct yes"), "{what}");
        assert_eq!(now(), held(), "asking changes nothing");
        for wrong in [&["no"][..], &["Yes"], &["yes", "yes"]] {
            assert!(command(&h, wrong).is_err() && now() == held(), "{wrong:?}");
        }
        command(&h, &["yes"]).unwrap();
        assert_eq!(now(), Way::Direct);
        assert!(held_line(&h).is_empty() && not_held(&h).is_ok());
        assert_eq!(command(&h, &[]).unwrap(), say("direct.now", &[]));
        // Straight from a Tor that is on: one command, and Tor is off with it.
        module(&h, &["on", "arti"]).unwrap();
        way::settle(&h.dir).unwrap();
        assert!(command(&h, &[]).unwrap().contains(&say("direct.stays_tor", &[])));
        command(&h, &["yes"]).unwrap();
        assert_eq!((now(), Registry::of_home(&h.dir).off().unwrap()), (Way::Direct, vec!["arti".to_string()]));
        let _ = std::fs::remove_dir_all(&h.dir);
    }

    #[test]
    fn a_held_home_downloads_nothing_and_gets_its_tor_back_without_a_download() {
        let h = home("back");
        let said = module(&h, &["remove", "arti"]).unwrap();
        assert!(said.contains("333-nano module add arti"), "{said}");
        assert!(module(&h, &["add", "meet"]).unwrap_err().contains("333-nano status"));
        assert!(module(&h, &["add", "tor"]).unwrap_err().contains("333-nano direct"));
        assert!(crate::manage::update_self(&h).unwrap_err().contains("333-nano status"));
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
    fn a_name_used_before_comes_in_only_once_its_owner_said_how() {
        let h = home("used");
        assert!(chosen_for_a_used_name(&h).is_ok(), "Tor is on");
        module(&h, &["off", "arti"]).unwrap();
        assert!(chosen_for_a_used_name(&h).unwrap_err().contains("333-nano module on arti"), "held");
        std::fs::remove_file(h.dir.join(way::FILE)).unwrap();
        let said = chosen_for_a_used_name(&h).unwrap_err();
        assert!(["--with arti", "--vpn NAME", "--direct"].iter().all(|w| said.contains(w)), "{said}");
        command(&h, &["yes"]).unwrap();
        assert!(chosen_for_a_used_name(&h).is_ok());
        let _ = std::fs::remove_dir_all(&h.dir);
    }

    #[test]
    fn status_says_how_to_get_tor_back() {
        assert!(in_status("way-held arti\nmodule arti version=1 state=off\n").unwrap().contains("module on arti"));
        assert!(in_status("way-held tor\n").unwrap().contains("module add tor"));
        assert!(in_status("way-held -\n").unwrap().contains("cannot be read"));
        assert!(in_status("transport arti ready=0\n").is_none());
        assert!(in_status("way-held arti\nkill-switch off\nway-now none\n").is_none(), "the kill switch off");
    }
}
