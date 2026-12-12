//! The archive's record when one hash family is broken (spec/stable.md 12.6,
//! spec/archive.md 3 and 5): whoever breaks SHA-2, SHA-3 or BLAKE2s cannot put
//! another column under a head, another file under a manifest, or a signature
//! in a retired scheme on a snapshot; a running archive and one first started
//! after the switch take only the genuine record. A break holds for a whole
//! process, so each family is broken in a child process of this test binary.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic, reason = "tests")]

use crate::seal::{Signer, column_hash};
use crate::snapshot::{DirSource, FileHash, Keys, MANIFEST, import, signed_by, write_manifest};
use crate::store::{Archive, Fetched, Mode};
use n333_crypto::broken::{FORGED, break_family};
use n333_crypto::{Family, Seed, Suite, domain, hash_parts};
use n333_engine::Local;
use n333_msg::{Seen, runs};
use n333_wire::{Identity, Signed, decode, encode};
use std::path::PathBuf;

const GENESIS: Identity = Identity([7; 32]);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("n333-archive-broken-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The archiving identity before the switch (suite 1) and after it crossed
/// (suite 2): one name, two keys.
fn archiver() -> (Signer, Signer) {
    let seed = Seed::from_bytes([200; 32]);
    let before = Local::create(seed.clone(), 0, 5).unwrap().0;
    let after = Local::open_in(seed, before.inception, Suite::Two, None);
    (Signer(before), Signer(after))
}

/// One node's answer at `closed`: four identities present at every epoch,
/// with their documents and newest values.
fn answer(closed: u64) -> Fetched {
    let seen = (0..4u8)
        .map(|i| {
            let (l, marks) = Local::create(Seed::from_bytes([i + 1; 32]), 0, 9).unwrap();
            Seen {
                identity: l.id,
                first_seen: 0,
                since: 1,
                rule: 1,
                present: runs(|e| e >= 1, closed),
                value: Some((closed, l.value(closed, &marks).unwrap())),
                document: Some(l.inception.to_bytes().to_vec()),
                proof: None,
            }
        })
        .collect();
    Fetched { closed, ran: runs(|_| true, closed), seen }
}

/// A snapshot sealed before the switch by `before` and signed on after it by
/// `after`, in a directory of its own.
fn genuine(name: &str, before: &Signer, after: &Signer) -> PathBuf {
    let mut a = Archive::new(Mode::Full, 20, GENESIS, 0);
    a.merge(&Identity([9; 32]), &answer(9));
    a.seal(9, before);
    assert!(a.sign_newest(after), "the crossed key signs the newest head");
    assert!(!a.sign_newest(after), "once");
    let dir = scratch(name);
    a.save(&dir).unwrap();
    write_manifest(&dir, &a, after).unwrap();
    dir
}

/// The scene, run in a child with `broken` broken.
fn scene(broken: Family) {
    break_family(broken);
    let (before, after) = archiver();
    let node_now: Keys = Keys::from([(after.0.id, after.public())]);
    let node_before: Keys = Keys::from([(before.0.id, before.public())]);
    let from = genuine("genuine", &before, &after);
    // A late archive takes the genuine record, signed with the crossed key.
    let (a, _) = import(&DirSource(from.clone()), &scratch("late"), Some(&after.0.id), &node_now).unwrap();
    assert!(signed_by(&a.genesis, &a.heads, &a.signers, &a.sigs, &node_now).contains(&after.0.id));
    // The heads signed in suite 1 say nothing once the key turned.
    let old = Keys::from([(before.0.id, (after.public().0, before.public().1))]);
    assert!(signed_by(&a.genesis, &a.heads, &a.signers, &a.sigs, &old).is_empty());

    // 1. Another column under a head: the broken family's half is matched,
    // the other half is not, so the chain does not follow.
    let (epoch, ids) = (5u64, 32u32);
    let map = |n: u32| n.to_be_bytes().to_vec();
    let hash = |f: Family, m: &[u8]| f.hash_parts(domain::ARCHIVE_COLUMN, &[&epoch.to_be_bytes(), &ids.to_be_bytes(), m]);
    let genuine_map = map(0x0f0f_0f0f);
    let other = (0..1u32 << 23).map(map).find(|m| *m != genuine_map && hash(broken, m) == hash(broken, &genuine_map));
    let other = other.expect("the broken family is matched");
    let both = |m: &[u8]| Family::both(domain::ARCHIVE_COLUMN, &[&epoch.to_be_bytes(), &ids.to_be_bytes(), m]);
    assert_ne!(both(&other), both(&genuine_map), "the column hashes in both bridge families: no other bits under it");
    if broken == Family::Sha2 {
        let one = |m: &[u8]| hash_parts(domain::ARCHIVE_COLUMN, &[&epoch.to_be_bytes(), &ids.to_be_bytes(), m]);
        assert_eq!(one(&other), one(&genuine_map), "control: the chain before 0.12 (SHA-256) takes the other bits");
    }
    let _ = column_hash;

    // 2. Another file under the manifest: its digest in the broken family is
    // matched, the other two are not.
    let file = b"values of the genuine archive".to_vec();
    let forged_file = (0..1u32 << 23).map(|i| i.to_be_bytes().to_vec()).find(|b| broken.digest(b) == broken.digest(&file)).unwrap();
    let entry = FileHash::of("values.zst".into(), &file);
    let size = forged_file.len() as u64;
    assert!(!FileHash { bytes: size, ..entry.clone() }.matches(&forged_file), "three digests: the other file is refused");
    if broken == Family::Sha2 {
        assert_eq!(n333_crypto::Family::Sha2.digest(&forged_file), entry.sha256, "control: SHA-256 alone takes it");
    }

    // 3. A manifest the forger signs in a broken family's scheme.
    let bytes = std::fs::read(from.join(MANIFEST)).unwrap();
    let s: Signed = decode(&bytes).unwrap();
    for scheme in [1u8, 2] {
        let forged = encode(&Signed { body: s.body.clone(), scheme, signature: FORGED.to_vec() });
        let dir = scratch(&format!("forged-{scheme}"));
        for e in std::fs::read_dir(&from).unwrap().flatten() {
            std::fs::copy(e.path(), dir.join(e.file_name())).unwrap();
        }
        std::fs::write(dir.join(MANIFEST), &forged).unwrap();
        let after_switch = import(&DirSource(dir.clone()), &scratch(&format!("late-{scheme}")), None, &node_now);
        // Suite 2 is the scheme the network crossed to: its signatures stand
        // while SHA-3 does (the one assumption: the switch picks a suite whose
        // family stands). Every other forgery is refused.
        let suite_two_broken = scheme == 2 && broken == Family::Sha3;
        assert_eq!(after_switch.is_ok(), suite_two_broken, "scheme {scheme} with {broken:?} broken, after the switch");
        if scheme == 1 {
            let before_switch = import(&DirSource(dir), &scratch("early-1"), None, &node_before);
            assert_eq!(before_switch.is_ok(), broken == Family::Sha2, "control: before the switch a SHA-2 break forges the manifest");
        }
    }
}

/// Runs the scene for `family` (a number) in a child process.
#[test]
fn child_scene() {
    let Some(f) = std::env::var("N333_BREAK").ok().and_then(|n| n.parse().ok()).and_then(Family::from_number) else {
        return;
    };
    scene(f);
}

#[test]
fn the_genuine_record_wins_with_any_one_family_broken() {
    let exe = std::env::current_exe().unwrap();
    for f in ["1", "2", "3"] {
        let out = std::process::Command::new(&exe).args(["--exact", "broken_tests::child_scene", "--nocapture"]).env("N333_BREAK", f).output().unwrap();
        assert!(out.status.success(), "family {f} broken:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}
