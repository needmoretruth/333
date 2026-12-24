//! The way of a run (`n333_modkit::way`): through a Tor module, through the VPN of
//! the VPN lock alone, directly, or held back.
//!
//! A node held back runs as one whose Tor is not ready: no name looked up, no
//! router asked, no beacon, no listener others could reach, no connection, and the
//! programs beside it behind a proxy that refuses everything. With the kill switch
//! off it goes on by `crate::fallback`, as one whose Tor or VPN went off does.

use crate::egress::{self, Egress};
use crate::home::{Home, Settings};
use crate::vpn::Choice;
use n333_modkit::way::{self, State, Way};
use std::io;

/// How a run of a node may reach the network.
#[derive(Clone, Debug)]
pub(crate) struct Hold {
    /// What the home says.
    pub(crate) state: State,
    /// The Tor module every connection of this run goes through: the one that is
    /// on, or in a node held back a name whose module is never ready.
    pub(crate) tor: Option<String>,
}

impl Hold {
    /// The way of the node of `home`; the VPN of `s` becomes the one it is locked
    /// to, whatever the settings lost.
    ///
    /// # Errors
    /// When the home's lists of modules cannot be read, or its VPN is no name.
    pub(crate) fn of(home: &Home, s: &mut Settings) -> io::Result<Self> {
        let state = way::state(&home.dir)?;
        s.vpn = state.vpn.as_deref().map(|v| Choice::parse(v).ok_or(io::ErrorKind::InvalidData)).transpose()?;
        let tor = match &state.way {
            Way::Tor(t) => Some(t.clone()),
            Way::Held(t) => Some(t.clone().unwrap_or_else(|| "arti".into())),
            Way::Vpn | Way::Direct => None,
        };
        Ok(Self { state, tor })
    }

    /// The status line of a node held back: `way-held MODULE`, or `way-held -` when how it
    /// ran cannot be read.
    pub(crate) fn line(&self) -> String {
        if let Way::Held(t) = &self.state.way { format!("way-held {}\n", t.as_deref().unwrap_or("-")) } else { String::new() }
    }

    /// The port of the proxy the modules beside the node go through: the VPN
    /// lock's, or in a node held back one that refuses everything.
    ///
    /// # Errors
    /// When no loopback port can be had.
    pub(crate) fn proxy(&self, lock: Option<&crate::lock::Lock>) -> io::Result<Option<u16>> {
        match lock {
            Some(l) => Ok(Some(l.proxy)),
            None if matches!(self.state.way, Way::Held(_)) => crate::proxy::start().map(Some),
            None => Ok(None),
        }
    }

    /// The way of the run about to begin, before it opens anything: writes it down
    /// in the home, and shuts this process's own way out unless the node connects
    /// directly (a Tor module's port is on loopback; the VPN lock opens the way
    /// while its VPN is up).
    ///
    /// # Errors
    /// When it cannot be written down: a node that could not remember its way
    /// would go out directly once its Tor or its settings are gone.
    pub(crate) fn begin(home: &Home, s: &mut Settings) -> io::Result<Self> {
        way::settle(&home.dir)?;
        let hold = Self::of(home, s)?;
        if hold.state.way != Way::Direct {
            egress::set(Egress::Shut);
        }
        // An older release reads the VPN from the settings alone.
        if let Ok(mut kept) = home.settings()
            && s.vpn.is_some()
            && kept.vpn != s.vpn
        {
            kept.vpn.clone_from(&s.vpn);
            home.save_settings(&kept)?;
        }
        if let Way::Held(t) = &hold.state.way {
            let why = t.as_ref().map_or_else(|| "how this node connected cannot be read".to_string(), |t| format!("Tor ({t}) is off"));
            if hold.state.kill_switch {
                n333_modkit::outln!("{} {why}: nothing leaves until its user chooses a way (333-nano status)", crate::node::unix_now());
            } else {
                n333_modkit::outln!("{} {why}, and its kill switch too", crate::node::unix_now());
            }
        }
        Ok(hold)
    }
}

/// Whether the name of `home` says it ran through Tor where the home says nothing:
/// the newest address record it signed, `stated`, names an onion address. Writes
/// it down then.
///
/// # Errors
/// When it cannot be written down.
pub(crate) fn told_by_name(home: &Home, stated: Option<&str>) -> io::Result<bool> {
    if !stated.is_some_and(way::is_onion) || way::recorded(&home.dir) || way::way(&home.dir)? != Way::Direct {
        return Ok(false);
    }
    way::keep_to_tor(&home.dir).map(|()| true)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_run_takes_its_way_from_the_home_and_not_from_the_settings() {
        let dir = std::env::temp_dir().join(format!("n333-hold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        home.save_settings(&Settings::default()).unwrap();
        let of = |s: &mut Settings| Hold::of(&home, s).unwrap();
        let mut s = Settings::default();
        assert!(of(&mut s).tor.is_none() && of(&mut s).line().is_empty(), "never used Tor");
        assert!(!told_by_name(&home, None).unwrap() && !told_by_name(&home, Some("10.0.0.1:3333")).unwrap());
        assert!(told_by_name(&home, Some("abc.onion:3333")).unwrap(), "a restored name that stated an onion address");
        assert_eq!((of(&mut s).line().as_str(), of(&mut s).tor.as_deref()), ("way-held arti\n", Some("arti")));
        way::choose_vpn(&dir, "wg0 10.2.0.2").unwrap();
        assert!(of(&mut s).tor.is_none() && s.vpn == Choice::parse("wg0 10.2.0.2"), "locked though the settings name none");
        way::choose_direct(&dir).unwrap();
        assert!(!told_by_name(&home, Some("abc.onion:3333")).unwrap(), "chosen: not asked again");
        assert!(of(&mut s).tor.is_none() && s.vpn.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
