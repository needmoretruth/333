//! What 333 v2 nodes say to each other: the bodies of frames and of records.
//!
//! Records are what the network remembers (addresses with the identity document
//! inside, batches, rotations and retirements, and proofs that an identity signed
//! two contradicting records).
//! Each is self-verifying: a signed record carries or names its signer's identity
//! document, whose hash is the signer, and is signed over a domain bound to the
//! genesis identity, so it checks on its own network only. So any node, or an
//! archive, can keep and check every record without trusting the node that sent it.
//!
//! Leaves are not records: they are pushed and pulled each epoch, and each receiver
//! counts them by its own clock.
//!
//! Every record carries the number of the rule it was made under. A reader that
//! does not know the number does not take the record; it does not call it false.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod collision;
mod crossing;
mod duplicity;
mod entry;
mod file;
mod forgery;
mod item;
mod recent;
mod records;
mod recovery;
mod rotation;
mod session;
mod tag;

pub use collision::{COLLISION_SIDE, Collision};
pub use crossing::{Bridge, Crossing, PROOFS, Proof, in_order, listed, proof_view, proofs, proofs_of, seal_proofs};
pub use duplicity::{Duplicity, Equivocation};
pub use entry::{BEACON_MAGIC, Beacon, Find, Found, MEET_MAX, Meet, Met, Peer, Punch};
pub use file::{FILE_HASH, is_the_file};
pub use forgery::Forgery;
pub use item::{Item, item_id};
pub use recent::{
    History, Observed, PART_BYTES, Part, Prove, RECENT_PAGE, REFUSED_NO_FILE, REFUSED_NO_IDENTITY, REFUSED_NO_WINDOW, REFUSED_NODE, REFUSED_OFF, REFUSED_PEER,
    REFUSED_SOURCE, Recent, SERVED, Seen, Take, WINDOW, epochs_of, prove_body, runs, window_end,
};
pub use records::{Address, Batch, Offer, Opened, Where, bound, open_canonical, open_signed, seal};
pub use recovery::{Claim, Moved, Recovery};
pub use rotation::{Head, Rotation, rotation_rank};
pub use session::{Age, Ages, Answer, Ask, Bye, Difference, File, Hello, Items, Leaf, Leaves, Pull, Range, Show, Symbol, Symbols, VERSION};
pub use tag::{MAC_LEN, MAX_CANDIDATES, MAX_NUMBER, Said, Tag, Tagged, Tags, Told, checks, say, tag_mac};
