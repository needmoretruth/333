//! How a module's downloads leave the machine: as the node's own connections do.

use crate::Via;
use n333_modkit::os;
use n333_modkit::way::{self, Way};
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
            Self::Unknown(e) => write!(f, "cannot read how the node connects: {e}"),
        }
    }
}

/// The `socks=` address of the status line that starts with `start`, when the
/// line also says `up`.
fn socks(status: &str, start: &str, up: &str) -> Option<SocketAddr> {
    let line = status.lines().find(|l| l.starts_with(start))?;
    let words: Vec<&str> = line.split(' ').collect();
    words.contains(&up).then(|| words.iter().find_map(|w| w.strip_prefix("socks="))?.parse().ok()).flatten()
}

/// The way out for the node of `home`, as the home says it connects
/// (`n333_modkit::way`): through its Tor module, through its VPN's proxy (`vpn`
/// when the node handed it over, else as the running node says), or straight out.
/// A home held back, or one that cannot be read, is never taken for a direct one.
///
/// # Errors
/// When Tor or the VPN is not ready, or nothing may leave this home.
pub fn route(home: &Path, vpn: Option<SocketAddr>) -> Result<Via, Held> {
    let state = way::state(home).map_err(|e| Held::Unknown(e.to_string()))?;
    let status = || os::request(&os::control_path(home), "status", Duration::from_secs(5)).unwrap_or_default();
    match state.way {
        Way::Tor(t) => socks(&status(), &format!("transport {t} "), "ready=1").map(Via::Socks).ok_or(Held::Tor(t)),
        Way::Vpn => {
            let name = state.vpn.as_deref().and_then(|v| v.split_whitespace().next()).unwrap_or_default().to_string();
            vpn.or_else(|| socks(&status(), "vpn ", "up=1")).map(Via::Socks).ok_or(Held::Vpn(name))
        }
        Way::Held(Some(t)) => Err(Held::Off(t)),
        Way::Held(None) => Err(Held::Unknown("its settings or its record of the way are missing".into())),
        Way::Direct => Ok(vpn.map_or(Via::Direct, Via::Socks)),
    }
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
        way::keep_to_tor(&home).unwrap();
        assert!(matches!(route(&home, None), Err(Held::Off(_))), "Tor is off: nothing straight out");
        assert!(matches!(route(&home, Some(proxy)), Err(Held::Off(_))), "nor through the VPN, which would tie the name to it");
        way::choose_direct(&home).unwrap();
        assert_eq!(route(&home, None), Ok(Via::Direct), "chosen by its user");
        std::fs::write(home.join("way"), "dire").unwrap();
        assert!(matches!(route(&home, None), Err(Held::Unknown(_))), "a line cut short is no choice");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_proxy_counts_only_while_it_is_up() {
        let s = "vpn wg0 up=0 socks=127.0.0.1:7\ntransport arti ready=1 socks=127.0.0.1:8\n";
        assert_eq!(socks(s, "vpn ", "up=1"), None);
        assert_eq!(socks(s, "transport arti ", "ready=1"), "127.0.0.1:8".parse().ok());
    }
}
