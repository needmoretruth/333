//! A node that ran through Tor keeps to it (`n333_modkit::way`): with its Tor
//! module off, removed or lost, nothing of the node leaves this computer until
//! Tor is on again or the user chooses to connect without it. It then runs as a
//! node whose Tor is not ready: no name looked up, no router asked, no beacon,
//! no listener others could reach, no connection, and the programs beside it
//! behind a proxy that refuses everything.
//!
//! The VPN lock is a way of its own the user chose, and hides this computer's
//! address too: with it, a node whose Tor is off goes through the VPN alone
//! (`crate::lock`). The home stays one that keeps to Tor, so taking the lock off
//! holds the node back rather than sending it out directly.

use crate::egress::{self, Egress};
use crate::home::{Home, Settings};
use n333_modkit::way::{self, Way};
use std::io;

/// How a run of a node may reach the network.
#[derive(Clone, Debug)]
pub(crate) struct Hold {
    /// What the home says.
    pub(crate) way: Way,
    /// The Tor module every connection of this run goes through: the one that is
    /// on, or in a node held back the one it last used, which is never ready.
    pub(crate) tor: Option<String>,
}

impl Hold {
    /// The way of the node of `home` with settings `s`.
    ///
    /// # Errors
    /// When the home's lists of modules cannot be read.
    pub(crate) fn of(home: &Home, s: &Settings) -> io::Result<Self> {
        let way = way::way(&home.dir)?;
        let tor = match &way {
            Way::Tor(t) => Some(t.clone()),
            Way::Held(t) => Some(t.clone()).filter(|_| s.vpn.is_none()),
            Way::Direct => None,
        };
        Ok(Self { way, tor })
    }

    /// Whether the home keeps to Tor and its Tor is off.
    pub(crate) const fn held(&self) -> bool {
        matches!(self.way, Way::Held(_))
    }

    /// Whether this run is held back: held, with no VPN lock to go through.
    pub(crate) const fn stopped(&self) -> bool {
        self.held() && self.tor.is_some()
    }

    /// The Tor module the home last used, while it is held.
    pub(crate) fn last(&self) -> Option<&str> {
        if let Way::Held(t) = &self.way { Some(t) } else { None }
    }

    /// The port of the proxy the modules beside the node go through: the VPN
    /// lock's, or in a node held back one that refuses everything.
    ///
    /// # Errors
    /// When no loopback port can be had.
    pub(crate) fn proxy(&self, lock: Option<&crate::lock::Lock>) -> io::Result<Option<u16>> {
        match lock {
            Some(l) => Ok(Some(l.proxy)),
            None if self.held() => crate::proxy::start().map(Some),
            None => Ok(None),
        }
    }

    /// The way of the run about to begin, before it opens anything: writes down that the home runs through Tor,
    /// and shuts this process's own way out, which such a node never uses (its
    /// Tor module's port is on loopback). Under the VPN lock the lock opens and
    /// shuts it.
    ///
    /// # Errors
    /// When it cannot be written down: a node that could not remember it would go
    /// out directly once its Tor is off.
    pub(crate) fn begin(home: &Home, s: &Settings) -> io::Result<Self> {
        let hold = Self::of(home, s)?;
        if let Way::Tor(t) = &hold.way {
            way::ran_through_tor(&home.dir, t)?;
        }
        if hold.tor.is_some() && s.vpn.is_none() {
            egress::set(Egress::Shut);
        }
        if let Way::Held(t) = &hold.way {
            let how =
                if hold.stopped() { "nothing leaves until it is on again or the user connects without it (333-nano direct)" } else { "through the VPN alone" };
            println!("{} Tor ({t}) is off: {how}", crate::node::unix_now());
        }
        Ok(hold)
    }
}

/// Whether the name of `home` says it ran through Tor where the home does not:
/// the newest address record it signed, `stated`, names an onion address, and
/// nobody chose to connect without Tor here. Writes it down then.
///
/// # Errors
/// When it cannot be written down.
pub(crate) fn told_by_name(home: &Home, stated: Option<&str>) -> io::Result<bool> {
    if !stated.is_some_and(way::is_onion) || way::chosen_direct(&home.dir) || way::way(&home.dir)? != Way::Direct {
        return Ok(false);
    }
    keep_to_tor(home).map(|()| true)
}

/// The Tor module the home last used, while its node may reach nobody because Tor
/// is off and its user has not chosen to connect without it: the answer an app or
/// a command shows, whether the node runs or not. Under the VPN lock there is a
/// way, unless the interface chosen for it is no VPN's.
#[must_use]
pub fn held(home: &Home) -> Option<String> {
    let Ok(Way::Held(name)) = way::way(&home.dir) else { return None };
    (!home.settings().is_ok_and(|s| through_vpn(&s))).then_some(name)
}

/// Whether a node with settings `s` whose Tor is off goes through the VPN of the
/// VPN lock: a VPN that is off counts (nothing leaves until it is on), another
/// interface picked as one does not.
#[must_use]
pub fn through_vpn(s: &Settings) -> bool {
    s.vpn.as_ref().is_some_and(|v| crate::vpn::interface(v, &crate::vpn::interfaces()).is_none_or(crate::vpn::Seen::looks_vpn))
}

/// Notes that the name of `home` was used through Tor, by whichever module.
///
/// # Errors
/// When it cannot be written down.
pub fn keep_to_tor(home: &Home) -> io::Result<()> {
    way::ran_through_tor(&home.dir, &way::some_module(&home.dir))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_held_node_keeps_to_tor_or_to_the_vpn() {
        let dir = std::env::temp_dir().join(format!("n333-hold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.clone());
        let plain = Settings::default();
        let vpn = Settings { vpn: crate::vpn::Choice::parse("wg0"), ..Settings::default() };
        let of = |s: &Settings| Hold::of(&home, s).unwrap();
        assert!(!of(&plain).held() && of(&plain).tor.is_none(), "never used Tor");
        assert!(!told_by_name(&home, None).unwrap() && !told_by_name(&home, Some("10.0.0.1:3333")).unwrap());
        assert!(told_by_name(&home, Some("abc.onion:3333")).unwrap(), "a restored name that stated an onion address");
        assert!(of(&plain).stopped() && of(&plain).tor.as_deref() == Some("arti"));
        assert!(of(&vpn).held() && !of(&vpn).stopped() && of(&vpn).tor.is_none(), "through the VPN lock");
        way::choose_direct(&dir).unwrap();
        assert!(!told_by_name(&home, Some("abc.onion:3333")).unwrap(), "chosen: not asked again");
        assert!(!of(&plain).held() && !of(&vpn).held());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
