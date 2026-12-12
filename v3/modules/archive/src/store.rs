//! The archive in memory: the identities, what the serving nodes observed of
//! them in the windows not yet closed, and the record chain.
//!
//! What several nodes observed of one identity is kept as views: nodes that agree
//! on every epoch both watched share one view, and a node that disagrees gets a
//! view of its own. Differences are written down as differences, never resolved:
//! deciding which node lied is not an archive's business.

use n333_crypto::Digest;
use n333_msg::{Equivocation, Seen, epochs_of};
use n333_presence::reaches;
use n333_wire::{Identity, Inception, decode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Epochs in one window: the attendance window, 77 days on the main network.
pub(crate) const WINDOW: u64 = 333;

/// One bit per epoch of a window, bit `i` the epoch `window * 333 + i`.
pub(crate) type Bits = [u64; 6];

/// The window an epoch is in.
pub(crate) const fn window_of(epoch: u64) -> u64 {
    epoch / WINDOW
}

pub(crate) fn bit(b: &Bits, i: u64) -> bool {
    b.get(usize::try_from(i / 64).unwrap_or(usize::MAX)).is_some_and(|w| w & (1 << (i % 64)) != 0)
}

fn set(b: &mut Bits, i: u64) {
    if let Some(w) = b.get_mut(usize::try_from(i / 64).unwrap_or(usize::MAX)) {
        *w |= 1 << (i % 64);
    }
}

/// Half keeps a summary of each closed window (D-115), full keeps every bit (D-118).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Half,
    Full,
}

/// What some nodes agree they observed of one identity in one window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct View {
    /// The serving nodes behind it, by their number in [`Archive::servers`].
    pub sources: Vec<u16>,
    pub present: Bits,
    pub watched: Bits,
}

impl View {
    fn agrees(&self, other: &Self) -> bool {
        self.present.iter().zip(&other.present).zip(self.watched.iter().zip(&other.watched)).all(|((a, b), (wa, wb))| (a ^ b) & wa & wb == 0)
    }

    fn take(&mut self, other: &Self) {
        for (a, b) in self.present.iter_mut().zip(&other.present) {
            *a |= b;
        }
        for (a, b) in self.watched.iter_mut().zip(&other.watched) {
            *a |= b;
        }
        for s in &other.sources {
            if !self.sources.contains(s) {
                self.sources.push(*s);
            }
        }
    }
}

/// The archiving node's own count of an epoch, from its status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stat {
    /// Its estimate of the believers.
    pub estimate: u64,
    /// The identities it counted present.
    pub leaves: u64,
}

/// One step of the record chain (spec/archive.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Head {
    pub epoch: u64,
    /// How many identities the archive held when it sealed the epoch.
    pub ids: u32,
    pub column: Digest,
    /// The estimate, `u64::MAX` when the archive did not run then.
    pub estimate: u64,
    pub head: Digest,
    /// One identity counted present, by number, and its chain value of the epoch.
    pub sample: Option<(u32, Digest)>,
}

/// The archiving identity's signature on a head.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HeadSig {
    pub epoch: u64,
    /// The signer's number in the chain's `signers`: an archive taken from a
    /// snapshot signs on with its own identity.
    pub by: u16,
    pub scheme: u8,
    pub signature: Vec<u8>,
}

/// A change of an identity's rule number, seen at an epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RuleChange {
    pub index: u32,
    pub epoch: u64,
    pub rule: u16,
}

/// One node's answer, all pages together.
#[derive(Clone, Debug, Default)]
pub(crate) struct Fetched {
    pub closed: u64,
    pub ran: Vec<u16>,
    pub seen: Vec<Seen>,
}

/// The archive.
#[derive(Debug)]
pub(crate) struct Archive {
    pub mode: Mode,
    pub net: u32,
    pub genesis: Identity,
    /// The first epoch this archive ran in (its own counts start there).
    pub start: u64,
    pub ids: Vec<[u8; 16]>,
    pub first_seen: Vec<u64>,
    pub docs: Vec<Option<Inception>>,
    pub values: Vec<Option<(u64, Digest)>>,
    index: HashMap<[u8; 16], u32>,
    pub rules: Vec<RuleChange>,
    pub servers: Vec<[u8; 16]>,
    /// The windows not yet closed: for each identity number, its views.
    pub windows: BTreeMap<u64, BTreeMap<u32, Vec<View>>>,
    pub stats: BTreeMap<u64, Stat>,
    pub heads: Vec<Head>,
    /// The identity documents of the archives that signed heads, in the order
    /// they first signed.
    pub signers: Vec<Vec<u8>>,
    pub sigs: Vec<HeadSig>,
    pub proofs: Vec<Vec<u8>>,
    /// Values that did not hash down to what the archive held (refused).
    pub bad_values: u64,
}

/// How the archive names an identity: bytes 0 to 8 and 16 to 24 of it. A
/// name of document version 2 is half SHA-3, half BLAKE2s, so this takes from
/// each half: whoever breaks one family cannot make an identity the archive
/// files under another's number.
pub(crate) fn prefix(id: &Identity) -> [u8; 16] {
    let mut p = [0u8; 16];
    for (slot, at) in p.chunks_exact_mut(8).zip([0, 16]) {
        slot.copy_from_slice(id.0.get(at..at + 8).unwrap_or(&[0; 8]));
    }
    p
}

impl Archive {
    pub(crate) fn new(mode: Mode, net: u32, genesis: Identity, start: u64) -> Self {
        Self {
            mode,
            net,
            genesis,
            start,
            ids: Vec::new(),
            first_seen: Vec::new(),
            docs: Vec::new(),
            values: Vec::new(),
            index: HashMap::new(),
            rules: Vec::new(),
            servers: Vec::new(),
            windows: BTreeMap::new(),
            stats: BTreeMap::new(),
            heads: Vec::new(),
            signers: Vec::new(),
            sigs: Vec::new(),
            proofs: Vec::new(),
            bad_values: 0,
        }
    }

    /// The number of an identity, added if new.
    pub(crate) fn intern(&mut self, p: [u8; 16], first_seen: u64) -> u32 {
        if let Some(i) = self.index.get(&p) {
            if let Some(f) = self.first_seen.get_mut(*i as usize) {
                *f = (*f).min(first_seen);
            }
            return *i;
        }
        let i = u32::try_from(self.ids.len()).unwrap_or(u32::MAX);
        self.index.insert(p, i);
        self.ids.push(p);
        self.first_seen.push(first_seen);
        self.docs.push(None);
        self.values.push(None);
        i
    }

    /// Names again by [`prefix`] every identity whose document the archive
    /// holds, for an archive written before 0.12 (which named identities by
    /// their first 16 bytes). One without a document keeps its old name.
    pub(crate) fn rename(&mut self) {
        self.index.clear();
        for (i, (p, doc)) in self.ids.iter_mut().zip(&self.docs).enumerate() {
            if let Some(d) = doc {
                *p = prefix(&d.identity());
            }
            self.index.insert(*p, u32::try_from(i).unwrap_or(u32::MAX));
        }
    }

    /// The number of an identity already held.
    pub(crate) fn number(&self, id: &Identity) -> Option<u32> {
        self.index.get(&prefix(id)).copied()
    }

    /// Whether the archive holds the identity document of `id`.
    pub(crate) fn has_document(&self, id: &Identity) -> bool {
        self.number(id).and_then(|i| self.docs.get(i as usize)).is_some_and(Option::is_some)
    }

    /// The number of a serving node, added if new.
    pub(crate) fn server(&mut self, id: &Identity) -> u16 {
        let p = prefix(id);
        if let Some(i) = self.servers.iter().position(|s| *s == p) {
            return u16::try_from(i).unwrap_or(u16::MAX);
        }
        self.servers.push(p);
        u16::try_from(self.servers.len() - 1).unwrap_or(u16::MAX)
    }

    /// The last epoch sealed into the record chain.
    pub(crate) fn sealed(&self) -> Option<u64> {
        self.heads.last().map(|h| h.epoch)
    }

    /// Takes one node's answer. Bits of epochs already sealed are dropped: the
    /// record chain fixed them. Returns the identities it named.
    pub(crate) fn merge(&mut self, source: &Identity, f: &Fetched) -> usize {
        let src = self.server(source);
        let ran = epochs_of(&f.ran, f.closed).unwrap_or_default();
        let after = self.sealed();
        for s in &f.seen {
            let Some(present) = epochs_of(&s.present, f.closed) else {
                continue;
            };
            let i = self.intern(prefix(&s.identity), s.first_seen);
            if let Some(d) = &s.document {
                self.take_document(i, &s.identity, d);
            }
            if let Some(v) = s.value {
                self.take_value(i, v);
            }
            self.take_rule(i, s.rule, f.closed);
            if let Some(p) = &s.proof {
                self.take_proof(p);
            }
            let fresh = |e: &u64| after.is_none_or(|a| *e > a);
            let watched = ran.iter().copied().filter(|e| *e >= s.since);
            self.take_bits(i, src, present.iter().copied().filter(fresh), watched.filter(fresh));
        }
        f.seen.len()
    }

    fn take_bits(&mut self, i: u32, src: u16, present: impl Iterator<Item = u64>, watched: impl Iterator<Item = u64>) {
        let mut views: BTreeMap<u64, View> = BTreeMap::new();
        for e in present {
            set(&mut views.entry(window_of(e)).or_default().present, e % WINDOW);
        }
        for e in watched {
            set(&mut views.entry(window_of(e)).or_default().watched, e % WINDOW);
        }
        for (w, mut v) in views {
            v.sources.push(src);
            let held = self.windows.entry(w).or_default().entry(i).or_default();
            match held.iter_mut().find(|h| h.agrees(&v)) {
                Some(h) => h.take(&v),
                None => held.push(v),
            }
        }
    }

    fn take_document(&mut self, i: u32, id: &Identity, bytes: &[u8]) {
        if let Some(doc) = Inception::from_bytes(bytes).filter(|d| d.identity() == *id)
            && let Some(slot) = self.docs.get_mut(i as usize)
        {
            *slot = Some(doc);
        }
    }

    /// Keeps a newer chain value if it hashes down to the one held, or to the
    /// anchor in the document for the first.
    fn take_value(&mut self, i: u32, (epoch, value): (u64, Digest)) {
        let Some(Some(doc)) = self.docs.get(i as usize).copied() else {
            return;
        };
        let held = self.values.get(i as usize).copied().flatten();
        if held.is_some_and(|(e, _)| e >= epoch) {
            return;
        }
        let ok = checks(&doc, epoch, &value, held);
        if ok && let Some(slot) = self.values.get_mut(i as usize) {
            *slot = Some((epoch, value));
        } else if !ok {
            self.bad_values += 1;
        }
    }

    fn take_rule(&mut self, i: u32, rule: u16, epoch: u64) {
        let last = self.rules.iter().rev().find(|r| r.index == i).map_or(n333_rules::BASE_RULE, |r| r.rule);
        if last != rule {
            self.rules.push(RuleChange { index: i, epoch, rule });
        }
    }

    fn take_proof(&mut self, bytes: &[u8]) {
        let ok = decode::<Equivocation>(bytes).ok().and_then(|e| e.check()).is_some();
        if ok && !self.proofs.iter().any(|p| p == bytes) {
            self.proofs.push(bytes.to_vec());
        }
    }

    /// Notes the archiving node's own counts of an epoch.
    pub(crate) fn count(&mut self, epoch: u64, stat: Stat) {
        self.stats.insert(epoch, stat);
    }
}

/// Whether `value`, claimed for `epoch`, hashes down to `held` (an earlier value
/// of the same batch) or, with none held, to the anchor of batch 0 in the
/// document. A value of a later batch with nothing held needs that batch's
/// record, which the archive does not keep: it is refused.
pub(crate) fn checks(doc: &Inception, epoch: u64, value: &Digest, held: Option<(u64, Digest)>) -> bool {
    let Some(at) = doc.leaf_at(epoch) else {
        return false;
    };
    let tweak = doc.tweak(at.batch);
    match held.and_then(|(e, v)| Some((doc.leaf_at(e)?, v))) {
        Some((h, v)) if h.batch == at.batch => reaches(&tweak, value, at.index + 1, &v, h.index + 1),
        _ => at.batch == 0 && reaches(&tweak, value, at.index + 1, &doc.anchor, 0),
    }
}
