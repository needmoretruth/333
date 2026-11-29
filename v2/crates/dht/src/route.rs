//! Routing ids bound to IP addresses (the idea of BitTorrent's BEP 42).
//!
//! A node's place in the 333 DHT is `H("333.v2.route", masked IP || r)`, where `r`
//! is the low three bits of the last byte of its identity. The mask keeps few bits
//! of the high octets and all of the low ones, as BEP 42 does, so one /16 network
//! holds at most 2^17 places and one IPv4 address at most eight. The id is computed
//! from the address a node is dialled at or seen from, never read from a message,
//! so a node that grinds identities moves among its eight places and no further.
//! SHA-256 replaces BEP 42's CRC32C, so no bit of the id is left free.

use core::net::{IpAddr, SocketAddr};
use n333_crypto::{domain, hash_parts};
use n333_wire::Identity;

/// A place in the DHT: 32 bytes compared by XOR distance.
pub type RouteId = [u8; 32];

/// FROZEN: the IPv4 mask (BEP 42). Changing it moves every node in the DHT.
pub const V4_MASK: [u8; 4] = [0x03, 0x0f, 0x3f, 0xff];

/// FROZEN: the mask on the first eight bytes of an IPv6 address (BEP 42); the rest
/// of the address is not hashed, as an IPv6 site holds whole /64s.
pub const V6_MASK: [u8; 8] = [0x01, 0x03, 0x07, 0x0f, 0x1f, 0x3f, 0x7f, 0xff];

/// The masked bytes of an address: four for IPv4 (an IPv4-mapped IPv6 address is
/// IPv4), eight for IPv6.
fn masked(ip: IpAddr) -> ([u8; 8], usize) {
    let mut out = [0u8; 8];
    match ip.to_canonical() {
        IpAddr::V4(v4) => {
            for ((o, b), m) in out.iter_mut().zip(v4.octets()).zip(V4_MASK) {
                *o = b & m;
            }
            (out, 4)
        }
        IpAddr::V6(v6) => {
            for ((o, b), m) in out.iter_mut().zip(v6.octets()).zip(V6_MASK) {
                *o = b & m;
            }
            (out, 8)
        }
    }
}

/// The number 0 to 7 an identity stands at among the eight places of its address.
#[must_use]
pub const fn r_of(id: &Identity) -> u8 {
    id.0[31] & 7
}

/// The routing id of a node at `ip` that stands at `r` (only its low three bits
/// count).
#[must_use]
pub fn route_id(ip: IpAddr, r: u8) -> RouteId {
    let (m, n) = masked(ip);
    hash_parts(domain::ROUTE, &[m.get(..n).unwrap_or(&m), &[r & 7]])
}

/// The XOR distance of two 32-byte ids, as a big-endian number (Kademlia).
#[must_use]
pub fn distance(a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
        *o = x ^ y;
    }
    out
}

/// How coarse an IP group is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// IPv4 /16, IPv6 /32: about one provider.
    Wide,
    /// IPv4 /24, IPv6 /48: about one site.
    Site,
    /// The whole address.
    Host,
}

/// The group of `ip` at `level`: a family byte and the kept bytes, zero after.
#[must_use]
pub fn group(ip: IpAddr, level: Level) -> [u8; 17] {
    let mut out = [0u8; 17];
    let (family, bytes, keep): (u8, [u8; 16], usize) = match (ip.to_canonical(), level) {
        (IpAddr::V4(v4), _) => {
            let mut b = [0u8; 16];
            for (o, x) in b.iter_mut().zip(v4.octets()) {
                *o = x;
            }
            (
                4,
                b,
                match level {
                    Level::Wide => 2,
                    Level::Site => 3,
                    Level::Host => 4,
                },
            )
        }
        (IpAddr::V6(v6), Level::Wide) => (6, v6.octets(), 4),
        (IpAddr::V6(v6), Level::Site) => (6, v6.octets(), 6),
        (IpAddr::V6(v6), Level::Host) => (6, v6.octets(), 16),
    };
    let [head, rest @ ..] = &mut out;
    *head = family;
    for (o, x) in rest.iter_mut().zip(bytes).take(keep) {
        *o = x;
    }
    out
}

/// Reads `IP:PORT` (no names: 333 never asks a resolver).
#[must_use]
pub fn socket(text: &str) -> Option<SocketAddr> {
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::net::Ipv4Addr;

    fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(a, b, c, d))
    }

    #[test]
    fn one_address_has_eight_places_and_masked_bits_do_not_count() {
        let ip = v4(10, 33, 0, 7);
        let places: alloc::collections::BTreeSet<RouteId> = (0..16).map(|r| route_id(ip, r)).collect();
        assert_eq!(places.len(), 8);
        // 0x03 keeps two bits of the first octet: 10 = 0b1010 and 0x0e = 0b1110 agree on them.
        assert_eq!(route_id(v4(10, 33, 0, 7), 1), route_id(v4(0x0e, 33, 0, 7), 1));
        assert_ne!(route_id(v4(10, 33, 0, 7), 1), route_id(v4(10, 33, 0, 8), 1));
        let mapped: IpAddr = "::ffff:10.33.0.7".parse().unwrap();
        assert_eq!(route_id(mapped, 3), route_id(ip, 3));
    }

    #[test]
    fn groups_keep_the_right_bytes() {
        let ip = v4(10, 33, 7, 9);
        assert_eq!(group(ip, Level::Wide), group(v4(10, 33, 200, 1), Level::Wide));
        assert_ne!(group(ip, Level::Site), group(v4(10, 33, 200, 1), Level::Site));
        assert_eq!(group(ip, Level::Site), group(v4(10, 33, 7, 1), Level::Site));
        assert_ne!(group(ip, Level::Host), group(v4(10, 33, 7, 1), Level::Host));
        assert_eq!(socket("10.0.0.1:3333").map(|s| s.port()), Some(3333));
        assert_eq!(socket("example.org:3333"), None);
    }
}
