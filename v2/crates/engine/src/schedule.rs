//! Time: what a node does as an epoch begins and while it runs.

use crate::command::Event;
use crate::conn::{Conn, Purpose};
use crate::engine::{Duty, Engine};
use crate::journal::Journal;
use crate::local::Local;
use crate::platform::Platform;
use alloc::vec::Vec;
use n333_crypto::domain;
use n333_msg::{Address, Batch, Item, LiveProof};
use n333_rules::{BASE_RULE, REACH, bucket, can_meet, epoch_at, epoch_start};
use n333_wire::{Identity, Kind, encode};

/// Connections a node keeps open at once for its own errands.
const MAX_OUTGOING: usize = 16;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The time is now `now` (unix seconds). Call it often (twice a second is plenty).
    pub fn tick(&mut self, now: u64) {
        self.now = now;
        let epoch = epoch_at(now, self.cfg.net);
        if epoch != self.epoch || self.planned != Some(epoch) {
            self.begin_epoch(epoch);
        }
        self.refresh_records(epoch);
        self.chain_batches(epoch);
        self.try_join();
        self.work(false);
        self.work(true);
        self.maybe_reconcile();
    }

    fn begin_epoch(&mut self, epoch: u64) {
        let prev = self.epoch;
        let met = self.met.len();
        let ready: Vec<Vec<u16>> = self.met.values().cloned().collect();
        self.rules.observe(prev, met, |n| ready.iter().filter(|r| r.contains(&n)).count());
        self.met.clear();
        self.epoch = epoch;
        self.sign_witnesses();
        self.settle_through(epoch);
        self.save_leaves();
        self.plan(epoch);
        self.planned = Some(epoch);
        let active = self.roll.active(epoch);
        self.check_end(active);
        self.log(Event::Epoch { epoch, active });
    }

    /// The religion ends when nobody past the novice period is alive (SPEC 7.2).
    fn check_end(&mut self, active: usize) {
        let epoch = self.epoch;
        let grown = self.roll.iter().any(|m| u64::from(m.enrolled) + n333_rules::NOVICE <= epoch);
        if active == 0 && grown && self.ended.is_none() {
            self.ended = Some(epoch_start(epoch, self.cfg.net));
            self.journal.put("ended", &epoch_start(epoch, self.cfg.net).to_be_bytes());
        }
    }

    /// This epoch's meetings. For each local prover and each verifier within reach:
    /// the side that can be dialled is dialled (a prover with an address waits for
    /// a verifier behind a router to come and ask); two sides behind routers cannot
    /// meet and their pair is excluded from judgement; two local sides meet inside
    /// the process.
    fn plan(&mut self, epoch: u64) {
        self.presents.clear();
        self.asks.clear();
        for local in 0..self.locals.len() {
            let Some(id) = self.locals.get(local).map(|l| l.id) else {
                continue;
            };
            if self.is_candidate(epoch, &id) {
                self.plan_prover(local, id, epoch);
            }
        }
        if self.cfg.listen.is_none() {
            self.plan_asks(epoch);
        }
    }

    fn plan_prover(&mut self, local: usize, id: Identity, epoch: u64) {
        for v in self.reach(epoch, &id, REACH) {
            if let Some(v_local) = self.local_index(&v) {
                if let Some(proof) = self.prove_local(local, epoch) {
                    self.see(v_local, id, epoch, proof);
                }
            } else if self.dialable(&v) {
                self.presents.push(Duty { local, other: v, epoch, done: false, busy: false, last_try: 0 });
            }
        }
    }

    /// A local verifier behind a router goes to each dialable prover it is within
    /// reach of.
    fn plan_asks(&mut self, epoch: u64) {
        let provers: Vec<Identity> = self.roll.candidates(epoch).map(|(_, id)| *id).collect();
        for prover in provers {
            if self.local_index(&prover).is_some() || !can_meet(self.dialable(&prover), false) {
                continue;
            }
            for v in self.reach(epoch, &prover, REACH) {
                if let Some(local) = self.local_index(&v) {
                    self.asks.push(Duty { local, other: prover, epoch, done: false, busy: false, last_try: 0 });
                }
            }
        }
    }

    /// Publishes a live proof when no leaf of the last two epochs is known (so a
    /// member whose presence was not witnessed stays fresh), and the address when it
    /// changed.
    pub(crate) fn refresh_records(&mut self, epoch: u64) {
        let mid = epoch_start(epoch, self.cfg.net) + u64::from(self.cfg.net / 2);
        for local in 0..self.locals.len() {
            let Some(id) = self.locals.get(local).map(|l| l.id) else {
                continue;
            };
            let Some((_, m)) = self.roll.find(&id) else {
                continue;
            };
            let (live, address_at) = (u64::from(m.live), m.address_at);
            let stale = self.now >= mid && !m.has_leaf(epoch) && !m.has_leaf(epoch.saturating_sub(1));
            if (stale || bucket(epoch) > bucket(live))
                && let Some(proof) = self.prove_local(local, epoch)
            {
                let p = LiveProof { rule: BASE_RULE, identity: id, epoch, proof };
                self.take(&Item { kind: Kind::LiveProof.number(), bytes: encode(&p) });
            }
            let stated = self.address_record(address_at).map(|a| a.addr);
            if stated.as_ref() != Some(&self.cfg.listen) {
                let a = Address { rule: BASE_RULE, epoch, identity: id, addr: self.cfg.listen.clone() };
                if let Some(bytes) = self.sign_record(local, domain::REC_ADDR, &a) {
                    self.take(&Item { kind: Kind::Address.number(), bytes });
                }
            }
        }
    }

    /// Commits each local identity's next presence batch half a batch before it
    /// begins: builds its tree, stores the upper part, signs a batch record.
    fn chain_batches(&mut self, epoch: u64) {
        for local in 0..self.locals.len() {
            let Some(l) = self.locals.get(local) else {
                continue;
            };
            let (id, inc) = (l.id, l.inception);
            let Some(at) = inc.leaf_at(epoch) else {
                continue;
            };
            let next = at.batch.saturating_add(1);
            let half = (1u64 << inc.height) / 2;
            if epoch + half < inc.batch_start(next) || self.batches.contains_key(&(id, next)) || self.roll.find(&id).is_none() {
                continue;
            }
            let Some(tree) = l.build_batch(next) else {
                continue;
            };
            self.journal.put(&Local::upper_key(&id, next), &tree.to_bytes());
            let b = Batch { rule: BASE_RULE, identity: id, batch: next, root: tree.root() };
            if let Some(bytes) = self.sign_record(local, domain::REC_BATCH, &b) {
                self.take(&Item { kind: Kind::Batch.number(), bytes });
                self.log(Event::Batch { batch: next });
            }
        }
    }

    fn try_join(&mut self) {
        let interval = u64::from(self.cfg.net / 4).max(1);
        let now = self.now;
        let Some(j) = self.joining.as_mut() else {
            return;
        };
        if j.busy || (j.last_try != 0 && now < j.last_try + interval) {
            return;
        }
        j.busy = true;
        j.last_try = now;
        let addr = j.addr.clone();
        self.connect(addr, Conn::outbound(0, Purpose::Join));
    }

    /// Works the asks (`presents` false) or the presentations (`presents` true).
    fn work(&mut self, presents: bool) {
        let len = u64::from(self.cfg.net);
        let interval = (len / 8).max(1);
        if self.now < epoch_start(self.epoch, self.cfg.net) + len / 16 {
            return;
        }
        let list = if presents { &self.presents } else { &self.asks };
        let due: Vec<usize> = (0..list.len())
            .filter(|i| list.get(*i).is_some_and(|d| !d.done && !d.busy && d.epoch == self.epoch && (d.last_try == 0 || self.now >= d.last_try + interval)))
            .collect();
        for i in due {
            let outgoing = self.conns.values().filter(|c| c.purpose != Purpose::Inbound).count();
            if outgoing >= MAX_OUTGOING {
                return;
            }
            let list = if presents { &mut self.presents } else { &mut self.asks };
            let Some(d) = list.get_mut(i) else { continue };
            d.last_try = self.now;
            let d = d.clone();
            let Some(addr) = self.address_of(&d.other) else {
                continue;
            };
            let purpose = if presents { Purpose::Present { epoch: d.epoch, verifier: d.other } } else { Purpose::Ask { epoch: d.epoch, prover: d.other } };
            let list = if presents { &mut self.presents } else { &mut self.asks };
            if let Some(x) = list.get_mut(i) {
                x.busy = true;
            }
            self.connect(addr, Conn::outbound(d.local, purpose));
        }
    }

    /// Now and then, reconciles with a peer the peer policy picks.
    fn maybe_reconcile(&mut self) {
        if self.now < self.next_reconcile || self.genesis.is_none() || self.roll.is_empty() || self.locals.is_empty() {
            return;
        }
        let r = self.platform.random();
        let len = u64::from(self.cfg.net);
        let jitter = u64::from(u16::from_be_bytes([r[30], r[31]])) % (len / 8).max(1);
        self.next_reconcile = self.now + (len / 4).max(1) + jitter;
        let options: Vec<&n333_roll::Member> =
            self.roll.iter().filter(|m| self.local_index(&m.id).is_none() && self.address_record(m.address_at).is_some_and(|a| a.addr.is_some())).collect();
        let Some(peer) = crate::policy::pick(&options, &self.cfg.pinned, self.epoch, &r).map(|m| m.id) else {
            return;
        };
        if let Some(addr) = self.address_of(&peer) {
            self.connect(addr, Conn::outbound(0, Purpose::Reconcile));
        }
    }

    /// Whether `id` is one of this process's identities.
    #[must_use]
    pub fn is_local(&self, id: &Identity) -> bool {
        self.local_index(id).is_some()
    }
}
