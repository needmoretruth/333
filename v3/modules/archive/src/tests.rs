//! The archive end to end without a network: answers of serving nodes in,
//! sealed chain and files out, snapshots taken and refused, the upload policy.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

use crate::format::{HalfFile, Summary, get, half_file};
use crate::s3::Store;
use crate::seal::Signer;
use crate::snapshot::{DirSource, Keys, MANIFEST, import, open_manifest, signed_by, write_manifest};
use crate::store::{Archive, Fetched, Mode, WINDOW};
use crate::take::{hold, publish};
use crate::upload::{EVERY, LIMIT, LOOK_BACK, Outcome, RETRIES, key_of, newest_at, upload};
use n333_crypto::Seed;
use n333_engine::Local;
use n333_msg::{Seen, runs};
use n333_wire::Identity;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// Identities made at epoch 0 with batches of 512 epochs, and their checkpoints.
fn people(n: u8) -> Vec<(Local, Vec<u8>)> {
    (0..n).map(|i| Local::create(Seed::from_bytes([i + 1; 32]), 0, 9).unwrap()).collect()
}

/// One node's answer at `closed`: everyone watched from epoch 1, present where
/// `on` says, with its newest value and document.
fn answer(people: &[(Local, Vec<u8>)], closed: u64, on: impl Fn(usize, u64) -> bool) -> Fetched {
    let seen = people
        .iter()
        .enumerate()
        .map(|(i, (l, marks))| Seen {
            identity: l.id,
            first_seen: 0,
            since: 1,
            rule: 1,
            present: runs(|e| e >= 1 && on(i, e), closed),
            value: Some((closed, l.value(closed, marks).unwrap())),
            document: Some(l.inception.to_bytes().to_vec()),
            proof: None,
        })
        .collect();
    Fetched { closed, ran: runs(|_| true, closed), seen }
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("n333-archive-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The keys a node beside the archive knows for `signers`.
fn keys(signers: &[&Signer]) -> Keys {
    signers.iter().map(|s| (s.0.id, s.public())).collect()
}

fn signer() -> Signer {
    Signer(Local::create(Seed::from_bytes([200; 32]), 0, 5).unwrap().0)
}

const GENESIS: Identity = Identity([9; 32]);

#[test]
fn nodes_that_agree_share_a_view_and_one_that_differs_gets_its_own() {
    let p = people(3);
    let mut a = Archive::new(Mode::Half, 20, GENESIS, 1_000);
    let honest = |i: usize, e: u64| i != 2 || e.is_multiple_of(2);
    a.merge(&Identity([1; 32]), &answer(&p, 40, honest));
    a.merge(&Identity([2; 32]), &answer(&p, 40, honest));
    a.merge(&Identity([3; 32]), &answer(&p, 40, |i, e| honest(i, e) && !(i == 0 && e == 7)));
    let rows = &a.windows[&0];
    assert_eq!(rows[&0].len(), 2, "the node that missed epoch 7 is written down apart");
    assert_eq!(rows[&0][0].sources, vec![0, 1]);
    assert_eq!(rows[&1].len(), 1);
    assert_eq!(rows[&1][0].sources, vec![0, 1, 2]);
    assert!(a.values.iter().all(Option::is_some), "every value reached its anchor");
    let half: HalfFile = half_file(0, rows);
    assert!(matches!(half.rows[1].views[0].on, Summary::Runs(_)), "always on: as it is");
    assert_eq!(half.rows[2].views[0].on, Summary::Count(20), "on and off every epoch: only the count");
}

#[test]
fn a_value_that_does_not_reach_the_anchor_is_refused() {
    let p = people(1);
    let mut f = answer(&p, 30, |_, _| true);
    f.seen[0].value = Some((30, [7; 32]));
    let mut a = Archive::new(Mode::Full, 20, GENESIS, 0);
    a.merge(&Identity([1; 32]), &f);
    assert_eq!((a.values[0], a.bad_values), (None, 1));
}

#[test]
fn sealing_chains_heads_signs_every_fourth_and_closes_windows() {
    let p = people(4);
    let s = signer();
    let mut a = Archive::new(Mode::Full, 20, GENESIS, 0);
    a.merge(&Identity([1; 32]), &answer(&p, 12, |i, e| e > i as u64));
    assert!(a.seal(12, &s).is_empty());
    assert_eq!(a.heads.first().map(|h| h.epoch), Some(1));
    assert_eq!(a.heads.len(), 12);
    assert_eq!(a.sigs.iter().map(|g| g.epoch).collect::<Vec<_>>(), vec![4, 8, 12]);
    assert!(a.heads.iter().all(|h| h.sample.is_some()), "one sample proof an epoch");
    // Bits of sealed epochs no longer change anything.
    a.merge(&Identity([2; 32]), &answer(&p, 12, |_, _| true));
    assert_eq!(a.windows[&0][&0].len(), 1);
    // A whole window sealed closes it.
    let p2 = people(2);
    let mut b = Archive::new(Mode::Half, 20, GENESIS, 10_000);
    b.merge(&Identity([1; 32]), &answer(&p2, WINDOW + 5, |_, _| true));
    let closed = b.seal(WINDOW + 5, &s);
    assert_eq!(closed.iter().map(|(w, _)| *w).collect::<Vec<_>>(), vec![0]);
    assert!(b.windows.contains_key(&1) && !b.windows.contains_key(&0));
    let dir = scratch("close");
    b.write_closed(&dir, 0, &closed[0].1).unwrap();
    assert!(get::<HalfFile>(&dir, "half-0.zst").unwrap().is_some());
}

/// A full archive with its snapshot written in a directory of its own.
fn snapshot(name: &str) -> (PathBuf, Signer) {
    let p = people(5);
    let s = signer();
    let mut a = Archive::new(Mode::Full, 20, GENESIS, 0);
    for k in 0..3u8 {
        a.merge(&Identity([k; 32]), &answer(&p, 9, |i, e| !(e + i as u64).is_multiple_of(3)));
    }
    a.seal(9, &s);
    let dir = scratch(name);
    a.save(&dir).unwrap();
    write_manifest(&dir, &a, &s).unwrap();
    (dir, s)
}

#[test]
fn a_snapshot_is_taken_whole_and_continues() {
    let (from, s) = snapshot("take-from");
    let to = scratch("take-to");
    let (a, m) = import(&DirSource(from), &to, Some(&s.0.id), &keys(&[&s])).unwrap();
    assert_eq!((a.ids.len(), a.sealed(), m.epoch), (5, Some(9), 9));
    assert!(to.join(MANIFEST).exists() && !to.join("incoming").exists());
    let mut a = Archive::load(&to).unwrap().unwrap();
    let p = people(5);
    a.merge(&Identity([4; 32]), &answer(&p, 14, |_, _| true));
    a.seal(14, &s);
    assert_eq!(a.sealed(), Some(14), "it keeps filling");
}

#[test]
fn a_continued_snapshot_is_passed_on_and_trusted_as_its_first_archive_or_its_own() {
    let (from, founder) = snapshot("pass-from");
    let at_a = scratch("pass-a");
    import(&DirSource(from), &at_a, Some(&founder.0.id), &keys(&[&founder])).unwrap();
    // A continues with its own identity and offers what it has beside its node.
    let a_signer = Signer(Local::create(Seed::from_bytes([201; 32]), 0, 5).unwrap().0);
    let mut a = Archive::load(&at_a).unwrap().unwrap();
    a.merge(&Identity([4; 32]), &answer(&people(5), 17, |_, _| true));
    a.seal(17, &a_signer);
    a.save(&at_a).unwrap();
    let both = keys(&[&founder, &a_signer]);
    let m = open_manifest(&write_manifest(&at_a, &a, &a_signer).unwrap(), &both).unwrap();
    assert_eq!(a.signers.len(), 2, "the founder's heads and A's");
    assert!(a.sigs.iter().any(|g| g.by == 1 && g.epoch == 16));
    let node = scratch("pass-node");
    publish(&at_a, &node, &m, 17).unwrap();
    assert_eq!(std::fs::read_to_string(node.join("snapshot/offer")).unwrap(), "17\n");
    // B takes it as A offers it: trusting A, or the founder it descends from.
    let offered = DirSource(node.join("snapshot"));
    let (b, _) = import(&offered, &scratch("pass-b1"), Some(&a_signer.0.id), &both).unwrap();
    assert_eq!(b.sealed(), Some(17));
    import(&offered, &scratch("pass-b2"), Some(&founder.0.id), &both).unwrap();
    let e = import(&offered, &scratch("pass-b3"), Some(&Identity([1; 32])), &both).unwrap_err();
    assert!(e.contains("not of the archive trusted"), "{e}");
    let e = import(&offered, &scratch("pass-b4"), Some(&founder.0.id), &keys(&[&a_signer])).unwrap_err();
    assert!(e.contains("not of the archive trusted"), "a node that does not know the founder's key cannot tell: {e}");
    let e = import(&offered, &scratch("pass-b5"), None, &keys(&[&founder])).unwrap_err();
    assert!(e.contains("does not know archive"), "{e}");
    // A head signature moved to another signer no longer checks.
    let mut forged = Archive::load(&node.join("snapshot")).unwrap().unwrap();
    for g in forged.sigs.iter_mut().filter(|g| g.by == 0) {
        g.by = 1;
    }
    let signed = signed_by(&forged.genesis, &forged.heads, &forged.signers, &forged.sigs, &both);
    assert!(signed.contains(&a_signer.0.id) && !signed.contains(&founder.0.id), "{signed:?}");
    assert!(hold(0) >= 4 && hold(20 << 20) >= 40, "kept long enough to be taken");
}

#[test]
fn a_snapshot_with_one_flipped_byte_or_a_bad_signature_is_refused() {
    let (from, s) = snapshot("bad-from");
    let bytes = std::fs::read(from.join("values.zst")).unwrap();
    let mut flipped = bytes.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 1;
    std::fs::write(from.join("values.zst"), &flipped).unwrap();
    let e = import(&DirSource(from.clone()), &scratch("bad-to"), None, &keys(&[&s])).unwrap_err();
    assert!(e.contains("values.zst: does not match the manifest"), "{e}");
    std::fs::write(from.join("values.zst"), &bytes).unwrap();
    let manifest = std::fs::read(from.join(MANIFEST)).unwrap();
    let mut bad = manifest.clone();
    let at = bad.len() - 100;
    bad[at] ^= 1;
    std::fs::write(from.join(MANIFEST), &bad).unwrap();
    let e = import(&DirSource(from.clone()), &scratch("bad-to2"), None, &keys(&[&s])).unwrap_err();
    assert!(e.contains("signature does not check"), "{e}");
    std::fs::write(from.join(MANIFEST), &manifest).unwrap();
    let e = import(&DirSource(from), &scratch("bad-to3"), Some(&Identity([1; 32])), &keys(&[&s])).unwrap_err();
    assert!(e.contains("not of the archive trusted"), "{e}");
    let _ = s;
}

#[test]
fn no_archive_file_holds_a_network_address() {
    let (dir, _) = snapshot("no-ip");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let raw = std::fs::read(&path).unwrap();
        let plain = zstd::decode_all(&raw[..]).unwrap_or(raw);
        let text = String::from_utf8_lossy(&plain);
        assert!(!text.contains("10.33.0.") && !text.contains(":3333") && !text.contains(".onion"), "{}", path.display());
    }
}

/// A bucket in memory that can fail its next puts and pretend to hold more.
#[derive(Default)]
struct Fake {
    objects: RefCell<BTreeMap<String, Vec<u8>>>,
    puts: RefCell<Vec<String>>,
    fail: Cell<u32>,
    other: u64,
}

impl Store for Fake {
    fn put(&self, key: &str, body: &[u8]) -> Result<(), String> {
        self.puts.borrow_mut().push(key.to_string());
        if self.fail.get() > 0 {
            self.fail.set(self.fail.get() - 1);
            return Err("HTTP 503".into());
        }
        self.objects.borrow_mut().insert(key.to_string(), body.to_vec());
        Ok(())
    }
    fn list(&self, prefix: &str) -> Result<Vec<(String, u64)>, String> {
        let mut l: Vec<(String, u64)> = self.objects.borrow().iter().filter(|(k, _)| k.starts_with(prefix)).map(|(k, v)| (k.clone(), v.len() as u64)).collect();
        if self.other > 0 {
            l.push(("elsewhere".into(), self.other));
        }
        Ok(l)
    }
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.objects.borrow().get(key).cloned())
    }
}

#[test]
fn uploads_keep_the_interval_the_retries_the_limit_and_history() {
    let (dir, _) = snapshot("upload");
    std::fs::write(dir.join("on-0.zst"), b"a closed window").unwrap();
    let m = std::fs::read(dir.join(MANIFEST)).unwrap();
    let a = Archive::load(&dir).unwrap().unwrap();
    write_manifest(&dir, &a, &signer()).unwrap();
    let store = Fake::default();
    let none = Duration::ZERO;
    assert!(matches!(upload(&store, &dir, 10, None, none), Outcome::Uploaded { .. }));
    assert_eq!(store.puts.borrow().last().map(String::as_str), Some("rolling/9/manifest"), "the manifest last");
    for (k, v) in store.objects.borrow().iter() {
        let name = k.rsplit('/').next().unwrap();
        assert_eq!(*v, std::fs::read(dir.join(name)).unwrap(), "{k}: the bytes of the file, nothing added");
    }
    assert_eq!(upload(&store, &dir, 10 + EVERY - 1, Some(10), none), Outcome::Waiting { next: 10 + EVERY });
    store.puts.borrow_mut().clear();
    // The bucket's lock refuses a rewrite: a snapshot it holds is not sent again.
    assert_eq!(upload(&store, &dir, 10 + EVERY, Some(10), none), Outcome::Held { epoch: 9 });
    assert!(store.puts.borrow().is_empty(), "nothing the bucket holds is written twice");
    let store = Fake::default();
    store.fail.set(RETRIES);
    assert!(matches!(upload(&store, &dir, 30, None, none), Outcome::Uploaded { .. }), "three retries are enough");
    let store = Fake::default();
    store.fail.set(RETRIES + 1);
    assert!(matches!(upload(&store, &dir, 40, None, none), Outcome::Failed(_)));
    assert_eq!(store.puts.borrow().len(), 1 + RETRIES as usize, "one try and three retries, no more");
    let full = Fake { other: LIMIT - 1_000, ..Fake::default() };
    assert!(matches!(upload(&full, &dir, 50, None, none), Outcome::Refused { total } if total > LIMIT));
    assert!(full.puts.borrow().is_empty(), "refused before anything is sent");
    let _ = m;
}

#[test]
fn an_upload_cut_short_goes_on_with_what_is_missing() {
    let (dir, _) = snapshot("upload-cut");
    let store = Fake::default();
    let none = Duration::ZERO;
    assert!(matches!(upload(&store, &dir, 10, None, none), Outcome::Uploaded { .. }));
    let sent: Vec<String> = store.puts.borrow().clone();
    // Lose the manifest and one file, as an upload stopped before its end leaves it.
    let lost = sent.first().unwrap().clone();
    store.objects.borrow_mut().remove(&lost);
    store.objects.borrow_mut().remove(&key_of(9, MANIFEST));
    store.puts.borrow_mut().clear();
    assert!(matches!(upload(&store, &dir, 20, Some(10), none), Outcome::Uploaded { files: 2, .. }));
    assert_eq!(*store.puts.borrow(), vec![lost, key_of(9, MANIFEST)], "only what is missing, the manifest last");
}

#[test]
fn a_public_address_finds_the_newest_manifest_it_holds() {
    let (dir, _) = snapshot("public");
    let store = Fake::default();
    assert!(matches!(upload(&store, &dir, 10, None, Duration::ZERO), Outcome::Uploaded { .. }));
    assert_eq!(newest_at(&store, 9 + LOOK_BACK), Ok(9));
    assert_eq!(newest_at(&store, 9), Ok(9));
    assert!(newest_at(&store, 10 + LOOK_BACK).is_err(), "older than the bucket keeps is not looked for");
    assert!(newest_at(&store, 8).is_err());
    assert!(crate::s3::Public::new("ftp://example.org").is_err() && crate::s3::Public::new("https://pub-x.r2.dev/").is_ok());
}
