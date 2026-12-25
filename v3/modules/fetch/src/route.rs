//! How a module's downloads leave the machine: as the node's own connections do.

use crate::Via;
use n333_modkit::os;
use n333_modkit::way::{self, Out, Way};
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

/// Why nothing may be downloaded now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// The node connects through this Tor module, which is not ready.
    Tor(String),
    /// The node connects only through this VPN, which is off, or no node runs
    /// to say where its proxy is.
    Vpn(String),
    /// The node ran through this Tor module, which is off or gone, and its user
    /// has chosen no other way since: nothing leaves (`n333_modkit::way`).
    Off(String),
    /// The home is kept without a network (spec/offline.md): nothing ever leaves.
    Offline,
    /// The home's files do not say how the node connects.
    Unknown(String),
}

impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tor(t) => write!(f, "waiting for {t}: downloads go through it, and it is not ready"),
            Self::Vpn(v) => write!(f, "waiting for the VPN {v}: downloads go only through it, and it is off or the node is not running"),
            Self::Off(t) => write!(
                f,
                "Tor ({t}) is off, and this node connected through it: nothing is downloaded until it is on again or you choose another way (333-nano status)"
            ),
            Self::Offline => write!(f, "this computer is kept without the internet, so nothing is downloaded: bring a file on a USB stick instead"),
            Self::Unknown(e) => write!(f, "cannot read how the node connects: {e}"),
        }
    }
}

/// The way out for the node of `home`, as the home says it connects
/// (`n333_modkit::way`): through its Tor module, through its VPN's proxy (`vpn`
/// when the node handed it over, else as the running node says), or straight out;
/// with the kill switch off and that way gone, through the running node.
/// A home held back, or one that cannot be read, is never taken for a direct one.
///
/// # Errors
/// When Tor or the VPN is not ready, or nothing may leave this home.
pub fn route(home: &Path, vpn: Option<SocketAddr>) -> Result<Via, Held> {
    let status = || os::request(&os::control_path(home), "status", Duration::from_secs(5)).unwrap_or_default();
    let state = match way::out(home, status).map_err(|e| Held::Unknown(e.to_string()))? {
        Out::Direct => return Ok(vpn.map_or(Via::Direct, Via::Socks)),
        Out::Proxy(p) => return Ok(Via::Socks(p)),
        Out::Never => return Err(Held::Offline),
        Out::Wait(s) => s,
    };
    Err(match state.way {
        Way::Tor(t) => Held::Tor(t),
        // The proxy the node handed over refuses while the VPN is off.
        Way::Vpn if vpn.is_some() => return Ok(vpn.map_or(Via::Direct, Via::Socks)),
        Way::Vpn => Held::Vpn(state.vpn.as_deref().and_then(|v| v.split_whitespace().next()).unwrap_or_default().to_string()),
        Way::Held(Some(t)) => Held::Off(t),
        Way::Held(None) | Way::Direct => Held::Unknown("its settings or its record of the way are missing".into()),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn nothing_goes_round_the_vpn_or_tor() {
        let home = std::env::temp_dir().join(format!("n333-fetch-route-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("modules")).unwrap();
        assert_eq!(route(&home, None), Ok(Via::Direct), "a new home with no name");
        way::choose_vpn(&home, "wg0 10.0.0.2").unwrap();
        assert_eq!(route(&home, None), Err(Held::Vpn("wg0".into())), "no node answers here");
        let proxy: SocketAddr = "127.0.0.1:9".parse().unwrap();
        assert_eq!(route(&home, Some(proxy)), Ok(Via::Socks(proxy)));
        way::set_kill_switch(&home, false).unwrap();
        assert_eq!(route(&home, None), Err(Held::Vpn("wg0".into())), "the kill switch off, and no node to go through");
        way::keep_to_tor(&home).unwrap();
        assert!(matches!(route(&home, None), Err(Held::Off(_))), "Tor is off: nothing straight out");
        assert!(matches!(route(&home, Some(proxy)), Err(Held::Off(_))), "nor through the VPN, which would tie the name to it");
        way::choose_direct(&home).unwrap();
        assert_eq!(route(&home, None), Ok(Via::Direct), "chosen by its user");
        std::fs::write(home.join(way::OFFLINE), "").unwrap();
        assert_eq!(route(&home, None), Err(Held::Offline), "kept without a network");
        assert_eq!(route(&home, Some(proxy)), Err(Held::Offline));
        std::fs::remove_file(home.join(way::OFFLINE)).unwrap();
        std::fs::write(home.join("way"), "dire").unwrap();
        assert!(matches!(route(&home, None), Err(Held::Unknown(_))), "a line cut short is no choice");
        let _ = std::fs::remove_dir_all(&home);
    }
}
