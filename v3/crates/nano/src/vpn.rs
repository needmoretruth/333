//! `333-nano vpn`: the VPN lock (`n333_run_std::vpn`). With a VPN chosen the node
//! connects only through it, and while it is off nothing of the node leaves.
//! Saved in the settings; a running node restarts to take it.

use crate::catalog::say;
use crate::io_error;
use crate::life::ask;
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

/// What the settings hold, and whether that VPN is on now.
fn shown(choice: Option<&Choice>, seen: &[Seen]) -> String {
    match choice {
        None => say("vpn.off", &[]),
        Some(c) if find(c, seen).is_some() => say("vpn.on_up", &[&c.name]),
        Some(c) => say("vpn.on_down", &[&c.name]),
    }
}

/// Runs `333-nano vpn [NAME|off|list]`.
pub(crate) fn command(home: &Home, rest: &[&str]) -> Result<String, String> {
    let mut s = home.settings().map_err(|e| io_error(&home.dir, &e))?;
    let seen = interfaces();
    let name = rest.join(" ");
    match rest {
        [] => return Ok(shown(s.vpn.as_ref(), &seen)),
        ["list"] => return Ok(list(&seen)),
        ["off"] => s.vpn = None,
        _ => match seen.iter().find(|i| i.name == name) {
            Some(i) => s.vpn = Some(Choice::of(i)),
            None => return Err(say("vpn.unknown", &[&name])),
        },
    }
    home.save_settings(&s).map_err(|e| io_error(&home.dir, &e))?;
    let node = if ask(home, "status").is_some() {
        match crate::life::restart(home) {
            Ok(()) => say("vpn.restarted", &[]),
            Err(e) => say("module.restart_failed", &[&e]),
        }
    } else {
        say("vpn.not_running", &[])
    };
    let held = crate::direct::held_line(home);
    let lock = match &s.vpn {
        _ if held.is_empty() => shown(s.vpn.as_ref(), &seen),
        // The interface picked is the home network's own: with Tor off in a home
        // that ran through it, the node does not go through that one either.
        Some(c) => say("vpn.not_one", &[&c.name]),
        None => say("vpn.off_held", &[]),
    };
    Ok(lock + "\n" + &node + &held)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_is_kept_in_the_settings() {
        let dir = std::env::temp_dir().join(format!("n333-nano-vpn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        assert_eq!(command(&home, &[]).unwrap(), "VPN lock: off. 333 connects as this machine does.");
        assert!(command(&home, &["no-such-interface0"]).unwrap_err().contains("no-such-interface0"));
        // Any interface of this machine may be chosen; the test takes the first.
        if let Some(i) = interfaces().first() {
            let set = command(&home, &[&i.name]).unwrap();
            assert!(set.starts_with(&format!("VPN lock: {}", i.name)), "{set}");
            assert_eq!(home.settings().unwrap().vpn.unwrap().name, i.name);
            command(&home, &["off"]).unwrap();
            assert_eq!(home.settings().unwrap().vpn, None);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
