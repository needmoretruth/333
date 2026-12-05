//! The built-in lists of 333 v2 tags and their text forms (spec/stable.md 11).
//!
//! A tag names a place and a word by their ids in two lists kept as data in
//! `spec/lists/`, not in code: `places.txt` (countries, bodies, letters and
//! more) and `words.txt` (the messages). A list grows by versions: a new version
//! only adds lines, so an id keeps its meaning forever and a reader with an
//! older list still reads every tag (an id it lacks shows as `#id`). Each
//! version has a frozen digest ([`PLACES_DIGESTS`], [`WORDS_DIGESTS`]), so
//! every implementation can tell it reads the same lists.
//!
//! The text forms are what a user types and reads: `CN 3`, `China3`, `중국 3`,
//! `7` or `Earth` for an affiliation, `TRUTH` or `진실` for a message.

#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]

extern crate alloc;

mod list;
mod text;

pub use list::{Entry, List, PLACES_DIGESTS, WORDS_DIGESTS, places, words};
pub use text::{Bad, Lang, affiliation_code, affiliation_name, parse_affiliation, parse_word, tag_of, word_code, word_name};
