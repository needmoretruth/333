//! Sealing epochs into the record chain (spec/archive.md).
//!
//! Each epoch gets a head `h_e = H(h_(e-1), e, column_e, estimate_e)`, where the
//! column says which archived identities were counted present in it. Every
//! fourth head is signed by the archiving identity, and each epoch carries one
//! sample proof: the chain value, for that epoch, of one identity counted present,
//! picked by the head before so the archive cannot choose it.
//!
//! `H` hashes in both bridge families (`Family::both`: half SHA-3, half
//! BLAKE2s), so the record outlasts the suite it was sealed in: whoever breaks
//! one family cannot put another column under a head. A chain sealed before
//! 0.12 in SHA-256 is sealed again so when it is opened ([`Archive::reseal`]),
//! and the archive signs its newest head with the key it signs with now.

use crate::store::{Archive, Head, HeadSig, View, WINDOW, bit, window_of};
use n333_crypto::{Digest, Family, PublicKey, domain, sign};
use n333_engine::Local;
use n333_msg::bound;
use n333_wire::{Identity, Inception};
use std::collections::BTreeMap;

/// Heads at epochs that are multiples of this are signed.
pub(crate) const SIGN_EVERY: u64 = 4;

/// The archiving identity (the node's first): it signs heads and manifests.
pub(crate) struct Signer(pub Local);

impl Signer {
    /// Its identity document.
    pub(crate) const fn doc(&self) -> &Inception {
        &self.0.inception
    }

    /// The scheme and key it signs with now.
    pub(crate) fn public(&self) -> (u8, PublicKey) {
        (self.0.key().scheme().number(), *self.0.public())
    }

    /// Signs `body` under the archive domain `what` of `genesis`.
    pub(crate) fn sign(&self, what: &[u8], genesis: &Identity, body: &[u8]) -> Option<(u8, Vec<u8>)> {
        let mut r = [0u8; 32];
        getrandom::fill(&mut r).ok()?;
        let key = self.0.key();
        sign(key, &bound(what, genesis), body, r).ok().map(|s| (key.scheme().number(), s.0.to_vec()))
    }
}

/// What a signature on a head covers: the epoch and the head.
pub(crate) fn head_body(epoch: u64, head: &Digest) -> Vec<u8> {
    let mut b = epoch.to_be_bytes().to_vec();
    b.extend_from_slice(head);
    b
}

/// The column of `epoch` over `ids` identities: bit `i` set when any view of
/// identity `i` says present. Its hash binds the count too.
pub(crate) fn column_hash(epoch: u64, ids: u32, rows: Option<&BTreeMap<u32, Vec<View>>>) -> (Digest, Vec<u32>) {
    let mut map = vec![0u8; (ids as usize).div_ceil(8)];
    let mut present = Vec::new();
    for (i, views) in rows.into_iter().flatten() {
        if *i < ids && views.iter().any(|v| bit(&v.present, epoch % WINDOW)) {
            if let Some(b) = map.get_mut((*i / 8) as usize) {
                *b |= 1 << (i % 8);
            }
            present.push(*i);
        }
    }
    (Family::both(domain::ARCHIVE_COLUMN, &[&epoch.to_be_bytes(), &ids.to_be_bytes(), &map]), present)
}

/// The next head.
pub(crate) fn next_head(prev: &Digest, epoch: u64, column: &Digest, estimate: u64) -> Digest {
    Family::both(domain::ARCHIVE_HEAD, &[prev, &epoch.to_be_bytes(), column, &estimate.to_be_bytes()])
}

impl Archive {
    /// The first epoch any node watched an archived identity in.
    fn first_epoch(&self) -> Option<u64> {
        let (w, rows) = self.windows.iter().next()?;
        let first = rows.values().flatten().filter_map(|v| (0..WINDOW).find(|i| bit(&v.watched, *i) || bit(&v.present, *i))).min()?;
        Some(w * WINDOW + first)
    }

    /// Seals every epoch up to `upto` not sealed yet; returns the windows that
    /// closed (every epoch of them sealed), to be written once and dropped.
    pub(crate) fn seal(&mut self, upto: u64, signer: &Signer) -> Vec<(u64, BTreeMap<u32, Vec<View>>)> {
        let Some(from) = self.sealed().map(|s| s + 1).or_else(|| self.first_epoch()) else {
            return Vec::new();
        };
        for e in from..=upto {
            self.seal_one(e, signer);
        }
        let closed: Vec<u64> = self.windows.keys().copied().filter(|w| (w + 1) * WINDOW <= upto + 1).collect();
        closed.into_iter().filter_map(|w| Some((w, self.windows.remove(&w)?))).collect()
    }

    fn seal_one(&mut self, e: u64, signer: &Signer) {
        let ids = u32::try_from(self.ids.len()).unwrap_or(u32::MAX);
        let (column, present) = column_hash(e, ids, self.windows.get(&window_of(e)));
        let estimate = self.stats.get(&e).map_or(u64::MAX, |s| s.estimate);
        let prev = self.heads.last().map_or([0u8; 32], |h| h.head);
        let head = next_head(&prev, e, &column, estimate);
        let sample = self.sample(e, &prev, &present);
        self.heads.push(Head { epoch: e, ids, column, estimate, head, sample });
        if e.is_multiple_of(SIGN_EVERY) && e >= self.start {
            self.sign_head(e, &head, signer);
        }
    }

    /// Signs the head of epoch `e`.
    fn sign_head(&mut self, e: u64, head: &Digest, signer: &Signer) {
        let Some((scheme, signature)) = signer.sign(domain::ARCHIVE_SIGN_HEAD, &self.genesis, &head_body(e, head)) else {
            return;
        };
        let doc = signer.doc().to_bytes().to_vec();
        let by = self.signers.iter().position(|d| *d == doc).unwrap_or_else(|| {
            self.signers.push(doc);
            self.signers.len() - 1
        });
        self.sigs.push(HeadSig { epoch: e, by: u16::try_from(by).unwrap_or(u16::MAX), scheme, signature });
    }

    /// Signs the newest head with the key `signer` signs with now, unless one
    /// of its signatures already checks with that key: after the chain was
    /// sealed again, and after the archiving identity crossed to a new suite
    /// or was recovered, the record carries a signature its readers check.
    pub(crate) fn sign_newest(&mut self, signer: &Signer) -> bool {
        let Some(h) = self.heads.last().map(|h| (h.epoch, h.head)) else { return false };
        let keys = crate::snapshot::Keys::from([(signer.0.id, signer.public())]);
        if crate::snapshot::signed_by(&self.genesis, &self.heads, &self.signers, &self.sigs, &keys).contains(&signer.0.id) {
            return false;
        }
        self.sign_head(h.0, &h.1, signer);
        true
    }

    /// Seals the chain again in both families: every column whose window's
    /// bits are still held (in `bits` or open) and every head from the first.
    /// The signatures on the old heads no longer apply and are dropped;
    /// [`Self::sign_newest`] signs the new chain. A column whose window was
    /// let go (`--keep`) stays as it was, a link of the chain only.
    pub(crate) fn reseal(&mut self, bits: &BTreeMap<u64, BTreeMap<u32, Vec<View>>>) {
        let mut prev = [0u8; 32];
        let windows = &self.windows;
        for h in &mut self.heads {
            if let Some(rows) = bits.get(&window_of(h.epoch)).or_else(|| windows.get(&window_of(h.epoch))) {
                h.column = column_hash(h.epoch, h.ids, Some(rows)).0;
            }
            h.head = next_head(&prev, h.epoch, &h.column, h.estimate);
            prev = h.head;
        }
        self.sigs.clear();
        self.signers.clear();
    }

    /// The chain value of epoch `e` of one identity counted present in it,
    /// picked by `prev`, hashed down from the newest value held.
    fn sample(&self, e: u64, prev: &Digest, present: &[u32]) -> Option<(u32, Digest)> {
        let n = u64::try_from(present.len()).ok().filter(|n| *n > 0)?;
        let mut first = [0u8; 8];
        first.copy_from_slice(prev.get(..8)?);
        let start = usize::try_from(u64::from_be_bytes(first) % n).ok()?;
        // The picked one first; if its value cannot reach `e`, the next ones.
        present.iter().cycle().skip(start).take(present.len()).find_map(|i| {
            let doc = self.docs.get(*i as usize).copied().flatten()?;
            let (held_at, held) = self.values.get(*i as usize).copied().flatten()?;
            let (at, from) = (doc.leaf_at(e)?, doc.leaf_at(held_at)?);
            (at.batch == from.batch && held_at >= e).then(|| (*i, doc.tweak(at.batch).walk(held, from.index + 1, at.index + 1)))
        })
    }
}
