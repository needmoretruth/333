//! Serving recent records (spec/archive.md): an archive asks a node what it
//! observed of the identities it watches, and the node answers a page at a time.
//!
//! A node keeps, for each identity it watches, the epochs of the last 333 it
//! counted it present in and its newest checked chain value. That is all an
//! archive needs to fill its record without fetching every leaf itself, and the
//! node holds it anyway, so serving it costs the node no memory.

use alloc::vec::Vec;
use n333_crypto::Digest;
use n333_wire::Identity;
use serde::{Deserialize, Serialize};

/// FROZEN: the epochs an Observed covers, the attendance window.
pub const WINDOW: u64 = 333;

/// The most observations one Observed carries: a page of a few tens of KB, so a
/// node never holds more than one page per request in memory.
pub const RECENT_PAGE: u16 = 256;

/// FROZEN refusal codes of an Observed: served.
pub const SERVED: u8 = 0;
/// FROZEN: refused, the asker had its share of this epoch.
pub const REFUSED_PEER: u8 = 1;
/// FROZEN: refused, the asker's network address had its share of this epoch.
pub const REFUSED_SOURCE: u8 = 2;
/// FROZEN: refused, the node gave all it serves in this epoch.
pub const REFUSED_NODE: u8 = 3;
/// FROZEN: refused, the node does not serve (any more).
pub const REFUSED_OFF: u8 = 4;
/// FROZEN: refused, the asker's Hello showed no identity.
pub const REFUSED_NO_IDENTITY: u8 = 5;

/// FROZEN: refused, the node holds no snapshot file of that name (any more).
pub const REFUSED_NO_FILE: u8 = 6;

/// FROZEN: refused, the node keeps no record of that window (it ran in none of
/// it, or it was dropped, or it has not left the attendance window yet).
pub const REFUSED_NO_WINDOW: u8 = 7;

/// The most bytes of a snapshot file one Part carries.
pub const PART_BYTES: u32 = 60 << 10;

/// An asker proves it holds the identity its Hello named (spec/archive.md):
/// a signature under `bound("333.v2.serve.prove", genesis)` over the serving
/// node's identity (the one its Hello named) and the epoch, both as on the wire.
/// A node gives its first share to identities it has itself counted present
/// for many epochs, so the claim has to be proven before it counts.
///
/// FROZEN layout (spec/archive.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prove {
    /// The epoch the asker signed for (the node takes this one and the one before).
    pub epoch: u64,
    /// The signature scheme number.
    pub scheme: u8,
    /// The signature.
    pub signature: Vec<u8>,
}

/// The body a [`Prove`] signs: the serving node's identity, then the epoch (8 bytes BE).
#[must_use]
pub fn prove_body(server: &Identity, epoch: u64) -> Vec<u8> {
    let mut b = server.0.to_vec();
    b.extend_from_slice(&epoch.to_be_bytes());
    b
}

/// An archive asks for part of a file of the snapshot the node offers.
///
/// FROZEN layout (spec/archive.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Take {
    /// The file: `manifest` or a name the manifest lists.
    pub name: alloc::string::String,
    /// The first byte wanted.
    pub offset: u64,
}

/// Part of a snapshot file, or a refusal.
///
/// FROZEN layout (spec/archive.md).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// [`SERVED`] or why not; a refusal carries nothing else.
    pub refused: u8,
    /// The file's whole length.
    pub total: u64,
    /// At most [`PART_BYTES`] bytes from the offset asked for.
    pub bytes: Vec<u8>,
}

/// An archive asks for one page of what the node observed.
///
/// FROZEN layout (spec/archive.md): other implementations serve and ask with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    /// Only identities after this one (the last of the page before); none for the first page.
    pub after: Option<Identity>,
    /// The most observations wanted (the node gives at most [`RECENT_PAGE`]).
    pub most: u16,
    /// Whether each observation carries the identity document (an archive
    /// that already holds them asks without).
    pub documents: bool,
}

/// An archive asks for one page of what the node observed in window `window`
/// (the epochs `333 window ..= 333 window + 332`), once those epochs have left
/// the node's attendance window. The answer is an [`Observed`] whose `closed` is
/// the window's last epoch, [`window_end`].
///
/// FROZEN layout (spec/archive.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    /// The window.
    pub window: u64,
    /// Only identities after this one; none for the first page.
    pub after: Option<Identity>,
    /// The most observations wanted (the node gives at most [`RECENT_PAGE`]).
    pub most: u16,
    /// Whether each observation carries the identity document, when the node
    /// still holds it.
    pub documents: bool,
}

/// The last epoch of window `window`: the `closed` of its [`Observed`], so its
/// runs cover exactly the window.
#[must_use]
pub const fn window_end(window: u64) -> u64 {
    window.saturating_mul(WINDOW).saturating_add(WINDOW - 1)
}

/// One page of observations, or a refusal.
///
/// FROZEN layout (spec/archive.md).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observed {
    /// [`SERVED`] or why not; a refusal carries nothing else.
    pub refused: u8,
    /// The newest epoch whose mark is final at the node: every bit below covers
    /// `closed - 332 ..= closed`.
    pub closed: u64,
    /// The epochs the node ran through (watched everything it held), as runs.
    pub ran: Vec<u16>,
    /// The observations, by identity.
    pub seen: Vec<Seen>,
    /// Whether identities after the last one remain.
    pub more: bool,
}

/// What a node observed of one identity it watches.
///
/// FROZEN layout (spec/archive.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// The identity.
    pub identity: Identity,
    /// The epoch the node first saw it (or the age it inherited).
    pub first_seen: u64,
    /// The first epoch the node watched it in: an epoch before is unknown here,
    /// not absent.
    pub since: u64,
    /// The rule number of its newest address record.
    pub rule: u16,
    /// The epochs the node counted it present in, as runs.
    pub present: Vec<u16>,
    /// Its newest chain value the node checked, and that value's epoch.
    pub value: Option<(u64, Digest)>,
    /// Its identity document (146 or 210 bytes), when asked for.
    pub document: Option<Vec<u8>>,
    /// The proof that it signed two contradicting records, if the node holds one.
    pub proof: Option<Vec<u8>>,
}

/// The bits of the window `closed - 332 ..= closed`, oldest first, as run
/// lengths: off, on, off, ... (the first may be 0); a trailing off run is left out.
#[must_use]
pub fn runs(bit: impl Fn(u64) -> bool, closed: u64) -> Vec<u16> {
    let mut out = Vec::new();
    let (mut state, mut length) = (false, 0u16);
    for k in (0..WINDOW).rev() {
        let on = closed.checked_sub(k).is_some_and(&bit);
        if on != state {
            out.push(length);
            (state, length) = (on, 0);
        }
        length += 1;
    }
    if state {
        out.push(length);
    }
    out
}

/// The epochs set in `runs` over the window ending at `closed`, oldest first.
/// `None` unless they are the one encoding of a set of epochs of the window:
/// within it, no empty run after the first, no trailing off run, nothing before
/// epoch 0.
#[must_use]
pub fn epochs_of(runs: &[u16], closed: u64) -> Option<Vec<u64>> {
    if runs.len() % 2 == 1 {
        return None;
    }
    let (mut at, mut out) = (0u64, Vec::new());
    for (i, r) in runs.iter().enumerate() {
        if *r == 0 && i > 0 {
            return None;
        }
        let end = at + u64::from(*r);
        if end > WINDOW {
            return None;
        }
        if i % 2 == 1 {
            for k in at..end {
                out.push(closed.checked_sub(WINDOW - 1 - k)?);
            }
        }
        at = end;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_round_trip_and_refuse_other_encodings() {
        let closed = 1000;
        let on = |e: u64| (700..710).contains(&e) || e == 1000 || e == 900;
        let r = runs(on, closed);
        assert_eq!(r, alloc::vec![32, 10, 190, 1, 99, 1]);
        let back = epochs_of(&r, closed).unwrap();
        assert!(back.iter().all(|e| on(*e)) && back.len() == 12);
        assert_eq!(runs(|_| false, closed), Vec::<u16>::new());
        assert_eq!(runs(|_| true, closed), alloc::vec![0, 333]);
        assert_eq!(epochs_of(&[0, 333], closed).unwrap().len(), 333);
        assert!(epochs_of(&[0, 334], closed).is_none(), "more than the window");
        assert!(epochs_of(&[3, 0, 2, 1], closed).is_none(), "an empty run after the first");
        assert!(epochs_of(&[3, 2, 4], closed).is_none(), "a trailing off run");
        assert!(epochs_of(&[0, 10], 5).is_none(), "epochs before 0");
        // Early in a network the window reaches before epoch 0: those bits are off.
        assert_eq!(runs(|e| e <= 5, 5), alloc::vec![327, 6]);
        assert_eq!(epochs_of(&[327, 6], 5).unwrap(), (0..=5).collect::<Vec<u64>>());
    }
}
