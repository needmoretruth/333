//! Work done apart from the loop: what takes a node seconds, on another
//! thread of its program, so the loop that answers every other node never
//! stops for it. A signature of suite 2 takes 5 s on a loaded machine, one of
//! suite 1 half a second, a presence chain at the height the network runs a
//! second; a loop held that long misses its peers' answers and is late with
//! its own records. With [`crate::Config::apart`] the engine hands out each
//! piece ([`Engine::next_job`]): a crossing made ahead (`crate::making`), or
//! an address, where or batch record to sign (with the batch's chain to
//! build), or a chain whose checkpoints are lost, and takes what comes back ([`Engine::job_done`]) as it would have
//! taken it made in place. Without it (simulations, a board) the same job runs
//! in place at once, so both paths make the same records.

use crate::accept::Outcome;
use crate::command::Event;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::local::Local;
use crate::making::{Making, Ready};
use crate::platform::Platform;
use crate::recover::KeySign;
use alloc::boxed::Box;
use alloc::collections::{BTreeSet, VecDeque};
use alloc::vec::Vec;
use n333_crypto::bridge::Roots;
use n333_crypto::{Seed, Suite};
use n333_msg::{Address, Batch, Item, Where, bound};
use n333_presence::Value;
use n333_wire::{Identity, Inception, Kind, Signed, encode};

/// The record a [`Signing`] signs.
#[derive(Debug)]
pub(crate) enum What {
    /// An address record.
    Address(Address),
    /// A where record: only the address moved.
    Where(Where),
    /// The batch record of batch `batch` under rule `rule`, its chain built first.
    Batch { rule: u16, batch: u32 },
    /// No record: the chain of batch `batch` made again, whose anchor the
    /// network holds already.
    Chain { batch: u32, anchor: Value },
}

impl What {
    /// The record kind it makes.
    const fn kind(&self) -> Kind {
        match self {
            Self::Address(_) => Kind::Address,
            Self::Where(_) => Kind::Where,
            Self::Batch { .. } | Self::Chain { .. } => Kind::Batch,
        }
    }
}

/// A record of a local identity to sign: a copy of what its key and chains
/// are made from, the bound domain and the body.
pub struct Signing {
    seed: Seed,
    inception: Inception,
    suite: Suite,
    roots: Option<Roots>,
    dom: Vec<u8>,
    what: What,
}

impl core::fmt::Debug for Signing {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Signing({:?} of {})", self.what.kind(), self.inception.identity())
    }
}

/// A piece of work to do on another thread.
#[derive(Debug)]
pub enum Job {
    /// A crossing made ahead.
    Cross(Making),
    /// A record to sign.
    Sign(Signing),
}

/// What a [`Job`] made, for [`Engine::job_done`].
#[derive(Debug)]
pub enum Done {
    /// The crossing made ahead for a name (`None`: it could not be made).
    Cross(Identity, Option<Box<Ready>>),
    /// A record signed as a local identity.
    Signed {
        /// The identity that signed.
        id: Identity,
        /// The record's kind.
        kind: Kind,
        /// The record (`None`: it could not be signed).
        record: Option<Vec<u8>>,
        /// A batch's number and the checkpoints of its chain, to store.
        marks: Option<(u32, Vec<u8>)>,
    },
    /// The chain of a local identity's batch made again from its seed.
    Chain {
        /// The identity.
        id: Identity,
        /// The batch.
        batch: u32,
        /// Its checkpoints (`None`: the seed does not make the chain the
        /// network holds the anchor of, so nothing of it is said).
        marks: Option<Vec<u8>>,
    },
}

impl Job {
    /// Does the work, the signatures by `key_sign`: seconds, for another
    /// thread.
    #[must_use]
    pub fn run(self, key_sign: KeySign<'_>) -> Done {
        match self {
            Self::Cross(m) => {
                let old = m.old();
                Done::Cross(old, m.make(key_sign).map(Box::new))
            }
            Self::Sign(s) => s.run(key_sign),
        }
    }
}

impl Signing {
    fn run(self, key_sign: KeySign<'_>) -> Done {
        let local = Local::open_in(self.seed, self.inception, self.suite, self.roots);
        record_of(&local, &self.dom, self.what, key_sign)
    }
}

/// Signs `what` as `local` in domain `dom` (a batch's chain built first).
fn record_of(local: &Local, dom: &[u8], what: What, key_sign: KeySign<'_>) -> Done {
    let (id, kind) = (local.id, what.kind());
    let (body, marks) = match what {
        What::Address(a) => (encode(&a), None),
        What::Where(w) => (encode(&w), None),
        What::Batch { rule, batch } => match local.build_batch(batch) {
            Some((anchor, marks)) => (encode(&Batch { rule, identity: id, batch, anchor }), Some((batch, marks.to_bytes()))),
            None => return Done::Signed { id, kind, record: None, marks: None },
        },
        What::Chain { batch, anchor } => {
            let marks = local.build_batch(batch).filter(|(made, _)| *made == anchor).map(|(_, marks)| marks.to_bytes());
            return Done::Chain { id, batch, marks };
        }
    };
    let record = key_sign(local.key(), dom, &body).map(|(scheme, signature)| encode(&Signed { body, scheme, signature }));
    Done::Signed { id, kind, record, marks }
}

/// The records waiting for a thread and those out on one, by identity and
/// record kind, so none is signed twice.
#[derive(Debug, Default)]
pub(crate) struct Apart {
    queue: VecDeque<Signing>,
    busy: BTreeSet<(Identity, u16)>,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The next piece of work for another thread: a record to sign first
    /// (they are small and due now), else a crossing to make ahead. `None`
    /// when there is nothing to do, and always without
    /// [`crate::Config::apart`]. Hand each back to [`Self::job_done`].
    pub fn next_job(&mut self) -> Option<Job> {
        if !self.cfg.apart {
            return None;
        }
        self.apart.queue.pop_front().map(Job::Sign).or_else(|| self.next_making().map(Job::Cross))
    }

    /// Takes what a [`Job`] made.
    pub fn job_done(&mut self, done: Done) {
        match done {
            Done::Cross(old, ready) => self.take_made(old, ready.map(|r| *r)),
            Done::Signed { id, kind, record, marks } => {
                self.apart.busy.remove(&(id, kind.number()));
                self.take_signed(id, kind, record, marks);
            }
            Done::Chain { id, batch, marks } => {
                self.apart.busy.remove(&(id, Kind::Batch.number()));
                self.take_chain(&id, batch, marks);
                self.own_tags();
                self.plan_pushes();
            }
        }
    }

    /// Makes local identity `local`'s chain of batch `batch` again from its
    /// seed: its checkpoints are gone from storage or do not read. They are
    /// only a shortcut to values the seed gives, so a node without them must
    /// never fall silent. Taken only when it ends in the anchor the network
    /// holds, so no value of another chain is ever revealed. Apart with
    /// [`crate::Config::apart`], else in place (a second on a PC, ten on a
    /// board), and the leaf of the epoch goes out after it.
    pub(crate) fn remake_chain(&mut self, local: usize, batch: u32) {
        let (Some(anchor), Some(l)) = (self.own_anchor(local, batch), self.locals.get(local)) else {
            return;
        };
        let (id, what) = (l.id, What::Chain { batch, anchor });
        if self.cfg.apart {
            if self.apart.busy.insert((id, what.kind().number())) {
                let (seed, inception, suite, roots) = (l.seed().clone(), l.inception, l.suite(), l.roots().cloned());
                self.apart.queue.push_back(Signing { seed, inception, suite, roots, dom: Vec::new(), what });
            }
            return;
        }
        if let Done::Chain { marks, .. } = record_of(l, &[], what, &mut |_, _, _| None) {
            self.take_chain(&id, batch, marks);
        }
    }

    /// Stores a chain made again and reveals the leaf that waited for it.
    fn take_chain(&mut self, id: &Identity, batch: u32, marks: Option<Vec<u8>>) {
        if let Some(marks) = &marks {
            self.journal.put(&Local::chain_key(id, batch), marks);
            self.reveal(id);
        }
        self.log(Event::Chain { batch, made: marks.is_some() });
    }

    /// Whether record `kind` of `id` is being signed apart.
    pub(crate) fn signing(&self, id: &Identity, kind: Kind) -> bool {
        self.apart.busy.contains(&(*id, kind.number()))
    }

    /// Signs `what` as local identity `local`: apart with
    /// [`crate::Config::apart`] (true once it is handed out), else in place
    /// (true once the record is stored).
    pub(crate) fn sign_record(&mut self, local: usize, what: What) -> bool {
        let (Some(network), Some(l)) = (self.genesis, self.locals.get(local)) else {
            return false;
        };
        // From the switch on a record in a retired scheme is refused
        // everywhere: an identity that has not crossed yet (one made after
        // the switch by a build that did not know it) crosses first, and its
        // crossing is not kept waiting behind records nobody takes.
        if self.scheme_retired(l.suite().scheme().number()) {
            return false;
        }
        let dom = match &what {
            What::Address(_) => bound(n333_crypto::domain::REC_ADDR, &network),
            What::Where(_) => bound(n333_crypto::domain::REC_WHERE, &network),
            What::Batch { .. } | What::Chain { .. } => bound(n333_crypto::domain::REC_BATCH, &network),
        };
        if self.cfg.apart {
            if !self.apart.busy.insert((l.id, what.kind().number())) {
                return false;
            }
            let (seed, inception, suite, roots) = (l.seed().clone(), l.inception, l.suite(), l.roots().cloned());
            self.apart.queue.push_back(Signing { seed, inception, suite, roots, dom, what });
            return true;
        }
        let Self { locals, platform, .. } = self;
        let Some(l) = locals.get(local) else {
            return false;
        };
        let Done::Signed { id, kind, record, marks } = record_of(l, &dom, what, &mut |k, d, b| Some(platform.sign(k, d, b))) else {
            return false;
        };
        self.take_signed(id, kind, record, marks)
    }

    /// Takes a record signed as local identity `id`, as made in place: a
    /// batch's checkpoints are stored first; an identity's first address
    /// record makes it watched, so its leaf of the epoch is stored then too
    /// and the epoch's pushes are planned again (they were planned with no
    /// record to push: a node behind a router holds its record until its door
    /// is open). Whether it was stored.
    fn take_signed(&mut self, id: Identity, kind: Kind, record: Option<Vec<u8>>, marks: Option<(u32, Vec<u8>)>) -> bool {
        let Some(bytes) = record else {
            return false;
        };
        if let Some((batch, marks)) = &marks {
            self.journal.put(&Local::chain_key(&id, *batch), marks);
        }
        let unwatched = self.watch.find(&id).is_none();
        let stored = self.take(&Item { kind: kind.number(), bytes }) == Outcome::Stored;
        match (kind, marks) {
            (Kind::Batch, Some((batch, _))) if stored => self.log(Event::Batch { batch }),
            (Kind::Address, _) if stored && unwatched => {
                self.own_leaves();
                self.plan_pushes();
            }
            _ => {}
        }
        stored
    }
}
