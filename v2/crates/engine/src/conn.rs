//! Connections: what each is for, the Hello, and asking for and giving presence.

use crate::command::{ConnId, Event};
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use crate::recon::Recon;
use n333_msg::{Ask, Bye, Hello, JoinRequest, Presence, VERSION};
use n333_rules::REACH;
use n333_wire::{Caps, Frame, Identity, Kind};

/// Why a connection exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Somebody connected to us.
    Inbound,
    /// We are a verifier behind a router going to a dialable prover to ask.
    Ask { epoch: u64, prover: Identity },
    /// We are a prover presenting ourselves to a verifier.
    Present { epoch: u64, verifier: Identity },
    /// Only set reconciliation.
    Reconcile,
    /// We are a newcomer asking to be enrolled.
    Join,
}

/// One connection's state.
#[derive(Debug)]
pub(crate) struct Conn {
    pub local: usize,
    pub purpose: Purpose,
    pub peer: Option<Hello>,
    pub hello_sent: bool,
    pub recon: Recon,
}

impl Conn {
    pub(crate) const fn inbound() -> Self {
        Self { local: 0, purpose: Purpose::Inbound, peer: None, hello_sent: false, recon: Recon::Idle }
    }

    pub(crate) const fn outbound(local: usize, purpose: Purpose) -> Self {
        Self { local, purpose, peer: None, hello_sent: false, recon: Recon::Idle }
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
            ready: self.rules.ready(),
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
        let (local, purpose) = (c.local, c.purpose.clone());
        self.send_hello(conn);
        match purpose {
            Purpose::Ask { epoch, prover } => {
                let Some(verifier) = self.locals.get(local).map(|l| l.id) else {
                    return;
                };
                self.send(conn, &Frame::of(Kind::Ask.number(), &Ask { epoch, verifier, prover }));
            }
            Purpose::Present { epoch, verifier } => self.present(conn, local, epoch, verifier),
            Purpose::Reconcile => self.start_recon(conn),
            Purpose::Join => self.send_join_request(conn, local),
            Purpose::Inbound => {}
        }
    }

    fn present(&mut self, conn: ConnId, local: usize, epoch: u64, verifier: Identity) {
        let (Some(prover), Some(proof)) = (self.locals.get(local).map(|l| l.id), self.prove_local(local, epoch)) else {
            return;
        };
        self.send(conn, &Frame::of(Kind::Presence.number(), &Presence { epoch, verifier, prover, proof }));
        if let Some(d) = self.presents.iter_mut().find(|d| d.local == local && d.other == verifier && d.epoch == epoch) {
            d.done = true;
        }
        self.start_recon(conn);
    }

    fn send_join_request(&mut self, conn: ConnId, local: usize) {
        let epoch = self.epoch;
        let (Some(l), Some(proof)) = (self.locals.get(local), self.prove_local(local, epoch)) else {
            return;
        };
        let req = JoinRequest { inception: l.inception.to_bytes().to_vec(), epoch, proof };
        self.send(conn, &Frame::of(Kind::JoinRequest.number(), &req));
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
            Some(Kind::Ask) => frame.read().is_ok_and(|a| self.on_ask(conn, &a)),
            Some(Kind::Presence) => frame.read().is_ok_and(|p| self.on_presence(conn, p)),
            Some(Kind::JoinRequest) => frame.read().is_ok_and(|r| self.on_join_request(conn, &r)),
            Some(Kind::JoinAnswer) => frame.read().is_ok_and(|a| self.on_join_answer(conn, a)),
            Some(Kind::Symbols) => frame.read().is_ok_and(|s| self.on_symbols(conn, &s)),
            Some(Kind::Difference) => frame.read().is_ok_and(|d| self.on_difference(conn, &d)),
            Some(Kind::Items) => frame.read().is_ok_and(|i| self.on_items(conn, i)),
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

    fn on_hello(&mut self, conn: ConnId, h: Hello) -> bool {
        if h.net != self.cfg.net {
            self.drop_conn(conn, "other network");
            return true;
        }
        if let (Some(a), Some(b)) = (h.genesis, self.genesis)
            && a != b
        {
            self.drop_conn(conn, "other genesis");
            return true;
        }
        if let Some(id) = h.identity
            && self.is_candidate(self.epoch, &id)
            && self.local_index(&id).is_none()
        {
            self.met.insert(id, h.ready.clone());
        }
        let pin_ok = match (&self.conns.get(&conn).map(|c| c.purpose.clone()), &self.joining) {
            (Some(Purpose::Join), Some(j)) => h.identity.is_some_and(|id| id.starts_with(&j.pin)),
            _ => true,
        };
        let Some(c) = self.conns.get_mut(&conn) else {
            return true;
        };
        c.peer = Some(h);
        let reply = !c.hello_sent;
        if !pin_ok {
            self.drop_conn(conn, "the member does not match the invitation");
            self.joining = None;
            return true;
        }
        if reply {
            self.send_hello(conn);
        }
        true
    }

    /// A verifier asks a local prover for its presence: answered when the asker is
    /// one the prover would present to anyway.
    fn on_ask(&mut self, conn: ConnId, a: &Ask) -> bool {
        let Some(local) = self.local_index(&a.prover) else {
            return false;
        };
        if a.epoch != self.epoch || !self.reach(a.epoch, &a.prover, REACH).contains(&a.verifier) {
            self.drop_conn(conn, "asked by a verifier that is not drawn now");
            return true;
        }
        let Some(proof) = self.prove_local(local, a.epoch) else {
            return false;
        };
        if let Some(c) = self.conns.get_mut(&conn) {
            c.local = local;
        }
        let p = Presence { epoch: a.epoch, verifier: a.verifier, prover: a.prover, proof };
        self.send(conn, &Frame::of(Kind::Presence.number(), &p));
        true
    }

    fn on_presence(&mut self, conn: ConnId, p: Presence) -> bool {
        let Some(local) = self.local_index(&p.verifier) else {
            return false;
        };
        let asked = matches!(self.conns.get(&conn).map(|c| &c.purpose), Some(Purpose::Ask { .. }));
        self.see(local, p.prover, p.epoch, p.proof);
        if asked {
            self.start_recon(conn);
        }
        true
    }

    pub(crate) fn on_closed(&mut self, conn: ConnId) {
        let Some(c) = self.conns.remove(&conn) else {
            return;
        };
        let (list, other, epoch) = match c.purpose {
            Purpose::Ask { epoch, prover } => (&mut self.asks, prover, epoch),
            Purpose::Present { epoch, verifier } => (&mut self.presents, verifier, epoch),
            Purpose::Join => {
                if let Some(j) = self.joining.as_mut() {
                    j.busy = false;
                }
                return;
            }
            Purpose::Inbound | Purpose::Reconcile => return,
        };
        if let Some(d) = list.iter_mut().find(|d| d.local == c.local && d.other == other && d.epoch == epoch) {
            d.busy = false;
        }
    }
}
