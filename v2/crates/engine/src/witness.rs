//! Witnessing: seeing presence, signing one witness an epoch, and taking witnesses
//! and testimonies in.

use crate::accept::Outcome;
use crate::command::Event;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::domain;
use n333_msg::{Item, Testimony, Witness, item_id, open_signed, seen_leaf, seen_path, seen_proves, seen_root};
use n333_presence::Proof;
use n333_rules::{BASE_RULE, REACH};
use n333_wire::{Identity, Kind, decode, encode};

/// How many provers one witness may hold. A verifier is drawn by three provers on
/// average; the bound only stops a flood from filling the tree.
const MAX_SEEN: usize = 64;

/// Provers a verifier saw in one epoch, with their presence proofs.
pub(crate) type SeenList = Vec<(Identity, Vec<u8>)>;

fn seen_key(local: &Identity, epoch: u64) -> alloc::string::String {
    alloc::format!("seen-{local}-{epoch}")
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// A local verifier received `prover`'s presence proof for the current epoch.
    /// Returns whether it was taken.
    pub(crate) fn see(&mut self, local: usize, prover: Identity, epoch: u64, proof: Vec<u8>) -> bool {
        let Some(verifier) = self.locals.get(local).map(|l| l.id) else {
            return false;
        };
        if epoch != self.epoch || !self.is_candidate(epoch, &prover) || !self.reach(epoch, &prover, REACH).contains(&verifier) {
            return false;
        }
        if self.member_leaf(&prover, epoch, &proof).is_err() {
            return false;
        }
        let list = self.seen.entry((local, epoch)).or_default();
        if list.iter().any(|(p, _)| *p == prover) || list.len() >= MAX_SEEN {
            return true;
        }
        list.push((prover, proof));
        let saved = encode(list);
        self.journal.put(&seen_key(&verifier, epoch), &saved);
        if let Some(d) = self.asks.iter_mut().find(|d| d.local == local && d.other == prover && d.epoch == epoch) {
            d.done = true;
        }
        self.log(Event::Seen { epoch, prover });
        true
    }

    /// Reloads what local verifiers saw before a restart.
    pub(crate) fn load_seen(&mut self, local: usize) {
        let Some(id) = self.locals.get(local).map(|l| l.id) else {
            return;
        };
        for epoch in [self.epoch.saturating_sub(1), self.epoch] {
            if let Some(list) = self.journal.get(&seen_key(&id, epoch)).and_then(|b| decode::<SeenList>(&b).ok()) {
                self.seen.insert((local, epoch), list);
            }
        }
    }

    /// Signs the witness of every finished epoch a local verifier saw provers in,
    /// with one testimony per prover.
    pub(crate) fn sign_witnesses(&mut self) {
        let done: Vec<(usize, u64)> = self.seen.keys().filter(|(_, e)| *e < self.epoch).copied().collect();
        for key in done {
            let Some(mut list) = self.seen.remove(&key) else {
                continue;
            };
            let (local, epoch) = key;
            let Some(verifier) = self.locals.get(local).map(|l| l.id) else {
                continue;
            };
            self.journal.remove(&seen_key(&verifier, epoch));
            list.sort_by_key(|a| a.0);
            let leaves: Vec<_> = list.iter().filter_map(|(p, pf)| Proof::from_bytes(pf).map(|x| seen_leaf(p, &x.leaf))).collect();
            let (Some(proof), Ok(count)) = (self.prove_local(local, epoch), u32::try_from(leaves.len())) else {
                continue;
            };
            if leaves.len() != list.len() || leaves.is_empty() {
                continue;
            }
            let w = Witness { rule: BASE_RULE, epoch, verifier, proof, root: seen_root(&leaves), count };
            let Some(bytes) = self.sign_record(local, domain::REC_WITNESS, &w) else {
                continue;
            };
            self.take(&Item { kind: Kind::Witness.number(), bytes });
            for (index, (prover, proof)) in (0u32..).zip(list) {
                let path = seen_path(&leaves, usize::try_from(index).unwrap_or(usize::MAX));
                let t = Testimony { rule: BASE_RULE, epoch, verifier, prover, proof, index, path };
                self.take(&Item { kind: Kind::Testimony.number(), bytes: encode(&t) });
            }
            self.log(Event::Witnessed { epoch, provers: leaves.len() });
        }
    }

    /// Whether an epoch's records are still taken: not judged, not in the future.
    fn open_epoch(&self, epoch: u64) -> Result<(), Outcome> {
        if self.settled != 0 && epoch <= self.settled {
            return Err(Outcome::Known);
        }
        if epoch > self.epoch {
            return Err(Outcome::Refused("record about a future epoch"));
        }
        Ok(())
    }

    pub(crate) fn take_witness(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_signed::<Witness>(bytes) else {
            return Outcome::Refused("malformed witness");
        };
        let w = &o.body;
        if let Err(out) = self.open_epoch(w.epoch) {
            return out;
        }
        let id = item_id(Kind::Witness.number(), bytes);
        if self.open.get(&w.epoch).is_some_and(|ids| ids.contains(&id)) {
            return Outcome::Known;
        }
        if let Err(out) = self.member_leaf(&w.verifier, w.epoch, &w.proof) {
            return out;
        }
        let Some(inc) = self.inception_of(&w.verifier) else {
            return Outcome::Pending;
        };
        if !self.signed_by(&inc.key, domain::REC_WITNESS, &o.signed) {
            return Outcome::Refused("witness signature");
        }
        if self.journal.append(Log::Witness(w.epoch), bytes).is_none() {
            return Outcome::Refused("storage");
        }
        self.open.entry(w.epoch).or_default().push(id);
        self.roots.insert((w.verifier, w.epoch), (w.root, w.count));
        self.saw_leaf(&w.verifier, w.epoch);
        Outcome::Stored
    }

    pub(crate) fn take_testimony(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(t) = decode::<Testimony>(bytes) else {
            return Outcome::Refused("malformed testimony");
        };
        if let Err(out) = self.open_epoch(t.epoch) {
            return out;
        }
        let id = item_id(Kind::Testimony.number(), bytes);
        if self.open.get(&t.epoch).is_some_and(|ids| ids.contains(&id)) {
            return Outcome::Known;
        }
        let leaf = match self.member_leaf(&t.prover, t.epoch, &t.proof) {
            Ok(l) => l,
            Err(out) => return out,
        };
        let Some((root, count)) = self.roots.get(&(t.verifier, t.epoch)).copied() else {
            return Outcome::Pending;
        };
        if !seen_proves(&seen_leaf(&t.prover, &leaf), t.index, count, &t.path, &root) {
            return Outcome::Refused("testimony is not in the witness");
        }
        if self.journal.append(Log::Testimony(t.epoch), bytes).is_none() {
            return Outcome::Refused("storage");
        }
        self.open.entry(t.epoch).or_default().push(id);
        self.saw_leaf(&t.prover, t.epoch);
        Outcome::Stored
    }
}
