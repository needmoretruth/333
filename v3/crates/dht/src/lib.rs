//! Finding the one 333 network and staying on it, without one entry point.
//!
//! Three layers are kept apart here, as everywhere in 333:
//!
//! - What the protocol makes impossible: a routing id is the hash of the node's
//!   masked IP address and a number 0 to 7 ([`route`]), computed by whoever dials
//!   or is dialled, never taken from a claim; so grinding identities does not move a
//!   node in the DHT, and one IP group holds a bounded share of it.
//! - What the program does by default: lookups go over several disjoint paths whose
//!   starts come from different IP groups, and the results of all paths are joined
//!   ([`lookup`]); neighbours and first contacts are ranked by a secret only this
//!   node holds, drawn from the operating system ([`rank`]); no entry source fills
//!   more than a third of the first contacts ([`quota`]).
//! - What the user chooses: how many neighbours and which (pinned identities come
//!   first), and which entry sources run. Nothing here overrides that.
//!
//! [`krpc`] speaks just enough of the BitTorrent mainline DHT (BEP 5) to meet other
//! 333 nodes under one info-hash. No signed allow-list, helper server or randomness
//! shared between nodes decides anything.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

pub mod bencode;
pub mod krpc;
pub mod lookup;
pub mod mainline;
pub mod quota;
pub mod rank;
pub mod route;
pub mod table;

pub use lookup::Lookup;
pub use quota::{Candidate, PER_SOURCE, SLOTS, choose};
pub use rank::{Rank, rank};
pub use route::{RouteId, distance, group, r_of, route_id, socket};
pub use table::{Contact, K, Table};
