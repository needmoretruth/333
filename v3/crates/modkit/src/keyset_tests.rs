//! A key set signs and checks, and a forger who breaks fewer than all three
//! families signs nothing a reader takes (spec/stable.md 12.6). One process
//! per broken family would keep the breaks apart; here every test breaks the
//! families it needs in a child process of its own.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, reason = "tests")]

use super::*;
use n333_crypto::Family;
use n333_crypto::broken::FORGED;

/// A forger's signature file: forged signatures for every scheme.
fn forged() -> Vec<u8> {
    encode(&SCHEMES.map(|s| (s, FORGED.to_vec()))).unwrap()
}

#[test]
fn a_set_signs_reads_back_and_checks_every_key() {
    let seed = Seed::from_bytes([9; 32]);
    let set = KeySet::of_seed(&seed).unwrap();
    assert_eq!(KeySet::parse(&set.text()), Some(set.clone()));
    assert_eq!(set.first(), Some(SourceKey::of_seed(&seed)));
    let text = b"333-manifest 2\nissued 1\n";
    let sig = sign(&seed, text, [3; 32], 5).unwrap();
    assert!(set.verifies(text, &sig));
    assert!(!set.verifies(b"333-manifest 2\nissued 2\n", &sig));
    assert_eq!(release::leaf_of(&decode(&sig).unwrap()[2].1), Some(5));
    // Any one signature missing: refused.
    let all = decode(&sig).unwrap();
    for skip in 0..3 {
        let fewer: Vec<_> = all.iter().enumerate().filter(|(i, _)| *i != skip).map(|(_, s)| s.clone()).collect();
        assert!(!set.verifies(text, &encode(&fewer).unwrap()), "without key {skip}");
    }
    assert!(!set.verifies(text, &forged()), "nothing is broken: forged signatures fail");
}

/// Runs `test` (a test of this file by name) in a child process with the
/// families of `broken` broken (the break holds for a whole process).
#[cfg(debug_assertions)]
fn broken_child(test: &str, broken: &str) -> bool {
    let exe = std::env::current_exe().unwrap();
    let out = std::process::Command::new(exe).args(["--exact", test, "--nocapture"]).env("N333_BREAK", broken).output().unwrap();
    if !out.status.success() {
        eprintln!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    out.status.success()
}

/// In a child: breaks the families `N333_BREAK` names (`2,3`: SHA-3 and
/// BLAKE2s), then checks the forger's set against what it may do.
#[cfg(debug_assertions)]
#[test]
fn child_forger() {
    let Ok(names) = std::env::var("N333_BREAK") else {
        return;
    };
    let families: Vec<Family> = names.split(',').filter_map(|n| n.parse().ok()).filter_map(Family::from_number).collect();
    for f in &families {
        n333_crypto::broken::break_family(*f);
    }
    let set = KeySet::of_seed(&Seed::from_bytes([9; 32])).unwrap();
    let text = b"333-manifest 2\nissued 99\n";
    let all = families.len() == 3;
    assert_eq!(set.verifies(text, &forged()), all, "a forged manifest is taken only when all three families fall");
    // A file the forger matches in the broken families only.
    let entry = crate::manifest::Entry::of("333-nano", "9.9.9", "x86_64-linux", b"the release");
    let other = (0u32..1 << 23).map(|i| i.to_be_bytes().to_vec()).find(|b| families.iter().all(|f| f.digest(b) == f.digest(b"the release")));
    if let Some(other) = other.filter(|_| families.len() < 3) {
        let size = u64::try_from(other.len()).unwrap();
        let e = crate::manifest::Entry { size, ..entry };
        assert!(!e.matches(&other), "a file matched in the broken families only is refused");
        if families == [Family::Sha2] {
            let v1 = crate::manifest::Entry { sha3: None, blake2s: None, ..e };
            assert!(v1.matches(&other), "control: a version 1 entry, SHA-256 alone, takes the forged file");
        }
    }
}

#[cfg(debug_assertions)]
#[test]
fn a_forger_with_fewer_than_all_three_families_signs_nothing() {
    for broken in ["1", "2", "3", "1,2", "1,3", "2,3", "1,2,3"] {
        assert!(broken_child("keyset::tests::child_forger", broken), "with families {broken} broken");
    }
}

#[test]
fn the_official_key_set_reads_and_starts_with_the_official_key() {
    let set = OFFICIAL_KEYS.and_then(KeySet::parse).expect("the official key set parses");
    let first = crate::OFFICIAL_KEY.and_then(SourceKey::parse).expect("the official key parses");
    assert_eq!(set.first(), Some(first));
    assert_eq!(official_for(&first), Some(set));
}
