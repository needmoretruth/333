//! The three ways of judging the network compared on one population: nearest
//! records (the rule chosen, on the real watch table), secret intervals (design
//! A) and committed heads with intervals chosen afterwards (hypothesis B).

use crate::population::{Noise, Population, Signed, ident, slot_of};
use n333_roll::{Admit, Entry, Watch};
use n333_wire::Identity;
use std::collections::BTreeSet;

/// How a leaf reaches an observer: the identity's own connection (it pushes to
/// the nodes nearest its key, or the observer dials it) when one of the two can
/// be dialled, and `sources` relays that hold it, `hostile` of them in an
/// attacker's hands (they pass on nothing). A relay that cannot invent a leaf or a
/// record (both are signed) can only hide.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Paths {
    pub direct: f64,
    pub sources: u32,
    pub hostile: u32,
    pub relay: f64,
}

/// Seven in ten nodes take connections: some direct path exists for 91% of pairs.
pub(crate) const HONEST: Paths = Paths { direct: 0.91, sources: 4, hostile: 0, relay: 0.9 };

impl Paths {
    /// How many paths brought one leaf.
    pub(crate) fn delivered(&self, noise: &mut Noise) -> u32 {
        let mut n = u32::from(noise.unit() <= self.direct);
        for _ in self.hostile..self.sources {
            n += u32::from(noise.unit() <= self.relay);
        }
        n
    }
}

/// The rule chosen: the K identities whose record keys lie nearest a centre.
pub(crate) struct Nearest {
    pub watch: Watch,
    /// A leaf counted keeps the record fresh, as a new signature would (liveness
    /// seen through leaves).
    pub live: bool,
    /// Records of identities signed before this epoch that reconciliation
    /// brought in (the reach grew back, or one left the table and came near again).
    pub swept: u64,
    /// Identities kept in the table past K (the neighbour choice's, as the
    /// engine keeps them: `n333_engine::policy::keep`).
    pub kept: BTreeSet<Identity>,
}

impl Nearest {
    pub(crate) fn new(k: usize, centre: u64, epoch: u64) -> Self {
        let mut watch = Watch::new(k, epoch);
        watch.set_centre(centre);
        Self { watch, live: true, swept: 0, kept: BTreeSet::new() }
    }

    /// Takes the records signed this epoch, as reconciliation brings them.
    pub(crate) fn take(&mut self, signed: &[Signed], epoch: u64) {
        let Self { watch, kept, .. } = self;
        for s in signed {
            let id = ident(s.slot, s.inc);
            if watch.find(&id).is_some() {
                if !watch.restate(&id, s.key, s.stated, kept.contains(&id)) {
                    watch.remove(&id);
                }
                continue;
            }
            match watch.admit(s.key, s.stated, epoch, |x| kept.contains(x)) {
                Admit::Room | Admit::Evicted(_) => {
                    let mut e = Entry::new(id, epoch, 0);
                    e.key = s.key;
                    e.stated = u32::try_from(s.stated).unwrap_or(u32::MAX);
                    watch.insert(e, true);
                }
                Admit::Refused => {}
            }
        }
        watch.trim(epoch, |x| kept.contains(x));
    }

    /// Takes the records reconciliation brings besides this epoch's: those of
    /// every identity within the reach that it does not hold. A peer sends a
    /// record whose identity is in its sample; with liveness seen through leaves
    /// that is every identity that runs, however old its record (it waits for its
    /// leaf outside the sample, and one that is off then may come again).
    pub(crate) fn fill(&mut self, pop: &Population, epoch: u64) {
        let (centre, reach) = (self.watch.centre(), self.watch.reach());
        let at = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
        let missing: Vec<Signed> = pop
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| (s.key ^ centre) < reach && (self.live || n333_rules::fresh(u64::from(s.stated), epoch)))
            .map(|(i, s)| Signed { joined: false, slot: at(i), inc: s.inc, key: s.key, stated: u64::from(s.stated) })
            .filter(|s| self.watch.find(&ident(s.slot, s.inc)).is_none())
            .collect();
        self.take(&missing, epoch);
        self.swept += missing.iter().filter(|s| self.watch.find(&ident(s.slot, s.inc)).is_some()).count() as u64;
    }

    /// Counts the leaves that reached it this epoch.
    pub(crate) fn count(&mut self, pop: &Population, paths: Option<&Paths>, noise: &mut Noise) {
        let e = pop.epoch;
        self.watch.advance(e);
        if let Some(c) = e.checked_sub(2) {
            self.watch.ran(c);
        }
        let shown: Vec<_> = self
            .watch
            .iter()
            .map(|x| x.id)
            .filter(|id| {
                let (slot, inc) = slot_of(id);
                pop.present(slot, inc)
            })
            .collect();
        for id in shown {
            if paths.is_none_or(|p| p.delivered(noise) >= 1)
                && self.watch.count(&id, e, e)
                && self.live
                && let Some(x) = self.watch.find_mut(&id)
            {
                x.hold(e, [0; 32]);
            }
        }
    }

    /// A copy to count one way of delivering leaves on (`n333-lab route`).
    pub(crate) fn fork(&self) -> Self {
        Self { watch: self.watch.clone(), live: self.live, swept: self.swept, kept: self.kept.clone() }
    }

    /// Counts present the identities `ids` whose leaves of `epoch` reached it.
    pub(crate) fn count_delivered(&mut self, epoch: u64, ids: &[n333_wire::Identity]) {
        self.watch.advance(epoch);
        for id in ids {
            self.watch.count(id, epoch, epoch);
        }
    }

    pub(crate) fn estimate(&self, epoch: u64) -> f64 {
        self.watch.estimate(epoch).present as f64
    }
}

/// Design A: `m` secret intervals of identity space, each expected to hold K/m
/// identities; the estimate is the median of the intervals' counts scaled by
/// their widths. `two` asks for two paths per leaf.
pub(crate) struct Intervals {
    pub starts: Vec<u64>,
    pub width: u64,
    pub two: bool,
    members: Vec<Vec<u32>>,
    last: f64,
}

impl Intervals {
    pub(crate) fn new(k: usize, m: usize, n: usize, two: bool, pop: &Population, noise: &mut Noise) -> Self {
        let width = ((k as f64 / m as f64) / n as f64 * 18_446_744_073_709_551_616.0) as u64;
        let starts: Vec<u64> = (0..m).map(|_| noise.u64()).collect();
        let mut a = Self { starts, width, two, members: vec![Vec::new(); m], last: 0.0 };
        for (i, s) in pop.slots.iter().enumerate() {
            a.place(u32::try_from(i).unwrap_or(u32::MAX), s.id);
        }
        a
    }

    fn place(&mut self, slot: u32, id: u64) {
        for (j, st) in self.starts.iter().enumerate() {
            if id.wrapping_sub(*st) < self.width
                && let Some(m) = self.members.get_mut(j)
            {
                m.push(slot);
            }
        }
    }

    /// New identities in the intervals join their members (generous to A: it
    /// learns of every newcomer at once).
    pub(crate) fn take(&mut self, signed: &[Signed], pop: &Population) {
        for s in signed.iter().filter(|s| s.joined) {
            if let Some(p) = pop.slots.get(s.slot as usize).filter(|p| p.inc == s.inc) {
                self.place(s.slot, p.id);
            }
        }
    }

    pub(crate) fn count(&mut self, pop: &Population, paths: &Paths, noise: &mut Noise) {
        let scale = 18_446_744_073_709_551_616.0 / self.width as f64;
        let mut per: Vec<f64> = Vec::with_capacity(self.members.len());
        for (j, m) in self.members.iter_mut().enumerate() {
            let st = self.starts.get(j).copied().unwrap_or_default();
            m.retain(|slot| pop.slots.get(*slot as usize).is_some_and(|s| s.id.wrapping_sub(st) < self.width));
            let need = if self.two { 2 } else { 1 };
            let mut a = 0u64;
            for slot in m.iter() {
                let Some(s) = pop.slots.get(*slot as usize) else { continue };
                if s.online && paths.delivered(noise) >= need {
                    a += 1;
                }
            }
            per.push(a as f64 * scale);
        }
        per.sort_by(f64::total_cmp);
        self.last = per.get(per.len() / 2).copied().unwrap_or_default();
    }

    pub(crate) const fn estimate(&self) -> f64 {
        self.last
    }

    /// Identities it watches now.
    pub(crate) fn watched(&self) -> usize {
        self.members.iter().map(Vec::len).sum()
    }
}

/// Hypothesis B: after an epoch the node picks an interval of K/N of identity
/// space and asks `sources` peers for the leaves they committed to in it. Each
/// source holds K identities of its own choosing (the first that reached it:
/// any K), so a leaf is shown only if some source holds it.
pub(crate) struct Heads {
    pub sources: Vec<u64>,
    pub k: usize,
}

impl Heads {
    pub(crate) fn estimate(&self, pop: &Population, n: usize, paths: &Paths, noise: &mut Noise) -> f64 {
        let width = (self.k as f64 / n as f64 * 18_446_744_073_709_551_616.0) as u64;
        let start = noise.u64();
        let share = (self.k as f64 / n as f64 * 18_446_744_073_709_551_616.0) as u64;
        let honest = self.sources.iter().skip(paths.hostile as usize);
        let held: Vec<u64> = honest.copied().collect();
        let mut seen = 0u64;
        for (i, s) in pop.slots.iter().enumerate() {
            if !s.online || s.id.wrapping_sub(start) >= width {
                continue;
            }
            let tag = (i as u64) << 32 | u64::from(s.inc);
            if held.iter().any(|src| holds(*src, tag) < share) {
                seen += 1;
            }
        }
        seen as f64 * 18_446_744_073_709_551_616.0 / width as f64
    }
}

/// Whether source `src` holds identity `tag`, as a uniform number to compare
/// with the share it holds.
fn holds(src: u64, tag: u64) -> u64 {
    let mut b = [0u8; 16];
    let (x, y) = b.split_at_mut(8);
    x.copy_from_slice(&src.to_be_bytes());
    y.copy_from_slice(&tag.to_be_bytes());
    let d = n333_crypto::hash(b"333.lab.holds", &b);
    let [a, b2, c, e, f, g, h, i, ..] = d;
    u64::from_be_bytes([a, b2, c, e, f, g, h, i])
}
