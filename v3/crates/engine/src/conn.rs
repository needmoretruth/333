//! Connections: what each is for, the Hello, and what each side sends first.

use crate::command::{ConnId, Event};
use crate::engine::Engine;
use crate::entry::Source;
use crate::journal::Journal;
use crate::outbox::Outbox;
use crate::platform::Platform;
use crate::recon::Recon;
use alloc::vec::Vec;
use core::net::SocketAddr;
use n333_msg::{Bye, Hello, Show, VERSION};
use n333_wire::{CAP_RENAME, CAP_SHOW, CAP_TAGS, Caps, Frame, Identity, Kind};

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

    /// The identity a dialled node is to show for any reason: the one expected,
    /// the one an entry source offered, the one a lookup listed.
    pub(crate) const fn wanted(&self) -> Option<Identity> {
        match self {
            Self::Push(t) | Self::Reconcile(t) | Self::Ask(t) | Self::Find { id: t, known: true, .. } => Some(*t),
            Self::First { expect, .. } => *expect,
            _ => None,
        }
    }
}

/// A pull sent on a connection.
#[derive(Debug)]
pub(crate) struct Asked {
    pub epoch: u64,
    /// The identities named, in the order the answers refer to.
    pub ids: Vec<Identity>,
    /// When it was sent (unix seconds).
    pub at: u64,
    /// A Leaves frame of its epoch came back since (every pull is answered by one,
    /// empty when the peer holds none of the leaves).
    pub answered: bool,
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
    /// The pulls sent on this connection, of the open epochs.
    pub asked: Vec<Asked>,
    /// When to pull the current epoch on this connection, held back at the
    /// epoch's start (unix seconds, 0 for nothing held back).
    pub pull_due: u64,
    /// What is still to be sent, records read as the wire takes them.
    pub outbox: Outbox,
    /// The dialler said a Show follows its Hello: this node answers after it.
    pub awaiting_show: bool,
    /// What the node this one dialled showed, as the runtime said: the static key
    /// of a sealed connection, `None` for a plain one; unset when the runtime said
    /// nothing (a connection that came in).
    pub shown: Option<Option<[u8; 32]>>,
    /// An invitation's node whose key this node checks before it says anything
    /// more on the connection (`Engine::joined_via`).
    pub checking: bool,
    /// The runtime's number for the network address a node dialled in from (0:
    /// unknown), for the shares of serving (`crate::serve`).
    pub source: u64,
    /// Dialled as this name, the node showed one this node does not know: its
    /// records are asked for, a crossing among them (`Engine::stated_other`).
    pub renamed: Option<Identity>,
}

impl Conn {
    /// The identity of the peer: the one its Hello names, or the one dialled.
    pub(crate) fn peer_identity(&self) -> Option<Identity> {
        self.peer.as_ref().and_then(|h| h.identity).or_else(|| self.purpose.expected())
    }

    pub(crate) fn inbound() -> Self {
        Self::outbound(0, Purpose::Inbound)
    }

    pub(crate) fn outbound(local: usize, purpose: Purpose) -> Self {
        Self {
            local,
            purpose,
            addr: None,
            peer: None,
            hello_sent: false,
            recon: Recon::Idle,
            range: None,
            asked: Vec::new(),
            pull_due: 0,
            outbox: Outbox::default(),
            awaiting_show: false,
            shown: None,
            checking: false,
            source: 0,
            renamed: None,
        }
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    fn hello(&self, local: usize) -> Hello {
        let salt = u8::try_from(self.epoch % 16).unwrap_or(0);
        let mut caps = Caps::ours(salt);
        if !self.cfg.renames {
            caps.0.retain(|c| *c != CAP_RENAME);
        }
        if self.cfg.tags {
            caps.0.push(CAP_TAGS);
        }
        Hello { net: self.cfg.net, genesis: self.genesis, version: VERSION, caps, identity: self.locals.get(local).map(|l| l.id), epoch: self.epoch }
    }

    pub(crate) fn send_hello(&mut self, conn: ConnId) {
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        c.hello_sent = true;
        let local = c.local;
        // One node can run several identities at one address: a dialler names the
        // one it came for, and the node answers as that one (spec/entry.md).
        let wanted = if c.purpose == Purpose::Inbound { None } else { c.purpose.wanted() };
        let mut h = self.hello(local);
        if wanted.is_some() {
            h.caps.0.push(CAP_SHOW);
        }
        self.send(conn, &Frame::of(Kind::Hello.number(), &h));
        if let Some(identity) = wanted {
            self.send(conn, &Frame::of(Kind::Show.number(), &Show { identity }));
        }
    }

    /// A dialler named the identity it came for: answer as it, if this node runs it
    /// (otherwise as before, and the dialler sees it is not here).
    pub(crate) fn on_show(&mut self, conn: ConnId, s: &Show) -> bool {
        let local = self.local_index(&s.identity);
        let Some(c) = self.conns.get_mut(&conn).filter(|c| c.awaiting_show) else {
            return true;
        };
        c.awaiting_show = false;
        if let Some(l) = local {
            c.local = l;
        }
        let same_network = c.peer.as_ref().is_some_and(|h| h.genesis.is_some() && h.genesis == self.genesis);
        self.send_hello(conn);
        self.inbound_hello(conn, same_network);
        true
    }

    /// A node that dialled in says a Show follows its Hello: keep the Hello and
    /// answer after the Show. Gives the Hello back otherwise.
    fn hold_for_show(&mut self, conn: ConnId, h: Hello) -> Option<Hello> {
        match self.conns.get_mut(&conn) {
            Some(c) if c.purpose == Purpose::Inbound && !c.hello_sent && h.caps.0.contains(&CAP_SHOW) => {
                c.peer = Some(h);
                c.awaiting_show = true;
                None
            }
            _ => Some(h),
        }
    }

    /// The Hello of a node that dialled in was answered.
    fn inbound_hello(&mut self, conn: ConnId, same_network: bool) {
        if same_network {
            // What status tells the user: a node of this network reached this one.
            self.entry.last_reached = Some(self.now);
            self.ask_file(conn);
            // The side that was dialled pulls too: a node behind a router can only be
            // asked on the connections it opens. Only from an identity it watches: a
            // pull names every leaf missing (up to 32 KB), and a stranger that dials
            // in by the thousand would be sent one each.
            let watched = self.conns.get(&conn).and_then(Conn::peer_identity).is_some_and(|id| self.watch.find(&id).is_some());
            if watched {
                self.send_pulls(conn);
            }
        }
    }

    pub(crate) fn drop_conn(&mut self, conn: ConnId, reason: &'static str) {
        self.log(Event::Dropped { reason });
        // A peer dropped gets nothing more of what was queued for it.
        if let Some(c) = self.conns.get_mut(&conn) {
            c.outbox = Outbox::default();
        }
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
            self.ask_where(conn, t);
        }
        self.run_errand(conn, &purpose);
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
            Some(Kind::Leaf) => frame.read().is_ok_and(|l| self.on_leaf(conn, l)),
            Some(Kind::Pull) => frame.read().is_ok_and(|p| self.on_pull(conn, &p)),
            Some(Kind::Leaves) => frame.read().is_ok_and(|l| self.on_leaves(conn, l)),
            Some(Kind::Tag) => frame.read().is_ok_and(|t| self.on_tagged(conn, &t)),
            Some(Kind::Tags) => frame.read().is_ok_and(|t| self.on_tags(conn, t)),
            Some(Kind::Ask) => frame.read().is_ok_and(|a| self.on_ask(conn, a)),
            Some(Kind::Ages) => frame.read().is_ok_and(|a| self.on_ages(conn, &a)),
            Some(Kind::File) => frame.read().is_ok_and(|f| self.on_file(&f)),
            Some(Kind::Range) => frame.read().is_ok_and(|r| self.on_range(conn, r)),
            Some(Kind::Show) => frame.read().is_ok_and(|s| self.on_show(conn, &s)),
            Some(Kind::Symbols) => frame.read().is_ok_and(|s| self.on_symbols(conn, &s)),
            Some(Kind::Difference) => frame.read().is_ok_and(|d| self.on_difference(conn, &d)),
            Some(Kind::Items) => frame.read().is_ok_and(|i| self.on_items(conn, i)),
            Some(Kind::Find) => frame.read().is_ok_and(|f| self.on_find(conn, &f)),
            Some(Kind::Found) => frame.read().is_ok_and(|f| self.on_found(conn, f)),
            Some(Kind::Recent) => frame.read().is_ok_and(|r| self.on_recent(conn, &r)),
            Some(Kind::Prove) => frame.read().is_ok_and(|p| self.on_prove(conn, &p)),
            Some(Kind::Take) => frame.read().is_ok_and(|t| self.on_take(conn, &t)),
            Some(Kind::History) => frame.read().is_ok_and(|h| self.on_history(conn, &h)),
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

    /// A node this node dialled answered as `shown` at the address it dialled: a
    /// DHT contact (one that dials in could be anywhere, and listens elsewhere).
    fn dialled_answered(&mut self, conn: ConnId, purpose: Option<&Purpose>, shown: Option<Identity>) {
        if let (Some(id), Some(addr)) = (shown, self.conns.get(&conn).and_then(|c| c.addr))
            && purpose.is_some_and(|p| *p != Purpose::Inbound)
        {
            self.learn_contact(id, addr);
        }
        // A push goes out as the connection opens, before the peer's Hello names
        // it: the peer took this node's leaf once it shows the identity pushed to.
        if let Some(Purpose::Push(target)) = purpose
            && shown == Some(*target)
            && (self.locals.iter().any(|l| self.holds_leaf(&l.id, self.epoch)) || !self.praying_guests().is_empty())
        {
            self.took_leaf(conn);
            self.tell_moves(conn);
        }
    }

    /// A node of this network answered a connection opened for `purpose`. Only a
    /// node this node chose to dial counts as a contact: a lookup's answer does
    /// not, a first contact counts once it shows the identity it was offered as
    /// (`first_hello`), and a node that dials in could be anyone, so none of them
    /// can hold the entry sources back.
    fn contact_made(&mut self, purpose: Option<&Purpose>, same_network: bool) {
        if same_network && matches!(purpose, Some(Purpose::Push(_) | Purpose::Reconcile(_) | Purpose::Ask(_) | Purpose::Join)) {
            self.entry.last_contact = Some(self.now);
        }
    }

    /// The invited node does not match the invitation's PIN: the join fails.
    fn pin_failed(&mut self, conn: ConnId) -> bool {
        self.drop_conn(conn, "the node does not match the invitation");
        self.joining = None;
        self.refused = Some(crate::contact::JoinFailure::Pin);
        true
    }

    fn on_hello(&mut self, conn: ConnId, h: Hello) -> bool {
        let purpose = self.conns.get(&conn).map(|c| c.purpose.clone());
        let other_genesis = h.genesis.is_some() && self.genesis.is_some() && h.genesis != self.genesis;
        let entering = matches!(purpose, Some(Purpose::First { .. } | Purpose::Find { .. }));
        if h.net != self.cfg.net || other_genesis || (entering && h.genesis.is_none()) {
            self.other_network(conn, purpose.as_ref(), other_genesis);
            return true;
        }
        let Some(h) = self.hold_for_show(conn, h) else {
            return true;
        };
        if let Some(t) = purpose.as_ref().and_then(Purpose::expected).filter(|t| h.identity != Some(*t)) {
            self.stated_other(conn, t, h);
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
            return self.pin_failed(conn);
        }
        if reply {
            self.send_hello(conn);
        }
        self.send_fallen(conn);
        // The record of the identity shown is known: the runtime asked for its key
        // already, unless the node was dialled at another address than the record's.
        let named = shown.and_then(|id| self.keys.get(&id).copied());
        if named.is_some() && !self.shows(conn, named) {
            return true;
        }
        if peer_genesis.is_some() {
            self.dialled_answered(conn, purpose.as_ref(), shown);
        }
        self.contact_made(purpose.as_ref(), same_network);
        match purpose {
            Some(Purpose::Join) => self.joined_via(conn, peer_genesis, shown),
            Some(Purpose::First { .. }) => self.first_hello(conn, shown),
            Some(Purpose::Find { .. }) => self.find_hello(conn, shown),
            Some(Purpose::Inbound) => self.inbound_hello(conn, same_network),
            _ if same_network => self.ask_file(conn),
            _ => {}
        }
        true
    }

    /// A connection dialled as an old name goes on as one to its new name
    /// `s` (`Engine::renamed_found`), as a Hello of `s` would have begun it.
    pub(crate) fn went_on_as(&mut self, conn: ConnId, s: Identity) {
        let named = self.keys.get(&s).copied();
        if named.is_some() && !self.shows(conn, named) {
            return;
        }
        let purpose = self.conns.get(&conn).map(|c| c.purpose.clone());
        self.dialled_answered(conn, purpose.as_ref(), Some(s));
        self.contact_made(purpose.as_ref(), true);
        self.ask_file(conn);
    }

    pub(crate) fn on_closed(&mut self, conn: ConnId) {
        let Some(c) = self.conns.remove(&conn) else {
            return;
        };
        let never_answered = c.peer.is_none();
        // Dialled as an old name, gone before the crossing came.
        if let Some(t) = c.renamed {
            self.neighbour_failed(t);
        }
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
