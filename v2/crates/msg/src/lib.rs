//! What 333 v2 nodes say to each other: the bodies of frames and of records.
//!
//! Records are what the network remembers (enrollments, witnesses, testimonies, addresses, batches,
//! live proofs). Each is self-verifying: a signed record names its signer, and the
//! signer's key comes from an identity document whose hash is the signer; an
//! unsigned live proof verifies against the identity's presence root. So any node,
//! or an archive, can keep and check every record without trusting the node that
//! handed it over.
//!
//! Every record carries the number of the rule it was made under. A reader that
//! does not know the number cannot count the record; it does not call it false.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod item;
mod records;
mod seen;
mod session;

pub use item::{Item, item_id};
pub use records::{Address, Batch, Enrollment, LiveProof, Opened, Testimony, Witness, open_signed, seal};
pub use seen::{seen_leaf, seen_path, seen_proves, seen_root};
pub use session::{Ask, Bye, Difference, Hello, Items, JoinAnswer, JoinRequest, Presence, Refusal, Symbol, Symbols, VERSION};
