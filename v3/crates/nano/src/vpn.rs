//! `333-nano vpn`: the VPN lock (`n333_run_std::vpn`). With a VPN chosen the node
//! connects only through it, and while it is off nothing of the node leaves.
//! Kept in the home's `way` and its settings; a running node restarts to take it.

use crate::catalog::say;
use crate::io_error;
use crate::life::ask;
use n333_modkit::{Way, way};
use n333_run_std::Home;
use n333_run_std::vpn::{Choice, Seen, find, interfaces};

/// One interface a line: name, addresses, whether it runs, whether it looks like a VPN.
fn list(seen: &[Seen]) -> String {
    let width = seen.iter().map(|s| s.name.len()).max().unwrap_or(4);
    let line = |s: &Seen| {
        let addrs = s.addrs.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        let state = if s.tunnel().is_some() { say("vpn.list_up", &[]) } else { say("vpn.list_down", &[]) };
        let kind = if s.looks_vpn() { say("vpn.list_vpn", &[]) } else { String::new() };
        format!("{:<width$}  {state:<3}  {kind:<3}  {addrs}", s.name)
    };
    if seen.is_empty() { say("vpn.list_none", &[]) } else { seen.iter().map(line).collect::<Vec<_>>().join("\n") }
}

/// What the settings hold, whether that VPN is on now, and what that means.
fn shown(choice: Option<&Choice>, kill_switch: bool, seen: &[Seen]) -> String {
    match choice {
        None => say("vpn.off", &[]),
        Some(c) if find(c, seen).is_some() => say("vpn.on_up", &[&c.name]),
        Some(c) => say(if kill_switch { "vpn.on_down" } else { "vpn.on_down_open" }, &[&c.name]),
    }
}

/// Takes the VPN out of the settings; whether they named one.
pub(crate) fn unname(home: &Home) -> Result<bool, String> {
    let mut s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    if s.vpn.take().is_none() {
        return Ok(false);
    }
    home.save_settings(&s).map(|()| true).map_err(|e| io_error(&home.dir, &e))
}

/// Locks the home to the VPN of interface `name`; `yes`: its user was told that it
/// does not look like one.
///
/// The home network's own interface picked by mistake would show this computer's
/// address as a direct connection does, so in a home that does not connect
/// directly already it takes a `yes`. Some VPNs name theirs like any other
/// (`Ethernet 3`), so it is not refused.
pub(crate) fn choose(home: &Home, name: &str, yes: bool) -> Result<(), String> {
    let seen = interfaces();
    let i = seen.iter().find(|i| i.name == name).ok_or_else(|| say("vpn.unknown", &[name]))?;
    let direct = way::recorded(&home.dir) && way::way(&home.dir).is_ok_and(|w| w == Way::Direct);
    if !(i.looks_vpn() || yes || direct) {
        return Err(say("vpn.not_one", &[name]));
    }
    let choice = Choice::of(i);
    let mut s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    way::choose_vpn(&home.dir, &choice.word()).map_err(|e| io_error(&home.dir, &e))?;
    s.vpn = Some(choice);
    home.save_settings(&s).map_err(|e| io_error(&home.dir, &e))
}

/// `vpn off`: Tor goes on without the VPN. A node that goes through the VPN alone
/// keeps to it: leaving it is connecting directly, which `333-nano direct` asks.
fn off(home: &Home) -> Result<(), String> {
    match way::way(&home.dir).map_err(|e| io_error(&home.dir, &e))? {
        Way::Vpn => return Err(say("vpn.off_asks", &[])),
        Way::Tor(_) => way::drop_vpn(&home.dir).map_err(|e| io_error(&home.dir, &e))?,
        Way::Direct | Way::Held(_) => {}
    }
    unname(home).map(drop)
}

/// Runs `333-nano vpn [NAME [yes]|off|list]`.
pub(crate) fn command(home: &Home, rest: &[&str]) -> Result<String, String> {
    let now = || way::state(&home.dir).map(|s| (s.vpn.as_deref().and_then(Choice::parse), s.kill_switch)).map_err(|e| io_error(&home.dir, &e));
    let seen = interfaces();
    match rest {
        [] => return now().map(|(vpn, kill)| shown(vpn.as_ref(), kill, &seen) + &crate::direct::held_line(home)),
        ["list"] => return Ok(list(&seen)),
        ["off"] => off(home)?,
        [name @ .., "yes"] if !name.is_empty() => choose(home, &name.join(" "), true)?,
        name => choose(home, &name.join(" "), false)?,
    }
    let node = if ask(home, "status").is_some() {
        match crate::life::restart(home) {
            Ok(()) => say("vpn.restarted", &[]),
            Err(e) => say("module.restart_failed", &[&e]),
        }
    } else {
        say("vpn.not_running", &[])
    };
    let (vpn, kill) = now()?;
    Ok(shown(vpn.as_ref(), kill, &seen) + "\n" + &node + &crate::direct::held_line(home))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_is_left_only_by_choosing_to_connect_directly() {
        let dir = std::env::temp_dir().join(format!("n333-nano-vpn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        assert_eq!(command(&home, &[]).unwrap(), "VPN lock: off.");
        assert!(command(&home, &["no-such-interface0"]).unwrap_err().contains("no-such-interface0"));
        // Any interface of this machine may be chosen; the test takes the first.
        if let Some(i) = interfaces().first() {
            if !i.looks_vpn() {
                let said = command(&home, &[&i.name]).unwrap_err();
                assert!(said.contains("does not look like a VPN") && !way::recorded(&dir), "{said}");
            }
            let set = command(&home, &[&i.name, "yes"]).unwrap();
            assert!(set.starts_with(&format!("VPN lock: {}", i.name)), "{set}");
            assert_eq!(home.settings().unwrap().vpn.unwrap().name, i.name);
            assert!(command(&home, &["off"]).unwrap_err().contains("333-nano direct yes"));
            assert_eq!((way::way(&dir).unwrap(), home.settings().unwrap().vpn.is_some()), (Way::Vpn, true));
            crate::direct::command(&home, &["yes"]).unwrap();
            assert_eq!((way::way(&dir).unwrap(), home.settings().unwrap().vpn), (Way::Direct, None));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
