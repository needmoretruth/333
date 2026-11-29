//! Taking records in: every check a record must pass before it is stored.
//!
//! A record is checked once, when it arrives, and stored as the exact bytes that
//! arrived; it is forwarded as those bytes. A record whose signer is not on the roll
//! yet waits in a short pending list: records travel in no fixed order.

use crate::command::Event;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::load::new_member;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::{Digest, PublicKey, domain};
use n333_msg::{Address, Batch, Enrollment, Item, LiveProof, Opened, open_signed, seal};
use n333_presence::Proof;
use n333_wire::{Identity, Inception, Kind, Prefix, decode, encode};
use serde::Serialize;

/// How many records may wait for their signer.
const PENDING_MAX: usize = 512;

/// What became of a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Checked and stored.
    Stored,
    /// Already known (or superseded).
    Known,
    /// Its signer, subject or witness is not known yet.
    Pending,
    /// It fails a check.
    Refused(&'static str),
}

/// The order records are taken in within one batch: the roll first, testimonies
/// after their witnesses.
fn priority(kind: u16) -> u8 {
    match Kind::from_number(kind) {
        Some(Kind::Enrollment) => 0,
        Some(Kind::Batch) => 1,
        Some(Kind::LiveProof | Kind::Address) => 2,
        Some(Kind::Witness) => 3,
        _ => 4,
    }
}

/// The leaf `proof` reveals if it proves `epoch` under `root` of a batch of `inc`.
pub(crate) fn leaf_of(inc: &Inception, root: &Digest, epoch: u64, proof: &[u8]) -> Option<Digest> {
    let at = inc.leaf_at(epoch)?;
    let p = Proof::from_bytes(proof)?;
    p.proves(root, u32::from(inc.height), at.index).then_some(p.leaf)
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Takes a batch of records, the roll first, then retries what was pending.
    pub(crate) fn take_items(&mut self, mut items: Vec<Item>) {
        items.sort_by_key(|i| priority(i.kind));
        for item in items {
            self.take_or_hold(item);
        }
        self.retry_pending();
    }

    fn take_or_hold(&mut self, item: Item) -> Outcome {
        let outcome = self.take(&item);
        if outcome == Outcome::Pending && self.pending.len() < PENDING_MAX && !self.pending.contains(&item) {
            self.pending.push(item);
        }
        outcome
    }

    fn retry_pending(&mut self) {
        loop {
            let mut waiting = core::mem::take(&mut self.pending);
            waiting.sort_by_key(|i| priority(i.kind));
            let before = waiting.len();
            for item in waiting {
                self.take_or_hold(item);
            }
            if self.pending.len() >= before {
                return;
            }
        }
    }

    /// Checks and stores one record.
    pub(crate) fn take(&mut self, item: &Item) -> Outcome {
        let outcome = match Kind::from_number(item.kind) {
            Some(Kind::Enrollment) => self.take_enrollment(&item.bytes),
            Some(Kind::Address) => self.take_address(&item.bytes),
            Some(Kind::LiveProof) => self.take_live(&item.bytes),
            Some(Kind::Batch) => self.take_batch(&item.bytes),
            Some(Kind::Witness) => self.take_witness(&item.bytes),
            Some(Kind::Testimony) => self.take_testimony(&item.bytes),
            _ => Outcome::Refused("not a record kind this build knows"),
        };
        if outcome == Outcome::Stored {
            self.log(Event::Stored { kind: item.kind });
        }
        outcome
    }

    pub(crate) fn signed_by(&mut self, key: &PublicKey, dom: &[u8], signed: &n333_wire::Signed) -> bool {
        self.platform.verify(key, dom, &signed.body, signed.scheme, &signed.signature).is_ok()
    }

    /// The leaf a member's `proof` reveals for `epoch`, using batch 0 from its
    /// document or a later batch from its batch record. `Err(Pending)` while the
    /// member or the batch root is unknown.
    pub(crate) fn member_leaf(&self, id: &Identity, epoch: u64, proof: &[u8]) -> Result<Digest, Outcome> {
        let inc = self.inception_of(id).ok_or(Outcome::Pending)?;
        let at = inc.leaf_at(epoch).ok_or(Outcome::Refused("epoch before the identity"))?;
        let root = if at.batch == 0 { inc.root } else { *self.batches.get(&(*id, at.batch)).ok_or(Outcome::Pending)? };
        leaf_of(&inc, &root, epoch, proof).ok_or(Outcome::Refused("presence proof does not prove"))
    }

    fn take_enrollment(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_signed::<Enrollment>(bytes) else {
            return Outcome::Refused("malformed enrollment");
        };
        let Some(inc) = Inception::from_bytes(&o.body.inception) else {
            return Outcome::Refused("malformed document");
        };
        let (id, epoch, giver) = (inc.identity(), o.body.epoch, o.body.giver);
        if self.roll.find(&id).is_some() {
            return Outcome::Known;
        }
        if !self.rules.counts(o.body.rule, epoch) {
            return Outcome::Refused("rule not on");
        }
        let first_batch = inc.leaf_at(epoch).is_some_and(|a| a.batch == 0);
        if id.prefix() != Prefix::Faithful || epoch > self.epoch + 1 || !first_batch || leaf_of(&inc, &inc.root, epoch, &o.body.proof).is_none() {
            return Outcome::Refused("enrollment fails its checks");
        }
        // The admission bound: one newcomer per member per epoch (owner, B38).
        if giver != id && self.gave.get(&(giver, epoch)).is_some_and(|other| *other != id) {
            return Outcome::Refused("the giver already enrolled a newcomer in this epoch");
        }
        let key = match self.giver_key(&o, &inc) {
            Ok(k) => k,
            Err(outcome) => return outcome,
        };
        if !self.signed_by(&key, domain::REC_ENROLL, &o.signed) {
            return Outcome::Refused("enrollment signature");
        }
        let (Some(e_at), Some(i_at)) = (self.journal.append(Log::Enrollment, bytes), self.journal.append(Log::Inception, &inc.to_bytes())) else {
            return Outcome::Refused("storage");
        };
        if giver != id {
            self.gave.insert((giver, epoch), id);
        }
        self.roll.insert(new_member(id, epoch, e_at, i_at));
        Outcome::Stored
    }

    /// The key an enrollment must be signed with: the giver's, or for the genesis
    /// enrollment (giver = newcomer = genesis) the newcomer's own.
    fn giver_key(&self, o: &Opened<Enrollment>, inc: &Inception) -> Result<PublicKey, Outcome> {
        let giver = o.body.giver;
        if giver == inc.identity() {
            return match self.genesis {
                Some(g) if g == giver => Ok(inc.key),
                Some(_) => Err(Outcome::Refused("self-enrollment of a non-genesis identity")),
                None => Err(Outcome::Pending),
            };
        }
        let Some((_, gm)) = self.roll.find(&giver) else {
            return Err(Outcome::Pending);
        };
        if u64::from(gm.enrolled) > o.body.epoch {
            return Err(Outcome::Refused("giver enrolled after the enrollment"));
        }
        self.inception_of(&giver).map(|i| i.key).ok_or(Outcome::Refused("storage"))
    }

    fn take_address(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_signed::<Address>(bytes) else {
            return Outcome::Refused("malformed address");
        };
        let Some(inc) = self.inception_of(&o.body.identity) else {
            return Outcome::Pending;
        };
        if !self.rules.counts(o.body.rule, o.body.epoch) || o.body.epoch > self.epoch + 1 {
            return Outcome::Refused("address fails its checks");
        }
        let current = self.roll.find(&o.body.identity).and_then(|(_, m)| self.address_record(m.address_at));
        if current.is_some_and(|c| c.epoch >= o.body.epoch) {
            return Outcome::Known;
        }
        if !self.signed_by(&inc.key, domain::REC_ADDR, &o.signed) {
            return Outcome::Refused("address signature");
        }
        let Some(at) = self.journal.append(Log::Address, bytes) else {
            return Outcome::Refused("storage");
        };
        self.set_address(&o, at);
        Outcome::Stored
    }

    /// The epoch of a member's stored live proof, if it has one.
    fn stored_live(&self, id: &Identity) -> Option<u64> {
        let (_, m) = self.roll.find(id)?;
        let bytes = self.journal.read(Log::Live, m.live_at)?;
        decode::<LiveProof>(&bytes).ok().map(|p| p.epoch)
    }

    fn take_live(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(p) = decode::<LiveProof>(bytes) else {
            return Outcome::Refused("malformed live proof");
        };
        if self.roll.find(&p.identity).is_none() {
            return Outcome::Pending;
        }
        if !self.rules.counts(p.rule, p.epoch) || p.epoch > self.epoch + 1 {
            return Outcome::Refused("live proof fails its checks");
        }
        // Each member's newest live proof is kept; older ones are known.
        if self.stored_live(&p.identity).is_some_and(|e| e >= p.epoch) {
            return Outcome::Known;
        }
        if let Err(o) = self.member_leaf(&p.identity, p.epoch, &p.proof) {
            return o;
        }
        let Some(at) = self.journal.append(Log::Live, bytes) else {
            return Outcome::Refused("storage");
        };
        self.saw_leaf(&p.identity, p.epoch);
        if let Some((i, _)) = self.roll.find(&p.identity)
            && let Some(m) = self.roll.get_mut(i)
        {
            m.live_at = at;
        }
        Outcome::Stored
    }

    fn take_batch(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_signed::<Batch>(bytes) else {
            return Outcome::Refused("malformed batch");
        };
        let b = &o.body;
        if self.batches.contains_key(&(b.identity, b.batch)) {
            return Outcome::Known;
        }
        let Some(inc) = self.inception_of(&b.identity) else {
            return Outcome::Pending;
        };
        if b.batch == 0 || !self.rules.counts(b.rule, self.epoch) {
            return Outcome::Refused("batch fails its checks");
        }
        if !self.signed_by(&inc.key, domain::REC_BATCH, &o.signed) {
            return Outcome::Refused("batch signature");
        }
        if self.journal.append(Log::Batch, bytes).is_none() {
            return Outcome::Refused("storage");
        }
        self.batches.insert((b.identity, b.batch), b.root);
        Outcome::Stored
    }

    /// Signs a record body as local identity `local`; the encoded signed record.
    pub(crate) fn sign_record<T: Serialize>(&mut self, local: usize, dom: &[u8], body: &T) -> Option<Vec<u8>> {
        let Self { locals, platform, .. } = self;
        let key = locals.get(local)?.key();
        Some(encode(&seal(body, |b| platform.sign(key, dom, b))))
    }

    /// The presence proof of local identity `local` for `epoch`, encoded.
    pub(crate) fn prove_local(&self, local: usize, epoch: u64) -> Option<Vec<u8>> {
        let l = self.locals.get(local)?;
        let at = l.inception.leaf_at(epoch)?;
        let upper = self.journal.get(&crate::local::Local::upper_key(&l.id, at.batch))?;
        Some(l.prove(epoch, &upper)?.to_bytes())
    }

    /// The index of local identity `id`.
    pub(crate) fn local_index(&self, id: &Identity) -> Option<usize> {
        self.locals.iter().position(|l| l.id == *id)
    }
}
