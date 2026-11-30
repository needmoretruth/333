//! The tickets a node keeps to resume sealed connections (n333-seal, spec/stable.md
//! 5.2): those it holds to dial a node again, by address, and those it gave out
//! and will take once, by id.
//!
//! Without them every connection would carry the full hybrid handshake, 2,488
//! bytes, while what most connections carry is a few hundred: sealing would add
//! more than half to a node's traffic. With them only the first connection to a
//! node in a week pays for ML-KEM. Both sides keep a bounded number, and every
//! ticket lapses a week after the full handshake it descends from (a resumption
//! hands its lapse on to the ticket it leaves; a week is the most TLS 1.3 allows
//! a ticket), so a node makes a full handshake with each peer at least once a
//! week and a ticket taken from it reaches no further. A day would have cost a
//! small node with 16 steady peers about as much as watching 300 identities.

use n333_seal::{PublicKey, TICKET_ID, Ticket};
use std::collections::BTreeMap;

/// How long tickets of one full handshake serve, in seconds.
pub(crate) const LIFETIME: u64 = 7 * 24 * 3600;

/// The most tickets a node holds to dial with: past it, the one lapsing first goes.
const MAX_HELD: usize = 512;

/// The most a node keeps per address: two connections to the same node at once
/// each take one (a ticket opens one connection), and the second, finding none,
/// makes a full handshake that leaves one more.
const PER_ADDRESS: usize = 3;

/// The most tickets a node takes: one per dialler and connection in flight.
const MAX_GIVEN: usize = 1024;

/// A ticket this node holds to dial a node with.
#[derive(Clone)]
pub(crate) struct Held {
    pub ticket: Ticket,
    /// The static key the node showed in the full handshake.
    pub peer: PublicKey,
    /// When it lapses (Unix seconds).
    pub until: u64,
}

/// Both sides' tickets.
#[derive(Default)]
pub(crate) struct Tickets {
    held: BTreeMap<String, Vec<Held>>,
    given: BTreeMap<[u8; TICKET_ID], (Ticket, u64)>,
}

impl Tickets {
    /// Takes a ticket for `addr` that has not lapsed and was made with the node
    /// showing `expect` (any, when `None`). A lapsed one is dropped on the way.
    pub(crate) fn take(&mut self, addr: &str, expect: Option<PublicKey>, now: u64) -> Option<Held> {
        let list = self.held.get_mut(addr)?;
        list.retain(|h| h.until > now && expect.is_none_or(|k| k == h.peer));
        let h = list.pop();
        if list.is_empty() {
            self.held.remove(addr);
        }
        h
    }

    /// Keeps a ticket to dial `addr` with.
    pub(crate) fn keep(&mut self, addr: &str, h: Held) {
        let list = self.held.entry(addr.to_string()).or_default();
        if list.len() >= PER_ADDRESS {
            list.remove(0);
        }
        list.push(h);
        if self.held.values().map(Vec::len).sum::<usize>() > MAX_HELD {
            let first = self.held.iter().flat_map(|(a, l)| l.iter().enumerate().map(move |(i, h)| (h.until, a.clone(), i))).min();
            if let Some((_, a, i)) = first
                && let Some(l) = self.held.get_mut(&a)
            {
                l.remove(i);
                if l.is_empty() {
                    self.held.remove(&a);
                }
            }
        }
    }

    /// Keeps a ticket this node gave a dialler, lapsing at `until`.
    pub(crate) fn give(&mut self, ticket: Ticket, until: u64) {
        self.given.insert(ticket.id, (ticket, until));
        if self.given.len() > MAX_GIVEN
            && let Some(id) = self.given.iter().min_by_key(|(_, (_, u))| *u).map(|(id, _)| *id)
        {
            self.given.remove(&id);
        }
    }

    /// Takes the ticket this node gave under `id`, once, if it has not lapsed.
    pub(crate) fn redeem(&mut self, id: &[u8; TICKET_ID], now: u64) -> Option<(Ticket, u64)> {
        self.given.remove(id).filter(|(_, until)| *until > now)
    }

    /// How many tickets each side holds.
    #[cfg(test)]
    pub(crate) fn sizes(&self) -> (usize, usize) {
        (self.held.values().map(Vec::len).sum(), self.given.len())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn ticket(n: u8) -> Ticket {
        n333_seal::vector::ticket(n)
    }

    #[test]
    fn a_held_ticket_serves_once_and_only_before_it_lapses() {
        let mut t = Tickets::default();
        t.keep("a:1", Held { ticket: ticket(1), peer: [7; 32], until: 100 });
        assert!(t.take("a:1", Some([8; 32]), 50).is_none(), "made with another key");
        t.keep("a:1", Held { ticket: ticket(1), peer: [7; 32], until: 100 });
        assert!(t.take("a:1", Some([7; 32]), 100).is_none(), "lapsed");
        t.keep("a:1", Held { ticket: ticket(1), peer: [7; 32], until: 100 });
        assert_eq!(t.take("a:1", None, 99).unwrap().ticket.id, ticket(1).id);
        assert!(t.take("a:1", None, 99).is_none(), "once");
        assert_eq!(t.sizes(), (0, 0));
    }

    #[test]
    fn both_sides_stay_bounded() {
        let mut t = Tickets::default();
        for n in 0..2000u32 {
            let h = Held { ticket: ticket(n as u8), peer: [0; 32], until: u64::from(n) + 10 };
            t.keep(&format!("10.0.{}.{}:3333", n / 256, n % 256), h.clone());
            t.keep("same:1", h);
            let mut g = ticket(n as u8);
            g.id = [0; TICKET_ID];
            g.id[..4].copy_from_slice(&n.to_be_bytes());
            t.give(g, u64::from(n) + 10);
        }
        assert_eq!(t.sizes(), (MAX_HELD, MAX_GIVEN));
        assert!(t.held.get("same:1").is_some_and(|l| l.len() == PER_ADDRESS));
        let mut id = [0; TICKET_ID];
        id[..4].copy_from_slice(&1999u32.to_be_bytes());
        assert!(t.redeem(&id, 0).is_some(), "the newest stays");
        assert!(t.redeem(&id, 0).is_none(), "once");
    }
}
