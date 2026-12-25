//! Taking records in: every check a record must pass before it is stored.
//!
//! A record is checked once, when it arrives, and stored as the exact bytes that
//! arrived; it is forwarded as those bytes. Every signature is checked over a
//! domain bound to this node's genesis, so a record of another network never
//! checks. A record whose signer is not known yet waits in a short pending list:
//! records travel in no fixed order. A record of a rule this node's software does
//! not know is not taken (excluded, not false). For one sequence number the first
//! record seen stays; a different second one makes an equivocation proof.

use crate::command::Event;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::nodes::owner_of;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::{PublicKey, Suite, domain};
use n333_msg::{Address, Batch, Equivocation, Item, bound, item_id, open_canonical, open_signed};
use n333_roll::{Admit, Entry, NONE};
use n333_rules::known;
use n333_wire::{Inception, Kind, Prefix, Signed, encode};

/// How many records may wait for their signer.
const PENDING_MAX: usize = 512;
/// How many bytes of records may wait by default (eight address records;
/// [`crate::Config::pending_bytes`]): a record left out comes again at the next
/// reconciliation, so the list need not grow with a sync.
pub const PENDING_BYTES: usize = 256 * 1024;

/// What became of a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Checked and stored.
    Stored,
    /// Already known (or superseded).
    Known,
    /// Its signer or the network is not known yet.
    Pending,
    /// It fails a check.
    Refused(&'static str),
}

/// The order records are taken in within one batch: proofs of a fallen family (which
/// may name the switch the crossings after them need), recoveries and crossings (which say which
/// key the rest is signed by), addresses (which carry the identity documents),
/// then what refers to them.
fn priority(kind: u16) -> u8 {
    match Kind::from_number(kind) {
        Some(Kind::Collision | Kind::Forgery) => 0,
        Some(Kind::Recovery | Kind::Crossing) => 1,
        Some(Kind::Address) => 2,
        Some(Kind::Batch) => 3,
        _ => 4,
    }
}

/// Orders records addresses first, keeping arrival order within a kind (one sort
/// for every caller, so one copy of it in the binary).
fn by_priority(items: &mut [Item]) {
    items.sort_by_key(|i| priority(i.kind));
}

/// The signing domain of the records inside an encoded equivocation.
fn equivocation_domain(bytes: &[u8]) -> &'static [u8] {
    match Equivocation::from_bytes(bytes).and_then(|e| Kind::from_number(e.kind)) {
        Some(Kind::Batch) => domain::REC_BATCH,
        _ => domain::REC_ADDR,
    }
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Takes a batch of records, addresses first, then retries what was pending.
    pub(crate) fn take_items(&mut self, mut items: Vec<Item>) {
        by_priority(&mut items);
        for item in items {
            self.take_or_hold(item);
        }
        self.retry_pending();
    }

    pub(crate) fn take_or_hold(&mut self, item: Item) -> Outcome {
        let outcome = self.take(&item);
        self.platform.step(taking(item.kind));
        let held: usize = self.pending.iter().map(|i| i.bytes.len()).sum();
        let room = self.pending.len() < PENDING_MAX && held + item.bytes.len() <= self.cfg.pending_bytes;
        if outcome == Outcome::Pending && room && !self.pending.contains(&item) {
            self.pending.push(item);
        }
        outcome
    }

    pub(crate) fn retry_pending(&mut self) {
        loop {
            let mut waiting = core::mem::take(&mut self.pending);
            by_priority(&mut waiting);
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
        if self.retired_scheme(item) {
            return Outcome::Refused("signed in a retired scheme");
        }
        let outcome = match Kind::from_number(item.kind) {
            Some(Kind::Address) => self.take_address(&item.bytes),
            Some(Kind::Batch) => self.take_batch(&item.bytes),
            Some(Kind::Equivocation) => self.take_equivocation(&item.bytes),
            // One key moved an identity before 0.12: a record a break of
            // its family forges. A recovery record moves it now.
            Some(Kind::Rotation) => Outcome::Refused("rotation by one key"),
            Some(Kind::Where) => self.take_where(&item.bytes),
            Some(Kind::Recovery) => self.take_recovery(&item.bytes),
            Some(Kind::Crossing) => self.take_crossing(&item.bytes),
            Some(k @ (Kind::Collision | Kind::Forgery)) => self.take_fallen(k, &item.bytes),
            _ => Outcome::Refused("not a record kind this build knows"),
        };
        if outcome == Outcome::Stored {
            self.log(Event::Stored { kind: item.kind });
        }
        outcome
    }

    /// Whether this node's software takes records of rule `number`.
    pub(crate) fn rule_known(&self, number: u16) -> bool {
        known(number) || number == self.cfg.rule
    }

    /// Whether `signed` is signed by `key` of `suite` under `dom` on this
    /// node's network: in that suite's scheme and no other. `None` while the
    /// network is not known.
    pub(crate) fn signed_by(&mut self, key: &PublicKey, suite: Suite, dom: &[u8], signed: &Signed) -> Option<bool> {
        let dom = bound(dom, &self.genesis?);
        if signed.scheme != suite.scheme().number() {
            return Some(false);
        }
        Some(self.platform.verify(key, &dom, &signed.body, signed.scheme, &signed.signature).is_ok())
    }

    /// Starts watching the identity of `inc`, whose address record has sample key
    /// `key` and epoch `stated`: stores its document and adds an entry. Once the
    /// table holds K, only an identity nearer the centre than the farthest one
    /// held gets in, and that farthest one leaves (spec/sample.md); a pinned or
    /// local one always gets in.
    pub(crate) fn learn(&mut self, inc: &Inception, key: u64, stated: u64) -> Outcome {
        let (id, owner) = (inc.identity(), owner_of(&inc.key));
        let kin = self.kept_owner(owner);
        if !kin && !self.beyond_limit(&id) {
            let Self { watch, cfg, local_ids, guests, kin, nb, .. } = self;
            let stays = |x: &n333_wire::Identity| {
                cfg.pinned.contains(x) || local_ids.contains_key(x) || guests.contains_key(x) || kin.contains(x) || nb.kept.contains(x)
            };
            match watch.admit(key, stated, self.epoch, stays) {
                Admit::Room => {}
                Admit::Evicted(e) => self.forget_entry(&e),
                Admit::Refused => return Outcome::Refused("outside this node's sample"),
            }
        }
        let Some(at) = self.journal.append(Log::Inception, &inc.to_bytes()) else {
            return Outcome::Refused("storage");
        };
        let mut entry = Entry::new(id, self.epoch, at);
        entry.owner = owner;
        if let Some(age) = self.inherited.get(&id).and_then(|a| u32::try_from(*a).ok()) {
            entry.first_seen = entry.first_seen.min(age);
        }
        if !self.watch.insert(entry, true) {
            return Outcome::Refused("already watched");
        }
        if kin && !self.beyond_limit(&id) {
            self.kin.insert(id);
        }
        Outcome::Stored
    }

    fn take_address(&mut self, bytes: &[u8]) -> Outcome {
        // Only the one encoding: otherwise the same signed record would have many
        // item ids, and so many sample keys, without a new signature.
        let Ok(o) = open_canonical::<Address>(bytes) else {
            return Outcome::Refused("malformed address");
        };
        let Some(inc) = o.body.document() else {
            return Outcome::Refused("malformed identity document");
        };
        let id = inc.identity();
        if !self.rule_known(o.body.rule) || o.body.epoch > self.epoch + 1 || id.prefix() != Prefix::Faithful || inc.created > self.epoch + 1 {
            return Outcome::Refused("address fails its checks");
        }
        if inc.created < self.floor() {
            return Outcome::Refused("identity older than the network");
        }
        if let Err(o) = self.admit_document(&id, &inc) {
            return o;
        }
        let key = item_id(Kind::Address.number(), bytes);
        // A name that moved (a crossing, a move by the backup) is no node's
        // any more: a copy of its folder that still runs it is not watched
        // again (spec/stable.md 12.4).
        if self.crossed_from(&id) && self.watch.find(&id).is_none() {
            return Outcome::Refused("the name moved");
        }
        let (current_at, current, held_key) = self.watch.find(&id).map_or((NONE, NONE, None), |(_, m)| (m.address_at, m.stated, Some(m.key)));
        if current != NONE && (held_key == Some(key) || u64::from(current) > o.body.epoch) {
            return Outcome::Known;
        }
        let via = match self.check_address(&id, &inc, &o.signed, held_key.is_some()) {
            Ok(via) => via,
            Err(outcome) => return outcome,
        };
        if current != NONE && u64::from(current) == o.body.epoch {
            return self.contradicts(Kind::Address, Log::Address, current_at, bytes);
        }
        if held_key.is_none()
            && let Outcome::Refused(why) = self.learn(&inc, key, o.body.epoch)
        {
            return Outcome::Refused(why);
        }
        for turn in via {
            self.take(&turn);
        }
        let Some(at) = self.journal.append(Log::Address, bytes) else {
            return Outcome::Refused("storage");
        };
        self.set_address(&o, at, key);
        if held_key.is_none() && o.body.only {
            self.heard_sealed_only();
        }
        Outcome::Stored
    }

    fn take_batch(&mut self, bytes: &[u8]) -> Outcome {
        let Ok(o) = open_signed::<Batch>(bytes) else {
            return Outcome::Refused("malformed batch");
        };
        let b = &o.body;
        let held = self.batches.get(&(b.identity, b.batch)).copied();
        if held.is_some_and(|(anchor, ..)| anchor == b.anchor) {
            return Outcome::Known;
        }
        let Some(inc) = self.inception_of(&b.identity) else {
            return Outcome::Pending;
        };
        // A rotation's first batch comes in the rotation record.
        let first = self.turns.get(&b.identity).and_then(|t| t.head).map_or(0, |h| h.1);
        let Some((signer, suite)) = self.signing_key(&b.identity, &inc).filter(|_| b.batch > first && self.rule_known(b.rule)) else {
            return Outcome::Refused("batch fails its checks");
        };
        match self.signed_by(&signer, suite, domain::REC_BATCH, &o.signed) {
            None => return Outcome::Pending,
            Some(false) => return Outcome::Refused("batch signature"),
            Some(true) => {}
        }
        if let Some((_, at, _)) = held {
            return self.contradicts(Kind::Batch, Log::Batch, at, bytes);
        }
        let Some(at) = self.journal.append(Log::Batch, bytes) else {
            return Outcome::Refused("storage");
        };
        self.batches.insert((b.identity, b.batch), (b.anchor, at, item_id(Kind::Batch.number(), bytes)));
        Outcome::Stored
    }

    /// A checked record contradicts the one stored at `at`: keeps the stored one
    /// (first seen wins) and takes the pair as an equivocation proof.
    fn contradicts(&mut self, kind: Kind, log: Log, at: u32, bytes: &[u8]) -> Outcome {
        let Some(first) = self.journal.read(log, at) else {
            return Outcome::Refused("storage");
        };
        if first != bytes
            && let Some(e) = Equivocation::of(kind.number(), &first, bytes)
        {
            self.take(&Item { kind: Kind::Equivocation.number(), bytes: encode(&e) });
        }
        Outcome::Known
    }

    fn take_equivocation(&mut self, bytes: &[u8]) -> Outcome {
        let Some(d) = Equivocation::from_bytes(bytes).and_then(|e| e.check()) else {
            return Outcome::Refused("not an equivocation");
        };
        if self.duplicity.contains_key(&d.identity) {
            return Outcome::Known;
        }
        if d.signed.iter().any(|x| self.scheme_retired(x.scheme)) {
            // Forgeable from the switch on: a pair in the scheme left would let
            // anyone mark anyone two-faced.
            return Outcome::Refused("equivocation in a retired scheme");
        }
        let Some(inc) = self.inception_of(&d.identity) else {
            return Outcome::Pending;
        };
        let dom = equivocation_domain(bytes);
        let [a, b] = &d.signed;
        // Under the key now or the document's: a pair the old key signed before
        // a rotation is as true as ever.
        let born = (inc.key, self.suite_at(inc.created));
        let now = self.signing_key(&d.identity, &inc).unwrap_or(born);
        let keys = if now == born { alloc::vec![now] } else { alloc::vec![now, born] };
        let mut checked = false;
        for (key, suite) in keys {
            match (self.signed_by(&key, suite, dom, a), self.signed_by(&key, suite, dom, b)) {
                (Some(true), Some(true)) => {
                    checked = true;
                    break;
                }
                (None, _) | (_, None) => return Outcome::Pending,
                _ => {}
            }
        }
        if !checked {
            return Outcome::Refused("equivocation signatures");
        }
        let Some(at) = self.journal.append(Log::Equivocation, bytes) else {
            return Outcome::Refused("storage");
        };
        self.duplicity.insert(d.identity, (at, item_id(Kind::Equivocation.number(), bytes)));
        self.log(Event::Equivocation { identity: d.identity });
        Outcome::Stored
    }
}

/// Taking a record of kind `kind`, as the loop's longest step names it.
fn taking(kind: u16) -> &'static str {
    match Kind::from_number(kind) {
        Some(Kind::Address) => "take address",
        Some(Kind::Batch) => "take batch",
        Some(Kind::Where) => "take where",
        Some(Kind::Recovery) => "take recovery",
        Some(Kind::Crossing) => "take crossing",
        _ => "take record",
    }
}
