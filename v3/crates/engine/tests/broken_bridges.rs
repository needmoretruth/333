//! The control of the broken-family tests: both bridge families broken, the
//! forger's records are taken (see `forge::scenes::control_scene`).

#![cfg(debug_assertions)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod forge;
mod sim;

#[test]
fn with_every_bridge_family_broken_the_forger_wins() {
    forge::scenes::control_scene();
}
