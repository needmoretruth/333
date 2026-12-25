//! Entering the network without an invitation: entry sources and first contacts.
//!
//! The network is its genesis identity, so a node can enter without an invitation
//! only when it knows the genesis (the program's, or one its user gave): then no
//! source can make it join another network. Every entry source (same-network
//! beacons, a DHT walk from seed addresses, the mainline rendezvous, meeting points,
//! a contact file) only offers candidates. While the node has no live contact on
//! its network, it dials at most `n333_dht::SLOTS` of them, at most a third from
//! any one source, ranked by its own secret (`n333_dht::quota`). A candidate a
//! source vouched for with a signed record must show that identity. Once one node
//! of the network answers, the node takes the union of what its contacts hold and
//! stops asking the sources; they are consulted again only after two epochs without
//! any contact. A node that joined by invitation also asks them once, so its first
//! view is not its inviter's alone.

use crate::command::{ConnId, Event};
use crate::conn::{Conn, Purpose};
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::ToString;
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_dht::{Candidate, PER_SOURCE, SLOTS, choose, socket};
use n333_wire::Identity;

/// Where a first-contact candidate came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// A beacon on the same network segment.
    Nearby,
    /// A walk in the 333 DHT from seed addresses.
    Dht,
    /// The BitTorrent mainline DHT rendezvous.
    Mainline,
    /// A meeting point.
    Meet,
    /// A contact file.
    File,
}

impl Source {
    /// Every source.
    pub const ALL: [Self; 5] = [Self::Nearby, Self::Dht, Self::Mainline, Self::Meet, Self::File];

    /// Its number in quota counting.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Nearby => 1,
            Self::Dht => 2,
            Self::Mainline => 3,
            Self::Meet => 4,
            Self::File => 5,
        }
    }

    /// The source of a number.
    #[must_use]
    pub fn from_number(n: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.number() == n)
    }
}

/// Seconds a node that kept a view from an earlier run dials that view alone
/// before it also asks its entry sources (its pushes go out at once).
const OWN_VIEW_FIRST: u64 = 120;

/// Candidates kept per source; the oldest goes (program default).
const KEPT_PER_SOURCE: usize = 64;

/// Entry state.
pub(crate) struct Entry {
    /// The ranking secret of first contacts (OS randomness, memory only).
    pub secret: [u8; 32],
    pub cands: Vec<Candidate>,
    /// Addresses dialled since the candidates last ran out.
    pub tried: BTreeSet<SocketAddr>,
    pub next_round: u64,
    /// Rounds since the node last needed no first contact, for the backoff.
    pub rounds: u32,
    /// The last time a node this node chose to dial answered as a node of this
    /// network (the entry sources rest only on these).
    pub last_contact: Option<u64>,
    /// The last time a node of this network dialled this one and said Hello
    /// (status only: a node that dials in could be anyone, so the entry sources
    /// never rest on it).
    pub last_reached: Option<u64>,
    pub started: u64,
    /// First contacts reached in this run, by source number.
    pub reached: BTreeMap<u8, usize>,
    /// DHT seed addresses.
    pub seeds: Vec<SocketAddr>,
    /// Until when a node that just joined by invitation also asks its entry sources
    /// (design 2.8 rule 1: one inviter is not a newcomer's only view).
    pub newcomer_until: Option<u64>,
}

impl Entry {
    pub(crate) const fn new(secret: [u8; 32], now: u64) -> Self {
        Self {
            secret,
            cands: Vec::new(),
            tried: BTreeSet::new(),
            next_round: 0,
            rounds: 0,
            last_contact: None,
            last_reached: None,
            started: now,
            reached: BTreeMap::new(),
            seeds: Vec::new(),
            newcomer_until: None,
        }
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// An entry source offers a candidate: an address, and the identity a signed
    /// record vouched for, if any.
    pub fn offer(&mut self, source: Source, addr: SocketAddr, id: Option<Identity>) {
        let own = self.cfg.listen.as_deref().and_then(socket) == Some(addr);
        if own || id.is_some_and(|i| self.is_local(&i)) {
            return;
        }
        let s = source.number();
        if let Some(c) = self.entry.cands.iter_mut().find(|c| c.source == s && c.addr == addr) {
            c.id = id.or(c.id);
            return;
        }
        if self.entry.cands.iter().filter(|c| c.source == s).count() >= KEPT_PER_SOURCE
            && let Some(at) = self.entry.cands.iter().position(|c| c.source == s)
        {
            self.entry.cands.remove(at);
        }
        self.entry.cands.push(Candidate { source: s, addr, id });
    }

    /// An entry source (a meeting point) offers a signed address record: offered as
    /// a candidate with its identity if it checks on this node's network. Returns
    /// whether it did.
    pub fn offer_record(&mut self, source: Source, record: &[u8]) -> bool {
        let Some(genesis) = self.genesis else {
            return false;
        };
        let platform = &mut self.platform;
        let checked = n333_meet::check(&genesis, record, &mut |k, d, b, s, sig| platform.verify(k, d, b, s, sig).is_ok());
        let Ok(c) = checked else {
            return false;
        };
        self.offer(source, c.addr, Some(c.id));
        true
    }

    /// Seed addresses for DHT walks while the node has no contact.
    pub fn add_seeds(&mut self, seeds: &[SocketAddr]) {
        for s in seeds {
            if !self.entry.seeds.contains(s) {
                self.entry.seeds.push(*s);
            }
        }
    }

    /// The own signed address record of local identity 0 if others can dial it at
    /// its own address (what a node leaves at a meeting point; a door's address is
    /// not the one the visit comes from). After a move stated in a where record
    /// (`crate::moved`) none, until the next address record: the record names the
    /// address it was signed at.
    #[must_use]
    pub fn own_address_record(&self) -> Option<alloc::vec::Vec<u8>> {
        let id = self.locals.first()?.id;
        let (_, e) = self.watch.find(&id)?;
        let bytes = self.journal.read(crate::journal::Log::Address, e.address_at)?;
        let stated = n333_msg::open_signed::<n333_msg::Address>(&bytes).ok()?.body.addr;
        (stated.is_some() && stated == self.cfg.listen).then_some(bytes)
    }

    /// Whether this node holds the address of anybody but itself.
    #[must_use]
    pub fn knows_others(&self) -> bool {
        self.reachable.keys().any(|id| !self.is_local(id))
    }

    /// Whether the node should consult its entry sources now: it knows the genesis,
    /// and either no node it chose to
    /// dial said Hello for two epochs (its own stored view gets two minutes first,
    /// at most a quarter epoch), or it just joined by invitation and no other source has given it a
    /// first contact yet (for two epochs at most).
    #[must_use]
    pub fn needs_entry(&self) -> bool {
        let len = u64::from(self.cfg.net);
        let grace = if self.knows_others() { (len / 4).min(OWN_VIEW_FIRST) } else { 0 };
        let alone = self.entry.last_contact.is_none_or(|t| self.now >= t + 2 * len) && self.now >= self.entry.started + grace;
        let newcomer = self.entry.newcomer_until.is_some_and(|t| self.now < t) && self.entry.reached.is_empty();
        self.genesis.is_some() && (alone || newcomer)
    }

    /// The node just joined by invitation: it also takes first contacts from its
    /// entry sources, the same share from each, so a hostile inviter is not all it
    /// sees.
    pub(crate) fn newcomer(&mut self) {
        self.entry.newcomer_until = Some(self.now + 2 * u64::from(self.cfg.net));
        self.entry.next_round = self.now;
    }

    /// Rounds of first contacts while the node needs them: after 2, 4, 8 ...
    /// seconds, then every five minutes (an eighth of an epoch when that is less).
    pub(crate) fn try_enter(&mut self) {
        if !self.needs_entry() {
            self.entry.rounds = 0;
            return;
        }
        if self.now < self.entry.next_round {
            return;
        }
        self.entry.next_round = self.now + crate::schedule::backoff(self.entry.rounds, u64::from(self.cfg.net / 8).max(1));
        self.entry.rounds = self.entry.rounds.saturating_add(1);
        if !self.entry.seeds.is_empty() {
            let seeds = self.entry.seeds.clone();
            self.seed(&seeds);
        }
        let open: Vec<Candidate> = self.entry.cands.iter().filter(|c| !self.entry.tried.contains(&c.addr)).copied().collect();
        if open.is_empty() {
            self.entry.tried.clear();
            return;
        }
        for i in choose(&open, &self.entry.secret, SLOTS, PER_SOURCE) {
            let Some(c) = open.get(i).copied() else {
                continue;
            };
            let Some(source) = Source::from_number(c.source) else {
                continue;
            };
            self.entry.tried.insert(c.addr);
            self.connect(c.addr.to_string(), Conn::outbound(0, Purpose::First { source, expect: c.id }));
        }
    }

    /// A first contact's Hello (of this network: the genesis was checked): it must
    /// show the identity its source vouched for; then the node takes its network's
    /// file, leaves and records as after an invitation, without its ages.
    pub(crate) fn first_hello(&mut self, conn: ConnId, shown: Option<Identity>) {
        let Some(Purpose::First { source, expect }) = self.conns.get(&conn).map(|c| c.purpose.clone()) else {
            return;
        };
        if expect.is_some() && shown != expect {
            return self.drop_conn(conn, "the node is not the identity it was offered as");
        }
        self.entry.last_contact = Some(self.now);
        *self.entry.reached.entry(source.number()).or_default() += 1;
        self.log(Event::FirstContact { source });
        self.ask_file(conn);
        self.publish_own();
        self.send_pulls(conn);
        self.start_recon(conn);
    }
}
