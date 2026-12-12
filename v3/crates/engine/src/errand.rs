//! What a node does on a connection it opened for an errand (pushing its leaves,
//! pulling what it lacks, reconciling records), and when it ends it.
//!
//! Each connection costs its TCP and seal handshakes and two Hellos, about 1 KB
//! in all, whatever it carries. Keeping one open for later errands would cost
//! more: an idle connection behind a home router needs a keepalive every minute
//! or two or the router forgets it, and on the main network's epoch the next
//! errand to the same peer is an hour or more away (165 keepalives of two
//! segments each in an epoch, against one reopening). So a node opens one
//! connection per errand, ends it as soon as the errand is done, and lets the
//! errands that fall due at once share it: a push carries the reconciliation
//! when one is due instead of a reconciliation of its own on every push.

use crate::command::ConnId;
use crate::conn::{Asked, Purpose};
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use crate::recon::Recon;
use alloc::vec::Vec;
use n333_msg::{Bye, Pull};
use n333_wire::{Frame, Kind};

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Runs the errand of a connection this node opened, once it is open.
    pub(crate) fn run_errand(&mut self, conn: ConnId, purpose: &Purpose) {
        match purpose {
            Purpose::Push(target) => {
                self.push_own(conn);
                if let Some(p) = self.pushes.iter_mut().find(|p| p.target == *target) {
                    p.done = true;
                }
                self.send_pulls(conn);
                if self.take_due_reconcile() {
                    self.start_recon(conn);
                } else {
                    self.mark_end(conn);
                }
            }
            Purpose::Reconcile(_) => {
                self.send_pulls(conn);
                self.start_recon(conn);
            }
            Purpose::Ask(_) => {
                self.send_pulls(conn);
                self.mark_end(conn);
            }
            Purpose::Join | Purpose::Inbound | Purpose::First { .. } | Purpose::Find { .. } => {}
        }
    }

    /// A push or an ask that pulled nothing still waits for the peer's own pull
    /// on this connection (a node behind a router is pulled from only on the
    /// connections it opens): an empty pull, answered by an empty Leaves frame
    /// after everything the peer sent before it, marks where the peer is done.
    fn mark_end(&mut self, conn: ConnId) {
        let epoch = self.epoch;
        let at = self.now;
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        if c.asked.is_empty() && c.pull_due == 0 {
            c.asked.push(Asked { epoch, ids: Vec::new(), at, answered: false });
            self.send(conn, &Frame::of(Kind::Pull.number(), &Pull { epoch, want: Vec::new() }));
        }
    }

    /// Ends a push or an ask once every pull it sent is answered and no
    /// reconciliation runs on it: the peer has had its say by then (its own pull
    /// came before its answers).
    pub(crate) fn errand_done(&mut self, conn: ConnId) {
        let done = self.conns.get(&conn).is_some_and(|c| {
            matches!(c.purpose, Purpose::Push(_) | Purpose::Ask(_))
                && c.peer.is_some()
                && matches!(c.recon, Recon::Idle)
                && c.pull_due == 0
                && c.asked.iter().all(|a| a.answered)
        });
        if done {
            self.send(conn, &Frame::of(Kind::Bye.number(), &Bye));
            self.close(conn);
        }
    }
}
