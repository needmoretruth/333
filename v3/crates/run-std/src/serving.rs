//! What the runtime adds to serving archives (spec/archive.md): a number for
//! each asker's network address, and the local API's list of servers.

use crate::node::Node;
use n333_wire::{CAP_CARRY, CAP_HISTORY, CAP_RECENT, CAP_SNAPSHOT};
use std::fmt::Write;
use std::io::{Read, Seek, SeekFrom};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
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
/// watched node that offers serving, `server <identity> <address> <epochs>`,
/// one per node that offers a snapshot, `snapshot <identity> <address> <epochs>`,
/// one per node that keeps past windows, `history <identity> <address> <epochs>`,
/// and one per node that carries letters, `mail <identity> <address> <epochs>`.
#[must_use]
pub fn servers_lines(engine: &Node) -> String {
    let s = engine.status();
    let mut out = format!("net {}\ngenesis {}\nepoch {}\n", s.net, s.genesis.map_or("-".into(), |g| g.text()), s.epoch);
    for (word, cap) in [("server", CAP_RECENT), ("snapshot", CAP_SNAPSHOT), ("history", CAP_HISTORY), ("mail", CAP_CARRY)] {
        for (id, addr, epochs) in engine.servers(cap) {
            let _ = writeln!(out, "{word} {} {addr} {epochs}", id.text());
        }
    }
    out
}

/// Where an archive beside the node publishes the snapshot the node offers:
/// the manifest, the files it lists, and `offer` (the epochs it covers).
#[must_use]
pub fn snapshot_dir(home: &Path) -> PathBuf {
    home.join("snapshot")
}

/// The epochs the published snapshot covers, when one is published.
#[must_use]
pub fn snapshot_span(home: &Path) -> Option<u32> {
    let dir = snapshot_dir(home);
    if !dir.join("manifest").is_file() {
        return None;
    }
    std::fs::read_to_string(dir.join("offer")).ok()?.trim().parse().ok()
}

/// Part of the published file `name`: its length and at most `most` bytes
/// from `offset`. Only plain names in the directory, never a path.
pub(crate) fn part(dir: &Path, name: &str, offset: u64, most: usize) -> Option<(u64, Vec<u8>)> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) {
        return None;
    }
    let mut f = std::fs::File::open(dir.join(name)).ok()?;
    let total = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(offset.min(total))).ok()?;
    let mut bytes = Vec::new();
    f.take(most as u64).read_to_end(&mut bytes).ok()?;
    Some((total, bytes))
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
