//! The paths that decide who owns an identity, with Blake2s broken by a forger
//! (spec/stable.md 12.6): see `forge::scenes`. One family a process: the
//! break holds for the whole test binary.

#![cfg(debug_assertions)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod forge;
mod sim;

use n333_crypto::Family;

const BROKEN: Family = Family::Blake2s;

#[test]
fn a_forged_crossing_loses_on_running_and_late_nodes() {
    forge::scenes::crossing_scene(BROKEN);
}

#[test]
fn a_forged_recovery_loses_before_and_after_the_switch() {
    forge::scenes::recovery_scene(BROKEN);
}

#[test]
fn a_forged_name_is_another_name() {
    forge::scenes::name_scene(BROKEN);
}

#[test]
fn a_document_under_the_network_name_gains_nothing() {
    forge::scenes::network_name_scene(BROKEN);
}
