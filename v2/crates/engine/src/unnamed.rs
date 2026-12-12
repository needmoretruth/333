//! A document being made before its nonce is chosen (spec/stable.md 4.4),
//! for a search for a name with more threes.

use crate::local::Local;
use alloc::vec::Vec;
use n333_crypto::bridge::Roots;
use n333_crypto::{SecretKey, Seed, Suite};
use n333_presence::{Checkpoints, Tweak, Value, batch_seed_in, chain_seed_in, node_number};
use n333_wire::{Inception, Prefix};

/// A document being made before its nonce is chosen (spec/stable.md 4.4):
/// everything but the anchor of its first chain, which depends on the node
/// number the nonce carries, and the nonce. A search for a name with more
/// threes tries its nonces from [`Self::node`] on, into the next numbers
/// once one number's 2^32 run out ([`Self::document`]); [`Self::named`]
/// makes the identity.
pub struct Unnamed {
    pub(crate) seed: Seed,
    pub(crate) key: SecretKey,
    pub(crate) suite: Suite,
    pub(crate) roots: Roots,
    /// The document with a zero anchor and the first nonce of its number.
    pub(crate) base: Inception,
}

impl core::fmt::Debug for Unnamed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Unnamed(created {}, node {})", self.base.created, self.node())
    }
}

impl Unnamed {
    /// The node number its search starts at: the identity's own (0 for a new
    /// identity, the old document's for a crossing).
    #[must_use]
    pub const fn node(&self) -> u32 {
        node_number(self.base.nonce)
    }

    /// The first chain of node number `node`: its anchor and checkpoints.
    fn chain(&self, node: u32) -> Option<(Value, Checkpoints)> {
        let from = u64::from(node) << 32;
        let tweak = Tweak::in_suite(self.suite, &self.base.key, 0);
        Checkpoints::build(&batch_seed_in(self.suite, &chain_seed_in(self.suite, &self.seed, from), 0), &tweak, u32::from(self.base.height))
    }

    /// The document with node number `node`'s chain and the first nonce of
    /// that number: what a search hashes with nonces `node * 2^32` to
    /// `(node + 1) * 2^32 - 1`. Builds the chain (about a second at the
    /// default height on a PC).
    #[must_use]
    pub fn document(&self, node: u32) -> Option<Inception> {
        let (anchor, _) = self.chain(node)?;
        Some(Inception { anchor, nonce: u64::from(node) << 32, ..self.base })
    }

    /// The identity with nonce `nonce` when it makes a name the network takes,
    /// else with the first nonce from [`Self::node`] that does (about 4,096
    /// tries). Returns it and the encoded checkpoints of its first chain to
    /// store.
    #[must_use]
    pub fn named(self, nonce: Option<u64>) -> Option<(Local, Vec<u8>)> {
        let given = nonce.and_then(|n| {
            let (anchor, marks) = self.chain(node_number(n))?;
            let doc = Inception { anchor, nonce: n, ..self.base };
            (doc.identity().prefix() == Prefix::Faithful).then_some((doc, marks))
        });
        let (inception, marks) = match given {
            Some(found) => found,
            None => {
                let (anchor, marks) = self.chain(self.node())?;
                let mut doc = Inception { anchor, ..self.base };
                // The search stays within the node's number: a prefix turns
                // up in about 4,096 tries, far below 2^32.
                doc.nonce = doc.search(self.base.nonce, 1, u64::from(u32::MAX), |id| id.prefix() == Prefix::Faithful)?;
                (doc, marks)
            }
        };
        let Self { seed, key, suite, roots, base } = self;
        let public = base.key;
        Some((
            Local { id: inception.identity(), inception, seed, key, public, suite, roots: Some(roots), bridges: core::cell::OnceCell::new() },
            marks.to_bytes(),
        ))
    }
}
