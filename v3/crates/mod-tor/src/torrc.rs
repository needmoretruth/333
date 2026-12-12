//! The tor configuration this module writes: a SOCKS port that isolates each
//! peer, an onion service forwarding to the node, and bridges with their
//! pluggable transports. Pure text from the settings, so a test reads exactly
//! what tor would get.

use n333_modkit::bridge::{Bridge, Programs};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// What tor gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Config {
    pub data: PathBuf,
    pub socks: u16,
    /// Where the onion service forwards: the node's loopback port.
    pub forward: Option<SocketAddr>,
    pub bridges: Vec<Bridge>,
    pub programs: Programs,
    /// The node's VPN proxy under the VPN lock: every connection tor and its
    /// bridge programs open goes through it.
    pub proxy: Option<SocketAddr>,
    /// This module's process id: tor ends when it ends.
    pub owner: u32,
}

/// A torrc value in quotes (C escapes), for paths that may hold spaces.
fn quoted(p: &Path) -> String {
    let s = p.display().to_string();
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A program path for `ClientTransportPlugin ... exec`, which tor splits at
/// spaces: one with a space or quote is refused.
fn exec(p: &Path) -> Result<String, String> {
    let s = p.display().to_string();
    if s.contains(char::is_whitespace) || s.contains('"') { Err(format!("{s}: a transport program's path may hold no space")) } else { Ok(s) }
}

impl Config {
    /// Where the onion service keeps its key and name.
    pub(crate) fn onion_dir(&self) -> PathBuf {
        self.data.join("onion")
    }

    /// The torrc, or why it cannot be written (a transport program missing).
    pub(crate) fn text(&self) -> Result<String, String> {
        let mut t = String::from("# Written by 333-mod-tor at each start; changes here are lost.\n");
        let _ = writeln!(t, "DataDirectory {}", quoted(&self.data.join("tor")));
        // IsolateSOCKSAuth (on by default, stated here): each SOCKS user name gets its
        // own circuit, and the node gives each peer its own name.
        let _ = writeln!(t, "SocksPort 127.0.0.1:{} IsolateSOCKSAuth", self.socks);
        t.push_str("SocksPolicy accept 127.0.0.1, reject *\nLog notice stdout\nAvoidDiskWrites 1\n");
        let _ = writeln!(t, "__OwningControllerProcess {}", self.owner);
        if let Some(p) = self.proxy {
            let _ = writeln!(t, "Socks5Proxy {p}");
        }
        if let Some(f) = self.forward {
            let _ = writeln!(t, "HiddenServiceDir {}", quoted(&self.onion_dir()));
            let _ = writeln!(t, "HiddenServicePort {} {f}", ONION_PORT);
        }
        if self.bridges.is_empty() {
            return Ok(t);
        }
        t.push_str("UseBridges 1\n");
        for b in &self.bridges {
            let _ = writeln!(t, "Bridge {}", b.line);
        }
        for (transports, program) in self.programs.needed(&self.bridges, "tor")? {
            let _ = writeln!(t, "ClientTransportPlugin {} exec {}", transports.join(","), exec(&program)?);
        }
        Ok(t)
    }
}

/// FROZEN with the address record: the virtual port of a node's onion service.
pub(crate) const ONION_PORT: u16 = 3333;

/// The progress in one line of tor's log: `Bootstrapped 45% (tag): summary`.
pub(crate) fn bootstrap(line: &str) -> Option<(u8, &str)> {
    let rest = line.split_once("Bootstrapped ")?.1;
    let (n, summary) = rest.split_once('%')?;
    Some((n.parse().ok()?, summary.trim_start_matches([' ', ':']).trim()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn config(bridges: &[&str], programs: Programs) -> Config {
        Config {
            data: PathBuf::from("/h/modules/tor"),
            socks: 40001,
            forward: Some("127.0.0.1:40002".parse().unwrap()),
            proxy: None,
            bridges: bridges.iter().map(|b| n333_modkit::bridge::parse(b).unwrap()).collect(),
            programs,
            owner: 77,
        }
    }

    #[test]
    fn without_bridges_tor_gets_a_socks_port_and_the_onion_service() {
        let t = config(&[], Programs::default()).text().unwrap();
        // Joined as the module joins them, so the test holds where the separator is `\`.
        let (data, onion) = (Path::new("/h/modules/tor").join("tor"), Path::new("/h/modules/tor").join("onion"));
        assert!(t.contains(&format!("DataDirectory {}\n", quoted(&data))));
        assert!(t.contains("SocksPort 127.0.0.1:40001 IsolateSOCKSAuth\n"));
        assert!(t.contains(&format!("HiddenServiceDir {}\nHiddenServicePort 3333 127.0.0.1:40002\n", quoted(&onion))));
        #[cfg(unix)]
        assert!(t.contains("DataDirectory \"/h/modules/tor/tor\"\n"));
        assert!(t.contains("__OwningControllerProcess 77\n"));
        assert!(!t.contains("UseBridges"));
        assert!(!t.contains("Socks5Proxy"));
        let vpn = Config { proxy: Some("127.0.0.1:40003".parse().unwrap()), ..config(&[], Programs::default()) };
        assert!(vpn.text().unwrap().contains("Socks5Proxy 127.0.0.1:40003\n"), "under the VPN lock every connection of tor goes through the node's proxy");
        let snowflake = [n333_modkit::bridge::parse("snowflake 192.0.2.4:80 2B280B23E1107BB62ABFC40DDCC8824814F80A72").unwrap()];
        assert!(n333_modkit::bridge::through_vpn(&snowflake).is_err());
    }

    #[test]
    fn all_four_bridge_types_get_their_transport_program() {
        let lines = [
            "obfs4 192.0.2.3:443 0123456789ABCDEF0123456789ABCDEF01234567 cert=abc iat-mode=0",
            "Bridge meek 192.0.2.18:80 0123456789ABCDEF0123456789ABCDEF01234567 url=https://meek.example/ front=cdn.example",
            "webtunnel [2001:db8::1]:443 0123456789ABCDEF0123456789ABCDEF01234567 url=https://wt.example/abc ver=0.0.1",
            "snowflake 192.0.2.4:80 0123456789ABCDEF0123456789ABCDEF01234567 fingerprint=0123 url=https://sf.example/ ice=stun:stun.example:3478",
        ];
        let programs = Programs { lyrebird: Some("/usr/bin/lyrebird".into()), snowflake: Some("/usr/bin/snowflake-client".into()) };
        let t = config(&lines, programs).text().unwrap();
        assert!(t.contains("UseBridges 1\n"));
        assert!(t.contains("Bridge obfs4 192.0.2.3:443 "));
        assert!(t.contains("Bridge meek_lite 192.0.2.18:80 "), "meek is meek_lite: {t}");
        assert!(t.contains("Bridge webtunnel [2001:db8::1]:443 "));
        assert!(t.contains("Bridge snowflake 192.0.2.4:80 "));
        assert!(t.contains("ClientTransportPlugin obfs4,meek_lite,webtunnel exec /usr/bin/lyrebird\n"));
        assert!(t.contains("ClientTransportPlugin snowflake exec /usr/bin/snowflake-client\n"));
    }

    #[test]
    fn a_missing_transport_program_or_a_bad_line_is_said_plainly() {
        let none = config(&["snowflake 192.0.2.4:80 FP url=x"], Programs::default()).text().unwrap_err();
        assert!(none.contains("snowflake-client"), "{none}");
    }

    #[test]
    fn tor_progress_reads_from_its_log() {
        let line = "Nov 30 01:02:03.000 [notice] Bootstrapped 45% (requesting_descriptors): Asking for relay descriptors";
        assert_eq!(bootstrap(line), Some((45, "(requesting_descriptors): Asking for relay descriptors")));
        assert_eq!(bootstrap("[notice] Bootstrapped 100% (done): Done").map(|b| b.0), Some(100));
        assert_eq!(bootstrap("[notice] Opening Socks listener"), None);
    }
}
