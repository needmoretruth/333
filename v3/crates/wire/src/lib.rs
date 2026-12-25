//! The bytes of 333 v3 that are not a message body: identities, the identity
//! document, frames, kind numbers, capability flags and the decoding rules.
//!
//! FROZEN as a whole after 3.3.3. Two choices carry the rest:
//!
//! - A frame names its kind with a number, and a signed frame carries its body's
//!   length, its scheme number and then the signature. A node that does not know a
//!   kind, a scheme or a capability skips it without dropping the connection
//!   (Nostr NIP-01 grew this way), which is what lets parts be replaced while the
//!   network runs (design section 10.2).
//! - Decoding refuses trailing bytes (D-45): one message has one encoding.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod backup;
mod bech32;
mod caps;
mod codec;
mod frame;
pub mod hex;
mod identity;
mod inception;
mod kind;

pub use backup::{BACKUP_HRP, BackupFault, backup_fault, backup_grouped, backup_text, parse_backup};
pub use caps::{
    CAP_BRIDGE, CAP_BUNDLE, CAP_CARRY, CAP_DOOR, CAP_HISTORY, CAP_RANGE, CAP_RECENT, CAP_RECONCILE, CAP_RENAME, CAP_SHOW, CAP_SNAPSHOT, CAP_TAGS, Caps, grease,
    is_grease,
};
pub use codec::{DecodeError, decode, encode};
pub use frame::{Frame, LENGTH_LEN, MAX_FRAME, Signed, frame_length, signed_scheme};
pub use identity::{FAITHFUL_BYTE, Identity, MARK_STEP, NAME_START, NameFault, PIN_LEN, Prefix, REFERENCE_LEN, TEXT_LEN, name_short, name_start, typed_pin};
pub use inception::{After, Encoded, INCEPTION_LEN, INCEPTION_V2_LEN, INCEPTION_V3_LEN, Inception, LeafAt};
pub use kind::Kind;
