//! A node first started after every old family fell is not misled about the
//! past (spec/stable.md 12.6): see `forge::scenes::after_the_fall_scene`.

#![cfg(debug_assertions)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod forge;
mod sim;

#[test]
fn a_node_started_after_the_fall_sees_a_forged_past_as_another_name() {
    forge::scenes::after_the_fall_scene();
}
