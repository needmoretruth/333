//! What a computer with a network asks the one that has the backup to sign, as a
//! file carried by hand.
//!
//! FROZEN with version 1: the bytes that begin it and the encoding of [`Ask`], as
//! two computers read each other's files and are updated apart. It is not signed
//! and proves nothing by itself: the computer with the network may be broken into,
//! so the other takes from it only what is wished, and checks the rest against what
//! it signed before (spec/offline.md).

use crate::{Fault, body};
use alloc::vec::Vec;
use n333_msg::Item;
use n333_wire::{Identity, Inception, decode, encode};
use serde::{Deserialize, Serialize};

/// The first bytes of a request.
pub const MAGIC: &[u8] = b"333ASK";
/// The version this build makes and reads.
const VERSION: u8 = 1;
/// The longest request read: a name's documents and the records that made it what
/// it is, 60 to 150 kB each.
pub const MOST: usize = 4 * 1024 * 1024;

/// What is wished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// To sign for this name on the other computer from now on, with a new key: the
    /// one here may have leaked.
    Bring,
    /// More prayers.
    Prayers,
    /// A new key.
    Key,
    /// A new name, starting with at least so many threes (0: any).
    Move(u8),
    /// The end of the name.
    End,
}

/// A request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// Its number: made once, so the answer says which one it answers.
    pub id: [u8; 16],
    /// What is wished, and the threes of a new name.
    wish: (u8, u8),
    /// When it was made (Unix seconds), by the clock of the computer with a network.
    pub made: u64,
    /// The network: its epoch length and its genesis.
    pub net: u32,
    /// See [`Self::net`].
    pub genesis: Identity,
    /// The name's document first, then those of its owner's other nodes, each with
    /// the generation its key is at as far as the asking node knows.
    documents: Vec<(Vec<u8>, u8)>,
    /// The records that led there.
    pub records: Vec<Item>,
}

impl Ask {
    /// A request of `wish` for `documents`.
    #[must_use]
    pub fn new(id: [u8; 16], wish: Wish, made: u64, (net, genesis): (u32, Identity), documents: &[(Inception, u8)], records: Vec<Item>) -> Self {
        let wish = match wish {
            Wish::Bring => (1, 0),
            Wish::Prayers => (2, 0),
            Wish::Key => (3, 0),
            Wish::Move(threes) => (4, threes),
            Wish::End => (5, 0),
        };
        Self { id, wish, made, net, genesis, documents: documents.iter().map(|(d, g)| (d.to_bytes().to_vec(), *g)).collect(), records }
    }

    /// What is wished; `None` for a wish this build does not know.
    #[must_use]
    pub const fn wish(&self) -> Option<Wish> {
        Some(match self.wish {
            (1, _) => Wish::Bring,
            (2, _) => Wish::Prayers,
            (3, _) => Wish::Key,
            (4, threes) => Wish::Move(threes),
            (5, _) => Wish::End,
            _ => return None,
        })
    }

    /// The documents and their generations; empty when one does not read.
    #[must_use]
    pub fn documents(&self) -> Vec<(Inception, u8)> {
        self.documents.iter().map(|(d, g)| Some((Inception::from_bytes(d)?, *g))).collect::<Option<_>>().unwrap_or_default()
    }

    /// The name it is about.
    #[must_use]
    pub fn name(&self) -> Option<Identity> {
        self.documents().first().map(|(d, _)| d.identity())
    }

    /// The file's bytes.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        [MAGIC, &[VERSION], &encode(self)].concat()
    }

    /// Reads a request.
    ///
    /// # Errors
    /// Why `bytes` are none.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Fault> {
        let ask: Self = decode(body(bytes, MAGIC, VERSION)?).map_err(|_| Fault::Broken)?;
        if ask.name().is_none() || bytes.len() > MOST {
            return Err(Fault::Broken);
        }
        // One from a newer 333 may wish what this one cannot sign.
        ask.wish().map(|_| ask).ok_or(Fault::Newer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_crypto::{Backup, Suite};
    use n333_engine::Local;

    #[test]
    fn a_request_reads_back_and_a_damaged_or_newer_one_says_so() {
        let (local, _) = Local::create_from(&Backup::from_bytes([7; 32]), 9, 4, Suite::One).unwrap();
        let ask =
            Ask::new([1; 16], Wish::Move(5), 77, (64, Identity([3; 32])), &[(local.inception, 2)], alloc::vec![Item { kind: 5, bytes: alloc::vec![9; 40] }]);
        let bytes = ask.to_bytes();
        let back = Ask::from_bytes(&bytes).unwrap();
        assert_eq!((back.wish(), back.name(), back.documents()), (Some(Wish::Move(5)), Some(local.id), alloc::vec![(local.inception, 2)]));
        assert_eq!(back, ask);
        assert_eq!(Ask::from_bytes(b"hello"), Err(Fault::Other));
        assert_eq!(Ask::from_bytes(&bytes[..bytes.len() - 9]), Err(Fault::Broken));
        let mut newer = bytes.clone();
        newer[MAGIC.len()] = 2;
        assert_eq!(Ask::from_bytes(&newer), Err(Fault::Newer));
        let unknown = Ask { wish: (9, 0), ..ask };
        assert_eq!(Ask::from_bytes(&unknown.to_bytes()), Err(Fault::Newer));
    }
}
