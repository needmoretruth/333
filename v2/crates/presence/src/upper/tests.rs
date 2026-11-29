//! Proving and verifying, and the stored form.

use super::*;
use crate::{batch_seed, proof_len};

fn small_tree(seed: &Seed) -> UpperTree {
    UpperTree::build(seed, 6).unwrap()
}

#[test]
fn a_proof_leads_to_the_root_for_its_own_index_only() {
    let seed = Seed::from_bytes([5; 32]);
    let tree = small_tree(&seed);
    for index in [0u32, 1, 15, 16, 17, 63] {
        let proof = prove(&seed, index, &tree).unwrap();
        assert!(proof.proves(&tree.root(), 6, index), "index {index}");
        assert!(!proof.proves(&tree.root(), 6, index ^ 1));
        assert!(!proof.proves(&tree.root(), 7, index));
    }
}

#[test]
fn every_tampering_breaks_the_proof() {
    let seed = Seed::from_bytes([6; 32]);
    let tree = small_tree(&seed);
    let proof = prove(&seed, 21, &tree).unwrap();
    let root = tree.root();
    let mut bad = proof.clone();
    bad.leaf[0] ^= 1;
    assert!(!bad.proves(&root, 6, 21));
    for level in 0..6 {
        let mut bad = proof.clone();
        bad.path[level][31] ^= 1;
        assert!(!bad.proves(&root, 6, 21), "level {level}");
    }
    // Another identity's leaf for the same epoch does not prove this one.
    let mut stolen = proof.clone();
    stolen.leaf = crate::leaf(&Seed::from_bytes([7; 32]), 21);
    assert!(!stolen.proves(&root, 6, 21));
}

#[test]
fn split_does_not_change_the_proof() {
    let seed = Seed::from_bytes([8; 32]);
    let a = UpperTree::from_split_nodes(8, 2, crate::split_nodes(&seed, 2, 0..64)).unwrap();
    let b = UpperTree::from_split_nodes(8, 5, crate::split_nodes(&seed, 5, 0..8)).unwrap();
    assert_eq!(a.root(), b.root());
    for index in [0u32, 9, 63, 255] {
        assert_eq!(prove(&seed, index, &a), prove(&seed, index, &b));
    }
}

#[test]
fn stored_form_round_trips() {
    let seed = Seed::from_bytes([9; 32]);
    let tree = small_tree(&seed);
    let back = UpperTree::from_bytes(&tree.to_bytes()).unwrap();
    assert_eq!(back.root(), tree.root());
    assert!(UpperTree::from_bytes(&tree.to_bytes()[1..]).is_none());
}

#[test]
fn encoding_round_trips_and_has_the_frozen_length() {
    let seed = Seed::from_bytes([10; 32]);
    let tree = small_tree(&seed);
    let proof = prove(&seed, 33, &tree).unwrap();
    let bytes = proof.to_bytes();
    assert_eq!(bytes.len(), proof_len(6));
    assert_eq!(proof_len(20), 676);
    assert_eq!(Proof::from_bytes(&bytes), Some(proof));
    assert_eq!(Proof::from_bytes(&bytes[..bytes.len() - 1]), None);
    assert_eq!(Proof::from_bytes(&bytes[..proof_len(3)]), None, "below the smallest height");
}

#[test]
fn out_of_range_indices_and_heights_are_refused() {
    let seed = Seed::from_bytes([11; 32]);
    let tree = small_tree(&seed);
    assert!(prove(&seed, 64, &tree).is_none());
    assert!(UpperTree::build(&seed, 3).is_none());
    assert!(UpperTree::build(&seed, 25).is_none());
}

/// Batches are independent trees: the same index in the next batch is another leaf.
#[test]
fn batches_are_fresh_trees() {
    let seed = Seed::from_bytes([12; 32]);
    let (b0, b1) = (batch_seed(&seed, 0), batch_seed(&seed, 1));
    let (t0, t1) = (small_tree(&b0), small_tree(&b1));
    assert_ne!(t0.root(), t1.root());
    let p = prove(&b1, 5, &t1).unwrap();
    assert!(p.proves(&t1.root(), 6, 5));
    assert!(!p.proves(&t0.root(), 6, 5));
}

/// A known answer for the leaf and node functions, so that a change to the frozen
/// encoding is caught here rather than on the network.
#[test]
fn known_answers() {
    let seed = Seed::from_bytes([0; 32]);
    let l0 = crate::leaf(&seed, 0);
    let l1 = crate::leaf(&seed, 1);
    let n = crate::parent(1, 0, &l0, &l1);
    let hex = |b: &[u8]| b.iter().map(|x| alloc::format!("{x:02x}")).collect::<alloc::string::String>();
    assert_eq!(hex(&l0), KNOWN_LEAF_0);
    assert_eq!(hex(&n), KNOWN_NODE_1_0);
}

const KNOWN_LEAF_0: &str = "7f7652b6989daf0ff0568b09f32857186d5c2a4e151be2f0b6a5ea8551a8ef6f";
const KNOWN_NODE_1_0: &str = "23b0b93a8f63a006e44f383712208105c1428ef0af1c94f0da7b38ba20c885dd";
