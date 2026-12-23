//! `333-nano kill-switch`: whether nothing leaves while Tor or the VPN of this node
//! is gone (`n333_modkit::way`). On unless its user turned it off. Off, the node
//! connects directly until its way is back, so for a node through Tor `off` first
//! says what others can see then and changes nothing; `off yes` does it, also for
//! scripts. For a VPN `off` does it and says so.

use crate::catalog::say;
use crate::io_error;
use n333_modkit::way::{self, State, Way};
use n333_run_std::Home;

const fn tor(s: &State) -> bool {
    matches!(s.way, Way::Tor(_) | Way::Held(_))
}

/// What the kill switch does now, for a node that has one.
fn shown(on: bool, tor: bool) -> String {
    say(
        match (on, tor) {
            (true, true) => "kill.on_tor",
            (true, false) => "kill.on_vpn",
            (false, true) => "kill.off_tor",
            (false, false) => "kill.off_vpn",
        },
        &[],
    )
}

/// Runs `333-nano kill-switch [on|off [yes]]`.
pub(crate) fn command(home: &Home, rest: &[&str]) -> Result<String, String> {
    let state = || way::state(&home.dir).map_err(|e| io_error(&home.dir, &e));
    let on = match rest {
        [] => None,
        ["on"] => Some(true),
        ["off"] | ["off", "yes"] => Some(false),
        _ => return Err(say("usage", &[])),
    };
    let now = state()?;
    if !now.has_kill_switch() {
        return match &now.way {
            Way::Direct if on.is_none() => Ok(say("kill.none", &[])),
            Way::Direct => Err(say("kill.none", &[])),
            _ => Err(crate::direct::held_line(home).trim_start().to_string()),
        };
    }
    let Some(on) = on else { return Ok(shown(now.kill_switch, tor(&now))) };
    if !on && now.kill_switch && tor(&now) && rest.len() == 1 {
        return Err(say("kill.ask", &[]));
    }
    way::set_kill_switch(&home.dir, on).map_err(|e| io_error(&home.dir.join(way::KILL_SWITCH), &e))?;
    let told = crate::manage::tell(home).map(|t| format!("\n{t}")).unwrap_or_default();
    Ok(shown(state()?.kill_switch, tor(&now)) + &told)
}

/// What `status` says of the kill switch.
pub(crate) struct Said {
    /// Where the node goes instead while its way is gone, or is about to go.
    pub(crate) instead: Option<String>,
    /// The kill switch itself.
    pub(crate) line: String,
}

/// Reads the kill switch in a `status` answer: nothing for a node that connects
/// directly, and for a release that knows no kill switch.
pub(crate) fn in_status(lines: &str) -> Option<Said> {
    let value = |k: &str| lines.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(' '));
    let on = value("kill-switch")? != "off";
    let tor = value("transport").is_some();
    let vpn = value("vpn").and_then(|v| v.split(' ').next()).unwrap_or_default();
    let now = value("way-now").and_then(|w| w.split(' ').next()).unwrap_or("none");
    let instead = match (now, tor) {
        _ if on => None,
        ("direct", _) if let Some(back) = crate::direct::tor_back(lines) => Some(say("status.direct_held", &[&back])),
        ("direct", true) => Some(say("status.direct_tor", &[])),
        ("direct", false) => Some(say("status.direct_vpn", &[vpn])),
        ("vpn", true) => Some(say("status.vpn_for_tor", &[vpn])),
        ("none", true) => Some(say("status.soon_tor", &[])),
        ("none", false) => Some(say("status.soon_vpn", &[vpn])),
        _ => None,
    };
    Some(Said { instead, line: shown(on, tor) })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn tor_asks_once_and_a_vpn_says_it() {
        let dir = std::env::temp_dir().join(format!("n333-nano-kill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        home.save_settings(&n333_run_std::Settings::default()).unwrap();
        let on = || way::state(&dir).unwrap().kill_switch;
        assert!(command(&home, &[]).unwrap().contains("connects directly"));
        assert!(command(&home, &["off", "yes"]).is_err() && command(&home, &["on"]).is_err());
        way::choose_vpn(&dir, "wg0").unwrap();
        assert!(command(&home, &[]).unwrap().contains("Kill switch: on"));
        let said = command(&home, &["off"]).unwrap();
        assert!(said.contains("IP address") && !on(), "{said}");
        assert!(command(&home, &["on"]).unwrap().contains("Kill switch: on") && on());
        way::keep_to_tor(&dir).unwrap();
        let asked = command(&home, &["off"]).unwrap_err();
        assert!(asked.contains("IP address") && asked.contains("333-nano kill-switch off yes") && on(), "{asked}");
        for wrong in [&["no"][..], &["OFF"], &["off", "no"], &["on", "yes"], &["off", "yes", "yes"]] {
            assert!(command(&home, wrong).is_err() && on(), "{wrong:?}");
        }
        command(&home, &["off", "yes"]).unwrap();
        assert!(!on());
        assert!(command(&home, &["off"]).is_ok(), "off already: nothing to ask");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_says_which_way_the_node_goes() {
        let instead = |s: &str| in_status(s).unwrap().instead;
        assert!(in_status("vpn wg0 up=0 socks=127.0.0.1:1\n").is_none(), "an older node");
        assert_eq!(instead("vpn wg0 up=0 socks=127.0.0.1:1\nkill-switch on\nway-now none\n"), None);
        assert_eq!(instead("transport arti ready=1\nkill-switch off\nway-now tor\n"), None);
        let d = "kill-switch off\nway-now direct socks=127.0.0.1:9\n";
        assert!(instead(&format!("vpn wg0 up=0 socks=127.0.0.1:1\n{d}")).unwrap().contains("wg0"));
        assert!(instead(&format!("transport arti ready=0\n{d}")).unwrap().contains("Tor"));
        assert!(instead(&format!("transport arti ready=0\nway-held arti\n{d}")).unwrap().contains("module add arti"));
    }
}
