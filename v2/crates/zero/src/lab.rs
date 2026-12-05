//! Which addresses a board may dial.
//!
//! A board on a home Wi-Fi is on its owner's connection: whatever it dials sees
//! the owner's address. The firmware carries no public entry point at all (no
//! meeting point, no DHT seed, no name to look up: the addresses it dials are the
//! contacts the cable put in and those the network names), and it has no name
//! lookup. The `lab` build goes further: it dials only addresses of a local
//! network, so even a record naming a public address cannot make a test board
//! reach it (owner, 11-30: the home address must not reach the 333 network).

use core::net::{IpAddr, SocketAddr};

/// Whether the board may dial `addr` (`ip:port`; a name is never dialled).
#[must_use]
pub fn allowed(addr: &str) -> bool {
    addr.parse::<SocketAddr>().is_ok_and(|a| !cfg!(feature = "lab") || local(a.ip()))
}

/// Whether `ip` is on a local network: private, loopback or link-local.
#[must_use]
pub fn local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() || v.is_loopback() || v.is_link_local(),
        IpAddr::V6(v) => {
            let first = v.segments().first().copied().unwrap_or(0);
            v.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::string::{String, ToString};
    use std::vec::Vec;

    #[test]
    fn local_networks_are_local_and_others_are_not() {
        for a in ["10.33.0.2", "192.168.1.5", "172.16.0.1", "127.0.0.1", "169.254.1.1", "fd00::1", "fe80::1", "::1"] {
            assert!(local(a.parse().unwrap()), "{a}");
        }
        for a in ["1.1.1.1", "8.8.8.8", "172.32.0.1", "2001:db8::1", "100.64.0.1"] {
            assert!(!local(a.parse().unwrap()), "{a}");
        }
    }

    #[test]
    fn names_are_never_dialled() {
        assert!(!allowed("meet.example:3330"));
        assert!(!allowed("localhost:3333"));
        assert!(allowed("10.33.0.2:3333"));
    }

    #[cfg(feature = "lab")]
    #[test]
    fn a_lab_board_dials_no_public_address() {
        assert!(!allowed("1.1.1.1:3333"));
        assert!(!allowed("[2001:db8::1]:3333"));
        assert!(allowed("192.168.0.9:3333"));
    }

    /// Every source file under `dir`.
    fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap()));
            }
        }
    }

    /// The public entry points `333-nano` knows (the meeting points and the DHT
    /// routers its settings start with) appear nowhere in what the firmware is
    /// built from: its own sources and every crate it links of this repository.
    /// So no build of it, the lab one included, can dial one by default.
    #[test]
    fn the_firmware_carries_no_public_entry_point() {
        let v2 = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest = std::fs::read_to_string(v2.join("firmware/Cargo.toml")).unwrap();
        let mut files = Vec::new();
        sources(&v2.join("firmware/src"), &mut files);
        assert!(!manifest.contains("n333-run-std"), "the firmware links the desktop runtime and its defaults");
        for line in manifest.lines().filter(|l| l.starts_with("n333-")) {
            let dir = line.split("path = \"../").nth(1).and_then(|r| r.split('"').next()).unwrap();
            sources(&v2.join(dir).join("src"), &mut files);
        }
        assert!(files.len() > 50, "the crates were found: {}", files.len());
        let public: Vec<&str> =
            n333_run_std::entry::DEFAULT_MEETS.iter().chain(n333_run_std::entry::DEFAULT_MAINLINE).map(|a| a.split(':').next().unwrap()).collect();
        assert!(!public.is_empty());
        // This test names the desktop runtime to read its defaults.
        // Compared by path components, so the test holds where the separator is `\`.
        files.retain(|(name, _)| !Path::new(name).ends_with(Path::new("zero").join("src").join("lab.rs")));
        for (name, text) in &files {
            for p in &public {
                assert!(!text.contains(p), "{name} names the public entry point {p}");
            }
            assert!(!text.contains("n333-run-std") && !text.contains("n333_run_std"), "{name} links the desktop runtime and its defaults");
        }
    }
}
