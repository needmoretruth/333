//! What the runtime adds to serving archives (spec/archive.md): a number for
//! each asker's network address, and the local API's list of servers.

use crate::node::Node;
use std::fmt::Write;
use std::net::IpAddr;
use std::sync::OnceLock;

/// The number serving counts an asker's network address under: a keyed hash of
/// its IPv4 address or its IPv6 /64 (one machine holds a whole /64), with a key
/// made at start and kept in memory only, so no address is stored or reaches the
/// engine. 0 for a loopback address: behind an onion service every asker comes
/// from there, and they cannot be told apart.
#[must_use]
pub fn source_of(addr: IpAddr) -> u64 {
    static KEY: OnceLock<[u8; 32]> = OnceLock::new();
    if addr.is_loopback() {
        return 0;
    }
    let part = match addr {
        IpAddr::V4(a) => a.octets().to_vec(),
        IpAddr::V6(a) => a.to_ipv4_mapped().map_or_else(|| a.octets().get(..8).map(<[u8]>::to_vec).unwrap_or_default(), |v4| v4.octets().to_vec()),
    };
    let key = KEY.get_or_init(|| {
        let mut k = [0u8; 32];
        // Should the generator fail, the key is zero: the numbers are then
        // guessable but still tell addresses apart, which is all they are for.
        let _ = getrandom::fill(&mut k);
        k
    });
    let d = n333_crypto::hash_parts(b"", &[key, &part]);
    let mut first = [0u8; 8];
    first.copy_from_slice(d.get(..8).unwrap_or(&[0; 8]));
    u64::from_be_bytes(first) | 1
}

/// The answer to `servers` in the local API: the network, then one line per
/// watched node that offers serving, `server <identity> <address> <epochs>`.
#[must_use]
pub fn servers_lines(engine: &Node) -> String {
    let s = engine.status();
    let mut out = format!("net {}\ngenesis {}\nepoch {}\n", s.net, s.genesis.map_or("-".into(), |g| g.text()), s.epoch);
    for (id, addr, epochs) in engine.servers() {
        let _ = writeln!(out, "server {} {addr} {epochs}", id.text());
    }
    out
}

/// The status line of serving: bytes and refusals in this epoch and the one before.
#[must_use]
pub fn served_line(engine: &Node) -> String {
    let s = engine.served();
    format!("served bytes={} refused={} bytes-before={} refused-before={}\n", s.bytes, s.refused, s.bytes_before, s.refused_before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_get_numbers_and_loopback_none() {
        let a = source_of("10.33.0.5".parse().unwrap_or(IpAddr::from([0; 4])));
        assert_ne!(a, 0);
        assert_eq!(a, source_of(IpAddr::from([10, 33, 0, 5])));
        assert_ne!(a, source_of(IpAddr::from([10, 33, 0, 6])));
        assert_eq!(source_of(IpAddr::from([127, 0, 0, 1])), 0);
        let one: IpAddr = "2001:db8:1:2::1".parse().unwrap_or(IpAddr::from([0; 4]));
        let same64: IpAddr = "2001:db8:1:2::ffff".parse().unwrap_or(IpAddr::from([0; 4]));
        assert_eq!(source_of(one), source_of(same64), "one /64 is one machine");
    }
}
