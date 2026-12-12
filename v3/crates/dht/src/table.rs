//! The DHT routing table: contacts in k-buckets by distance from this node.
//!
//! A contact is an identity at an address; its routing id is computed here from the
//! address, so whoever listed the contact could not choose it. A bucket holds at
//! most [`K`] contacts and at most [`PER_SITE`] from one IPv4 /24 (IPv6 /48), and
//! keeps the contacts it has over newcomers (Kademlia: long-lived nodes stay
//! longer), so a flood of fresh addresses does not push out what this node has.

use crate::route::{Level, RouteId, distance, group, r_of, route_id};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_wire::Identity;

/// Contacts per bucket (Kademlia's k; program default).
pub const K: usize = 16;

/// Contacts per bucket from one site (/24 or /48; program default). Two keep a
/// site that runs a spare node, and stop one site from filling a bucket.
pub const PER_SITE: usize = 2;

/// A node of the DHT: its identity, the address it is reached at, and the routing id
/// that address gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    /// The identity it showed or was listed with.
    pub id: Identity,
    /// Where it is dialled.
    pub addr: SocketAddr,
    /// Its place, from the address and the identity's `r`.
    pub route: RouteId,
}

/// Sorts contacts nearest `target` first. One function for every such sort keeps
/// one copy of the sorting code in the binary; contacts at the same place (one
/// address, two ports) may come in either order.
pub fn nearest_first(contacts: &mut [Contact], target: &RouteId) {
    contacts.sort_unstable_by_key(|c| distance(&c.route, target));
}

impl Contact {
    /// A contact for identity `id` at `addr`.
    #[must_use]
    pub fn new(id: Identity, addr: SocketAddr) -> Self {
        Self { id, addr, route: route_id(addr.ip(), r_of(&id)) }
    }
}

/// The routing table around one centre (this node's routing id).
#[derive(Clone, Debug, Default)]
pub struct Table {
    center: RouteId,
    buckets: BTreeMap<u16, Vec<Contact>>,
}

/// The bucket of `route` around `center`: the number of leading bits they share.
fn bucket_of(center: &RouteId, route: &RouteId) -> u16 {
    let d = distance(center, route);
    let mut bits = 0u16;
    for byte in d {
        if byte == 0 {
            bits += 8;
        } else {
            // A byte under 256 has at most 8 leading zeros: the cast cannot truncate.
            bits += u16::try_from(byte.leading_zeros()).unwrap_or(8);
            break;
        }
    }
    bits
}

impl Table {
    /// An empty table around `center`.
    #[must_use]
    pub const fn new(center: RouteId) -> Self {
        Self { center, buckets: BTreeMap::new() }
    }

    /// The centre.
    #[must_use]
    pub const fn center(&self) -> &RouteId {
        &self.center
    }

    /// Moves the centre (this node's address changed), keeping what fits.
    pub fn recenter(&mut self, center: RouteId) {
        if center == self.center {
            return;
        }
        let all: Vec<Contact> = self.iter().copied().collect();
        *self = Self::new(center);
        for c in all {
            self.insert(c);
        }
    }

    /// Adds a contact, or moves a known identity to its new address. Returns whether
    /// the table now holds it.
    pub fn insert(&mut self, c: Contact) -> bool {
        if self.iter().any(|x| *x == c) {
            return true;
        }
        self.remove(&c.id);
        let site = group(c.addr.ip(), Level::Site);
        let bucket = self.buckets.entry(bucket_of(&self.center, &c.route)).or_default();
        let same_site = bucket.iter().filter(|x| group(x.addr.ip(), Level::Site) == site).count();
        if bucket.len() >= K || same_site >= PER_SITE || bucket.iter().any(|x| x.addr == c.addr) {
            return false;
        }
        bucket.push(c);
        true
    }

    /// Forgets an identity.
    pub fn remove(&mut self, id: &Identity) {
        for b in self.buckets.values_mut() {
            b.retain(|x| x.id != *id);
        }
        self.buckets.retain(|_, b| !b.is_empty());
    }

    /// Every contact.
    pub fn iter(&self) -> impl Iterator<Item = &Contact> {
        self.buckets.values().flatten()
    }

    /// How many contacts.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buckets.values().map(Vec::len).sum()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }

    /// The bucket `target` falls in: the leading bits it shares with the centre.
    #[must_use]
    pub fn bucket_index(&self, target: &[u8; 32]) -> u16 {
        bucket_of(&self.center, target)
    }

    /// The contacts of bucket `index`, in the order the table took them.
    #[must_use]
    pub fn bucket(&self, index: u16) -> &[Contact] {
        self.buckets.get(&index).map_or(&[], Vec::as_slice)
    }

    /// The contact of identity `id`, if the table holds it.
    #[must_use]
    pub fn get(&self, id: &Identity) -> Option<&Contact> {
        self.iter().find(|c| c.id == *id)
    }

    /// The `n` contacts nearest `target`, nearest first.
    #[must_use]
    pub fn closest(&self, target: &[u8; 32], n: usize) -> Vec<Contact> {
        let mut all: Vec<Contact> = self.iter().copied().collect();
        nearest_first(&mut all, target);
        all.truncate(n);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::net::{IpAddr, Ipv4Addr};

    fn contact(k: u8, a: u8, b: u8, c: u8) -> Contact {
        Contact::new(Identity([k; 32]), SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, a, b, c)), 3333))
    }

    #[test]
    fn one_site_fills_no_bucket_and_the_old_stay() {
        let mut t = Table::new([0; 32]);
        let mut held = 0;
        for k in 0..200u8 {
            held += usize::from(t.insert(contact(k, 66, 0, k)));
        }
        // One /24: at most two per bucket.
        assert!(t.buckets.values().all(|b| b.len() <= PER_SITE));
        assert_eq!(t.len(), held);
        let before: Vec<Contact> = t.iter().copied().collect();
        for k in 0..50u8 {
            t.insert(contact(k.wrapping_add(200), 66, 0, k));
        }
        assert!(before.iter().all(|c| t.iter().any(|x| x == c)), "newcomers push out no one");
        let near = t.closest(&[0; 32], 3);
        assert!(near.windows(2).all(|w| distance(&w[0].route, &[0; 32]) <= distance(&w[1].route, &[0; 32])));
        t.remove(&near[0].id);
        assert!(!t.iter().any(|c| c.id == near[0].id));
    }
}
