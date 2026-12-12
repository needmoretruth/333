//! Proving an asker's identity and serving snapshot files (spec/archive.md).
//!
//! An archive beside a node writes its snapshot where the runtime can read it
//! ([`Platform::snapshot_part`]); the node offers it in its address record and
//! answers Take with one part of one file at a time, within the same shares as
//! Recent. So a user who took a full archive passes it on without a bucket, and
//! a large snapshot arrives over several epochs or from several archives.

use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use n333_crypto::domain;
use n333_msg::{PART_BYTES, Part, Prove, REFUSED_NO_FILE, REFUSED_OFF, SERVED, Take, bound, prove_body};
use n333_wire::{Frame, Kind};

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Checks a Prove. Only for an identity this node counted present long
    /// enough to be served as established: any other gains nothing by proving,
    /// so its proof is not checked at all. Checks are counted for the node as a
    /// whole ([`crate::share::PROOF_CHECKS`]), never per address, so a flood
    /// through an onion service cannot keep an honest asker from proving.
    pub(crate) fn on_prove(&mut self, conn: ConnId, p: &Prove) -> bool {
        let epoch = self.epoch;
        self.serving.roll(epoch);
        let Some(c) = self.conns.get(&conn) else {
            return true;
        };
        let (Some(id), source, local) = (c.peer.as_ref().and_then(|h| h.identity), c.source, c.local) else {
            return true;
        };
        // Within an epoch either way: the two clocks may straddle a boundary.
        if p.epoch + 1 < epoch || p.epoch > epoch + 1 || self.serving.proven.get(&id).is_some_and(|e| *e >= p.epoch) || !self.established(&id) {
            return true;
        }
        if !self.serving.check() {
            return true;
        }
        // By the key the identity signs with now, in its suite: after a
        // recovery or crossing the document's key proves nothing.
        let (Some((key, suite)), Some(genesis), Some(me)) =
            (self.inception_of(&id).and_then(|doc| self.signing_key(&id, &doc)), self.genesis, self.locals.get(local).map(|l| l.id))
        else {
            return true;
        };
        let body = prove_body(&me, p.epoch);
        if p.scheme == suite.scheme().number() && self.platform.verify(&key, &bound(domain::SERVE_PROVE, &genesis), &body, p.scheme, &p.signature).is_ok() {
            self.serving.proven.insert(id, p.epoch);
        } else {
            self.serving.charge_failed_proof(source);
        }
        true
    }

    /// Answers a Take: one part of a snapshot file, or a refusal that says why.
    pub(crate) fn on_take(&mut self, conn: ConnId, t: &Take) -> bool {
        let epoch = self.epoch;
        self.serving.roll(epoch);
        let source = self.conns.get(&conn).map_or(0, |c| c.source);
        let verdict = match self.admit(conn) {
            Ok(_) if self.serving.snapshot.is_none() => Err(REFUSED_OFF),
            Ok(who) => self.platform.snapshot_part(&t.name, t.offset, PART_BYTES as usize).map(|part| (who, part)).ok_or(REFUSED_NO_FILE),
            Err(code) => Err(code),
        };
        let frame = match verdict {
            Ok(((peer, established), (total, bytes))) => {
                let f = Frame::of(Kind::Part.number(), &Part { refused: SERVED, total, bytes });
                self.serving.charge(peer, source, established, f.to_bytes().len() as u64);
                f
            }
            Err(code) => {
                self.serving.refused += 1;
                Frame::of(Kind::Part.number(), &Part { refused: code, ..Part::default() })
            }
        };
        self.send(conn, &frame);
        true
    }
}
