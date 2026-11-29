//! Connections: what each is for, the Hello, and what each side sends first.

use crate::command::{ConnId, Event};
use crate::engine::Engine;
use crate::entry::Source;
use crate::journal::Journal;
use crate::platform::Platform;
use crate::recon::Recon;
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_msg::{Bye, Hello, VERSION};
use n333_wire::{Caps, Frame, Identity, Kind};

/// Why a connection exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Somebody connected to us.
    Inbound,
    /// We push our leaves to this identity's node, then pull and reconcile.
    Push(Identity),
    /// We pull from and reconcile with this neighbour.
    Reconcile(Identity),
    /// We ask this identity's node for the leaves we still lack.
    Ask(Identity),
    /// We dial the contact an invitation named, to take its network.
    Join,
    /// We dial a first contact an entry source offered; it must show `expect`.
    First { source: Source, expect: Option<Identity> },
    /// We ask a DHT node, listed as `id`, on `path` of lookup `lookup`; `known` is
    /// false for a seed address whose identity nobody listed.
    Find { lookup: u32, path: usize, id: Identity, known: bool },
}

impl Purpose {
    /// The identity the node dialled must show, if one was expected.
    pub(crate) const fn expected(&self) -> Option<Identity> {
        match self {
            Self::Push(t) | Self::Reconcile(t) | Self::Ask(t) => Some(*t),
            _ => None,
        }
    }
}

/// One connection's state.
#[derive(Debug)]
pub(crate) struct Conn {
    pub local: usize,
    pub purpose: Purpose,
    /// The address dialled (outgoing connections to an `IP:PORT`).
    pub addr: Option<SocketAddr>,
    pub peer: Option<Hello>,
    pub hello_sent: bool,
    pub recon: Recon,
    /// The part of the record space the peer samples, when it said (spec/sample.md).
    pub range: Option<n333_msg::Range>,
    /// The pulls sent on this connection: the epoch, and for each identity asked
    /// the epoch of the path this node held then.
    pub asked: Vec<(u64, Vec<(Identity, u32)>)>,
}

impl Conn {
    pub(crate) const fn inbound() -> Self {
        Self::outbound(0, Purpose::Inbound)
    }

    pub(crate) const fn outbound(local: usize, purpose: Purpose) -> Self {
        Self { local, purpose, addr: None, peer: None, hello_sent: false, recon: Recon::Idle, range: None, asked: Vec::new() }
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    fn hello(&self, local: usize) -> Hello {
        let salt = u8::try_from(self.epoch % 16).unwrap_or(0);
        Hello {
            net: self.cfg.net,
            genesis: self.genesis,
            version: VERSION,
            caps: Caps::ours(salt),
            identity: self.locals.get(local).map(|l| l.id),
            epoch: self.epoch,
        }
    }

    fn send_hello(&mut self, conn: ConnId) {
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        c.hello_sent = true;
        let local = c.local;
        let h = self.hello(local);
        self.send(conn, &Frame::of(Kind::Hello.number(), &h));
    }

    pub(crate) fn drop_conn(&mut self, conn: ConnId, reason: &'static str) {
        self.log(Event::Dropped { reason });
        self.send(conn, &Frame::of(Kind::Bye.number(), &Bye));
        self.close(conn);
    }

    pub(crate) fn on_connected(&mut self, conn: ConnId) {
        let Some(c) = self.conns.get(&conn) else {
            return;
        };
        let purpose = c.purpose.clone();
        self.send_hello(conn);
        if let Some(t) = purpose.expected() {
            self.ask_pinned_record(conn, t);
        }
        match purpose {
            Purpose::Push(target) => {
                self.push_own(conn);
                if let Some(p) = self.pushes.iter_mut().find(|p| p.target == target) {
                    p.done = true;
                }
                self.send_pulls(conn);
                self.start_recon(conn);
            }
            Purpose::Reconcile(_) => {
                self.send_pulls(conn);
                self.start_recon(conn);
            }
            Purpose::Ask(_) => self.send_pulls(conn),
            Purpose::Join | Purpose::Inbound | Purpose::First { .. } | Purpose::Find { .. } => {}
        }
    }

    pub(crate) fn on_frame(&mut self, conn: ConnId, frame: &Frame) {
        let Some(c) = self.conns.get(&conn) else {
            return;
        };
        let kind = Kind::from_number(frame.kind);
        if c.peer.is_none() && kind != Some(Kind::Hello) {
            return self.drop_conn(conn, "first frame was not a Hello");
        }
        let ok = match kind {
            Some(Kind::Hello) => frame.read().is_ok_and(|h| self.on_hello(conn, h)),
            Some(Kind::Leaf) => frame.read().is_ok_and(|l| self.on_leaf(l)),
            Some(Kind::Pull) => frame.read().is_ok_and(|p| self.on_pull(conn, &p)),
            Some(Kind::Leaves) => frame.read().is_ok_and(|l| self.on_leaves(conn, l)),
            Some(Kind::Ask) => frame.read().is_ok_and(|a| self.on_ask(conn, a)),
            Some(Kind::Ages) => frame.read().is_ok_and(|a| self.on_ages(conn, &a)),
            Some(Kind::File) => frame.read().is_ok_and(|f| self.on_file(&f)),
            Some(Kind::Range) => frame.read().is_ok_and(|r| self.on_range(conn, r)),
            Some(Kind::Symbols) => frame.read().is_ok_and(|s| self.on_symbols(conn, &s)),
            Some(Kind::Difference) => frame.read().is_ok_and(|d| self.on_difference(conn, &d)),
            Some(Kind::Items) => frame.read().is_ok_and(|i| self.on_items(conn, i)),
            Some(Kind::Find) => frame.read().is_ok_and(|f| self.on_find(conn, &f)),
            Some(Kind::Found) => frame.read().is_ok_and(|f| self.on_found(conn, f)),
            Some(Kind::Bye) => {
                self.close(conn);
                true
            }
            // A kind this build does not know, or a record kind sent as a frame: skip it
            // and keep the connection (design section 10.2).
            _ => true,
        };
        if !ok {
            self.drop_conn(conn, "a frame was malformed or out of place");
        }
    }

    /// The peer's Hello names another network: say who we are and part.
    fn other_network(&mut self, conn: ConnId, purpose: Option<&Purpose>, other_genesis: bool) {
        if self.conns.get(&conn).is_some_and(|c| !c.hello_sent) {
            self.send_hello(conn);
        }
        if purpose == Some(&Purpose::Join) {
            self.joining = None;
            self.refused = Some(crate::contact::JoinFailure::Genesis);
        }
        self.drop_conn(conn, if other_genesis { "other genesis" } else { "other network" });
    }

    /// A node this node dialled answered as `shown` at the address it dialled: a
    /// DHT contact (one that dials in could be anywhere, and listens elsewhere).
    fn dialled_answered(&mut self, conn: ConnId, purpose: Option<&Purpose>, shown: Option<Identity>) {
        if let (Some(id), Some(addr)) = (shown, self.conns.get(&conn).and_then(|c| c.addr))
            && purpose.is_some_and(|p| *p != Purpose::Inbound)
        {
            self.learn_contact(id, addr);
        }
    }

    fn on_hello(&mut self, conn: ConnId, h: Hello) -> bool {
        let purpose = self.conns.get(&conn).map(|c| c.purpose.clone());
        let other_genesis = h.genesis.is_some() && self.genesis.is_some() && h.genesis != self.genesis;
        let entering = matches!(purpose, Some(Purpose::First { .. } | Purpose::Find { .. }));
        if h.net != self.cfg.net || other_genesis || (entering && h.genesis.is_none()) {
            self.other_network(conn, purpose.as_ref(), other_genesis);
            return true;
        }
        if let Some(t) = purpose.as_ref().and_then(Purpose::expected).filter(|t| h.identity != Some(*t)) {
            self.neighbour_failed(t);
            self.drop_conn(conn, "the node is not the identity it states");
            return true;
        }
        let pin_ok = match (&purpose, &self.joining) {
            (Some(Purpose::Join), Some(j)) => h.identity.is_some_and(|id| id.starts_with(&j.pin)),
            _ => true,
        };
        let same_network = h.genesis.is_some() && h.genesis == self.genesis;
        let (peer_genesis, shown) = (h.genesis, h.identity);
        let Some(c) = self.conns.get_mut(&conn) else {
            return true;
        };
        c.peer = Some(h);
        let reply = !c.hello_sent;
        if !pin_ok {
            self.drop_conn(conn, "the node does not match the invitation");
            self.joining = None;
            self.refused = Some(crate::contact::JoinFailure::Pin);
            return true;
        }
        if reply {
            self.send_hello(conn);
        }
        if peer_genesis.is_some() {
            self.dialled_answered(conn, purpose.as_ref(), shown);
        }
        // Only a node this node chose to dial counts as a contact: a lookup's answer
        // does not, a first contact counts once it shows the identity it was offered
        // as (`first_hello`), and a node that dials in could be anyone, so none of
        // them can hold the entry sources back.
        if same_network && matches!(purpose, Some(Purpose::Push(_) | Purpose::Reconcile(_) | Purpose::Ask(_) | Purpose::Join)) {
            self.entry.last_contact = Some(self.now);
        }
        match purpose {
            Some(Purpose::Join) => self.joined_via(conn, peer_genesis),
            Some(Purpose::First { .. }) => self.first_hello(conn, shown),
            Some(Purpose::Find { .. }) => self.find_hello(conn, shown),
            Some(Purpose::Inbound) if same_network => {
                self.ask_file(conn);
                // The side that was dialled pulls too: a node behind a router can only be
                // asked on the connections it opens.
                self.send_pulls(conn);
            }
            _ if same_network => self.ask_file(conn),
            _ => {}
        }
        true
    }

    pub(crate) fn on_closed(&mut self, conn: ConnId) {
        let Some(c) = self.conns.remove(&conn) else {
            return;
        };
        let never_answered = c.peer.is_none();
        if let Some(t) = c.purpose.expected().filter(|_| never_answered) {
            // A contact that does not answer leaves the DHT table.
            self.dht.table.remove(&t);
        }
        match c.purpose {
            Purpose::Push(target) => {
                if let Some(p) = self.pushes.iter_mut().find(|p| p.target == target) {
                    p.busy = false;
                }
                if never_answered {
                    self.neighbour_failed(target);
                }
            }
            Purpose::Reconcile(target) | Purpose::Ask(target) if never_answered => {
                self.neighbour_failed(target);
                self.nb.next_ask = self.now;
            }
            Purpose::Join => {
                if let Some(j) = self.joining.as_mut() {
                    j.busy = false;
                }
            }
            Purpose::Find { .. } => self.find_closed(&c),
            Purpose::Inbound | Purpose::Reconcile(_) | Purpose::Ask(_) | Purpose::First { .. } => {}
        }
    }
}
