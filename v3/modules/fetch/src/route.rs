//! How a module's downloads leave the machine: as the node's own connections do.

use crate::Via;
use n333_modkit::{Registry, os};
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
    /// The home's files do not say how the node connects.
    Unknown(String),
}

impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tor(t) => write!(f, "waiting for {t}: downloads go through it, and it is not ready"),
            Self::Vpn(v) => write!(f, "waiting for the VPN {v}: downloads go only through it, and it is off or the node is not running"),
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

/// The way out for the node of `home`: through its Tor module when it has one,
/// else through its VPN's proxy under the VPN lock (`vpn` when the node handed it
/// over, else as the running node says), else straight out. A home that cannot be
/// read is held back rather than taken for one with neither.
///
/// # Errors
/// When Tor or the VPN is not ready, or the home cannot be read.
pub fn route(home: &Path, vpn: Option<SocketAddr>) -> Result<Via, Held> {
    let unknown = |e: std::io::Error| Held::Unknown(e.to_string());
    let status = || os::request(&os::control_path(home), "status", Duration::from_secs(5)).unwrap_or_default();
    if let Some(t) = Registry::of_home(home).transport().map_err(unknown)? {
        return socks(&status(), &format!("transport {t} "), "ready=1").map(Via::Socks).ok_or(Held::Tor(t));
    }
    if let Some(proxy) = vpn {
        return Ok(Via::Socks(proxy));
    }
    let settings = match std::fs::read_to_string(home.join("settings")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(unknown(e)),
    };
    match settings.lines().find_map(|l| l.strip_prefix("vpn ")).and_then(|v| v.split_whitespace().next()) {
        Some(name) => socks(&status(), "vpn ", "up=1").map(Via::Socks).ok_or_else(|| Held::Vpn(name.to_string())),
        None => Ok(Via::Direct),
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
        assert_eq!(route(&home, None), Ok(Via::Direct));
        std::fs::write(home.join("settings"), "neighbours 8\nvpn wg0 10.0.0.2\n").unwrap();
        assert_eq!(route(&home, None), Err(Held::Vpn("wg0".into())), "no node answers here");
        let proxy: SocketAddr = "127.0.0.1:9".parse().unwrap();
        assert_eq!(route(&home, Some(proxy)), Ok(Via::Socks(proxy)));
        std::fs::remove_file(home.join("settings")).unwrap();
        std::fs::create_dir(home.join("settings")).unwrap();
        assert!(matches!(route(&home, None), Err(Held::Unknown(_))), "an unreadable home is not a direct one");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_proxy_counts_only_while_it_is_up() {
        let s = "vpn wg0 up=0 socks=127.0.0.1:7\ntransport arti ready=1 socks=127.0.0.1:8\n";
        assert_eq!(socks(s, "vpn ", "up=1"), None);
        assert_eq!(socks(s, "transport arti ", "ready=1"), "127.0.0.1:8".parse().ok());
    }
}
