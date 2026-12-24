//! What two nodes that carry say to each other (spec/messages.md 7): the body of
//! every Carry frame.

use crate::{Class, ItemId, VERSION};
use alloc::vec::Vec;
use n333_wire::{Identity, decode, encode};
use serde::{Deserialize, Serialize};

/// The most items one `News` lists (FROZEN v1).
pub const NEWS_MAX: usize = 1000;
/// The most ids one `Want` asks for (FROZEN v1).
pub const WANT_MAX: usize = 64;

/// The most names one `Near` tells, and one connection (FROZEN v1).
pub const NEAR_MAX: usize = 16;

/// One item a node holds, as its list says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct New {
    /// Its id.
    pub id: ItemId,
    /// Its class's number.
    pub class: u8,
    /// Its bytes.
    pub size: u32,
    /// Its work.
    pub work: u8,
}

/// One frame (FROZEN order).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Say {
    /// The first from each side.
    Open {
        /// The name of its list.
        store: [u8; 16],
        /// How many bits of the ring it carries by.
        bits: u8,
        /// The part it carries.
        place: u32,
        /// The least work it keeps now.
        floor: u8,
    },
    /// Tell me your list from here.
    After {
        /// The list meant.
        store: [u8; 16],
        /// The last number read of it.
        seq: u64,
    },
    /// What I hold, up to number `seq` of my list; with `seq` 0, the end of what
    /// answers an `Ask`.
    News {
        /// The last number told.
        seq: u64,
        /// The items.
        items: Vec<New>,
    },
    /// Send me these.
    Want {
        /// Their ids.
        ids: Vec<ItemId>,
    },
    /// One item.
    Item {
        /// Its class's number.
        class: u8,
        /// The item.
        bytes: Vec<u8>,
    },
    /// Carry this for me, or for whoever handed it to me.
    Hand {
        /// Its class's number.
        class: u8,
        /// The item.
        bytes: Vec<u8>,
    },
    /// The answer to `Hand`; and to a `Want` of what is not here any more.
    Took {
        /// The item's id.
        id: ItemId,
        /// Whether it is held.
        kept: bool,
    },
    /// The card and keys of a name, please.
    Ask {
        /// The name.
        name: Identity,
    },
    /// Nothing; the connection is alive.
    Ping,
    /// Nodes that carry, which I reached myself: said by the node that was dialled.
    Near {
        /// Their names.
        names: Vec<Identity>,
    },
    /// Where is this one of those you told me?
    Where {
        /// Its name.
        name: Identity,
    },
    /// The answer to `Where`.
    Here {
        /// Its name.
        name: Identity,
        /// Its newest address record as its node signed it; nothing when not held.
        record: Vec<u8>,
    },
}

impl Say {
    /// The body of its frame: a version byte, then the postcard of the value.
    #[must_use]
    pub fn body(&self) -> Vec<u8> {
        encode(&(VERSION, self))
    }

    /// Reads a frame's body.
    #[must_use]
    pub fn read(body: &[u8]) -> Option<Self> {
        let (version, say): (u8, Self) = decode(body).ok()?;
        let in_bounds = match &say {
            Self::News { items, .. } => items.len() <= NEWS_MAX && items.iter().all(|i| Class::of(i.class).is_some()),
            Self::Want { ids } => ids.len() <= WANT_MAX,
            Self::Near { names } => names.len() <= NEAR_MAX,
            _ => true,
        };
        (version == VERSION && in_bounds).then_some(say)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_come_back_and_bounds_hold() {
        let says = [
            Say::Open { store: [1; 16], bits: 0, place: 0, floor: 3 },
            Say::After { store: [1; 16], seq: 9 },
            Say::News { seq: 4, items: alloc::vec![New { id: [2; 16], class: 2, size: 2048, work: 8 }] },
            Say::Want { ids: alloc::vec![[2; 16]] },
            Say::Item { class: 2, bytes: alloc::vec![1, 2] },
            Say::Hand { class: 2, bytes: alloc::vec![1] },
            Say::Took { id: [2; 16], kept: true },
            Say::Ask { name: Identity([3; 32]) },
            Say::Ping,
            Say::Near { names: alloc::vec![Identity([3; 32])] },
            Say::Where { name: Identity([3; 32]) },
            Say::Here { name: Identity([3; 32]), record: alloc::vec![1, 2] },
        ];
        for (n, s) in says.iter().enumerate() {
            let body = s.body();
            assert_eq!((body[0], usize::from(body[1])), (1, n), "the order is the wire's");
            assert_eq!(Say::read(&body).as_ref(), Some(s));
        }
        assert_eq!(Say::read(&Say::Want { ids: alloc::vec![[0; 16]; WANT_MAX + 1] }.body()), None);
        assert_eq!(Say::read(&Say::Near { names: alloc::vec![Identity([3; 32]); NEAR_MAX + 1] }.body()), None);
        assert_eq!(Say::read(&[2, 8]), None, "another version");
    }
}
