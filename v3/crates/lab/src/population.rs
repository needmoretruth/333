//! A simulated population of identities for the sampling comparison: who exists,
//! who runs in each epoch, and which address records they sign.
//!
//! Each identity lives a while (it leaves for good with probability `depart` an
//! epoch and a newcomer takes its place, so the population stays at N), runs in
//! spells (it stops with probability `stop` an epoch and starts again with
//! probability `start`), and signs a new address record when it joins, when its
//! address changes (probability `moves` an epoch while it runs) and when its
//! record reaches the age `resign` (if ever). A record's sample key is a uniform 64-bit
//! value, as an item id is. The noise is the project's SHA-256 run as a counter:
//! deterministic, so two runs print the same tables.

use n333_crypto::hash;
use n333_rules::RECORD_LIFE;
use n333_wire::Identity;

/// Deterministic noise for the simulation (not for anything secret).
pub(crate) struct Noise {
    seed: u64,
    counter: u64,
    buf: [u64; 4],
    left: usize,
}

impl Noise {
    pub(crate) const fn new(seed: u64) -> Self {
        Self { seed, counter: 0, buf: [0; 4], left: 0 }
    }

    pub(crate) fn u64(&mut self) -> u64 {
        if self.left == 0 {
            let mut input = [0u8; 16];
            let (a, b) = input.split_at_mut(8);
            a.copy_from_slice(&self.seed.to_be_bytes());
            b.copy_from_slice(&self.counter.to_be_bytes());
            self.counter += 1;
            let d = hash(b"333.lab.noise", &input);
            for (i, chunk) in d.chunks_exact(8).enumerate() {
                let mut b = [0u8; 8];
                b.copy_from_slice(chunk);
                if let Some(slot) = self.buf.get_mut(i) {
                    *slot = u64::from_be_bytes(b);
                }
            }
            self.left = 4;
        }
        self.left -= 1;
        self.buf.get(self.left).copied().unwrap_or_default()
    }

    /// Uniform in (0, 1].
    pub(crate) fn unit(&mut self) -> f64 {
        ((self.u64() >> 11) as f64 + 1.0) / (1u64 << 53) as f64
    }

    /// Epochs until an event of probability `p` an epoch happens (at least 1).
    pub(crate) fn wait(&mut self, p: f64) -> u32 {
        if p <= 0.0 {
            return u32::MAX;
        }
        let w = (self.unit().ln() / (1.0 - p).ln()).ceil();
        if w >= f64::from(u32::MAX) { u32::MAX } else { (w as u32).max(1) }
    }
}

/// The population's habits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Habits {
    pub depart: f64,
    pub stop: f64,
    pub start: f64,
    pub moves: f64,
    /// Epochs after which a running identity signs a new record anyway
    /// (`u64::MAX`: never).
    pub resign: u64,
    /// A new address needs no new record (the record names no address).
    pub split: bool,
}

/// The program default for the comparison: a life of about 1,000 epochs (seven
/// months), spells of 20 epochs running and 4 stopped (83% present), an address
/// change every 100 epochs of running, no record signed only to stay fresh (the
/// leaves show liveness, spec/sample.md 2).
pub(crate) const HABITS: Habits = Habits { depart: 0.001, stop: 0.05, start: 0.25, moves: 0.01, resign: u64::MAX, split: false };

/// One place in the population, held by one identity at a time.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Slot {
    /// Which identity holds it (the count of those before).
    pub inc: u32,
    /// Where the identity lies in identity space (its first 8 bytes).
    pub id: u64,
    /// The sample key of its newest address record.
    pub key: u64,
    /// The epoch of that record.
    pub stated: u32,
    pub online: bool,
    toggle: u32,
    leaves: u32,
    moves: u32,
    /// Present in every epoch and never re-signing (a Sybil kept by an attacker).
    pub sybil: bool,
}

/// A record signed in an epoch.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Signed {
    /// A newcomer's first record (not a new record of one already known).
    pub joined: bool,
    pub slot: u32,
    pub inc: u32,
    pub key: u64,
    pub stated: u64,
}

/// The population.
pub(crate) struct Population {
    pub slots: Vec<Slot>,
    pub habits: Habits,
    pub noise: Noise,
    pub epoch: u64,
}

/// The identity bytes of the identity holding `slot` as its `inc`-th holder.
pub(crate) fn ident(slot: u32, inc: u32) -> Identity {
    let [a, b, c, d] = slot.to_be_bytes();
    let [e, f, g, h] = inc.to_be_bytes();
    let mut out = [0u8; 32];
    for (o, v) in out.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *o = v;
    }
    Identity(out)
}

/// The slot and holder an identity made by [`ident`] stands for.
pub(crate) fn slot_of(id: &Identity) -> (u32, u32) {
    let [a, b, c, d, e, f, g, h, ..] = id.0;
    (u32::from_be_bytes([a, b, c, d]), u32::from_be_bytes([e, f, g, h]))
}

impl Population {
    /// `n` identities in their steady state at epoch `epoch` (records of every
    /// age up to the record life, a sixth stopped).
    pub(crate) fn new(n: usize, habits: Habits, seed: u64, epoch: u64) -> Self {
        let mut p = Self { slots: Vec::with_capacity(n), habits, noise: Noise::new(seed), epoch };
        let on_share = habits.start / (habits.start + habits.stop);
        for _ in 0..n {
            let mut s = Slot::default();
            p.arrive(&mut s, epoch);
            s.stated = u32::try_from(epoch.saturating_sub(p.noise.u64() % habits.resign.clamp(1, RECORD_LIFE))).unwrap_or(0);
            s.online = p.noise.unit() <= on_share;
            p.slots.push(s);
        }
        p
    }

    /// A newcomer takes slot `s` in `epoch`.
    fn arrive(&mut self, s: &mut Slot, epoch: u64) {
        let e = u32::try_from(epoch).unwrap_or(u32::MAX);
        s.id = self.noise.u64();
        s.key = self.noise.u64();
        s.stated = e;
        s.online = true;
        s.toggle = e.saturating_add(self.noise.wait(self.habits.stop));
        s.leaves = e.saturating_add(self.noise.wait(self.habits.depart));
        s.moves = e.saturating_add(self.noise.wait(self.habits.moves));
    }

    /// Adds identities that are present in every epoch and sign once, with ids
    /// from `id` (Sybils); returns their slots.
    pub(crate) fn add_sybils(&mut self, ids: impl Iterator<Item = (u64, u64)>, out: &mut Vec<Signed>) -> Vec<u32> {
        let e = u32::try_from(self.epoch).unwrap_or(u32::MAX);
        let mut made = Vec::new();
        for (id, key) in ids {
            let slot = u32::try_from(self.slots.len()).unwrap_or(u32::MAX);
            self.slots.push(Slot { inc: 0, id, key, stated: e, online: true, toggle: u32::MAX, leaves: u32::MAX, moves: u32::MAX, sybil: true });
            out.push(Signed { joined: true, slot, inc: 0, key, stated: self.epoch });
            made.push(slot);
        }
        made
    }

    /// Moves to the next epoch; the records signed in it.
    pub(crate) fn step(&mut self) -> Vec<Signed> {
        self.epoch += 1;
        let e = u32::try_from(self.epoch).unwrap_or(u32::MAX);
        let mut out = Vec::new();
        let mut slots = core::mem::take(&mut self.slots);
        for (i, s) in slots.iter_mut().enumerate() {
            if s.sybil {
                continue;
            }
            let mut signs = false;
            let joined = s.leaves <= e;
            if joined {
                s.inc += 1;
                self.arrive(s, self.epoch);
                signs = true;
            }
            if s.toggle <= e {
                s.online = !s.online;
                let p = if s.online { self.habits.stop } else { self.habits.start };
                s.toggle = e.saturating_add(self.noise.wait(p));
            }
            let moved = s.online && s.moves <= e;
            if moved {
                s.moves = e.saturating_add(self.noise.wait(self.habits.moves));
            }
            if s.online && ((moved && !self.habits.split) || u64::from(s.stated).saturating_add(self.habits.resign) <= self.epoch) && !signs {
                s.key = self.noise.u64();
                s.stated = e;
                signs = true;
            }
            if signs {
                out.push(Signed { joined, slot: u32::try_from(i).unwrap_or(u32::MAX), inc: s.inc, key: s.key, stated: self.epoch });
            }
        }
        self.slots = slots;
        out
    }

    /// Whether the identity `inc` of `slot` runs (shows its leaf) now.
    pub(crate) fn present(&self, slot: u32, inc: u32) -> bool {
        self.slots.get(slot as usize).is_some_and(|s| s.inc == inc && s.online)
    }

    /// Identities present now, Sybils apart and with them.
    pub(crate) fn present_count(&self) -> (u64, u64) {
        let honest = self.slots.iter().filter(|s| s.online && !s.sybil).count() as u64;
        let sybil = self.slots.iter().filter(|s| s.online && s.sybil).count() as u64;
        (honest, sybil)
    }
}
