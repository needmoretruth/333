//! A copy handed on ten times, one tampered with, and one put beside somebody
//! else's files, each with a key set made for the test.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::Share;
use crate::copy::{Copy, Given};
use crate::say::{Out, Trouble};
use n333_crypto::Seed;
use n333_modkit::copy::{File, List, SIG_NAME, TEXT_NAME};
use n333_modkit::keyset::{self, KeySet};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

const QUIET: Out = Out { lines: true, quiet: true };

fn fresh(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("n333-share-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The tests' key set and what it signed, by the time in the list: making the
/// trees of one-time keys anew for every test took most of the run.
static KEYS: LazyLock<KeySet> = LazyLock::new(|| KeySet::of_seed(&Seed::from_bytes([3; 32])).unwrap());
static MADE: Mutex<BTreeMap<u64, Vec<u8>>> = Mutex::new(BTreeMap::new());

/// A signed copy of three small files in `dir`; its folder and key set.
fn release(dir: &Path, issued: u64) -> (PathBuf, KeySet) {
    let seed = Seed::from_bytes([3; 32]);
    let files: [(&str, &[u8]); 3] =
        [("START-HERE.html", b"<p>hello"), ("install/333-standard_amd64.deb", b"deb"), ("nano/333-nano-1.0.0-x86_64-linux", b"nano")];
    let list = List { version: "1.0.0".into(), issued, files: files.iter().map(|(p, b)| File::of(p, b)).collect() };
    let root = dir.join("333-1.0.0");
    for (p, b) in files {
        std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
        std::fs::write(root.join(p), b).unwrap();
    }
    let leaf = u32::try_from(issued).unwrap();
    std::fs::write(root.join(TEXT_NAME), list.text()).unwrap();
    let sig = MADE.lock().unwrap().entry(issued).or_insert_with(|| keyset::sign(&seed, list.text().as_bytes(), [0; 32], leaf).unwrap()).clone();
    std::fs::write(root.join(SIG_NAME), sig).unwrap();
    (root, KEYS.clone())
}

/// Every file under `dir` with its bytes.
fn all(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let (mut out, mut todo) = (BTreeMap::new(), vec![dir.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() {
                todo.push(e.path())
            } else {
                drop(out.insert(e.path().strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap()))
            }
        }
    }
    out
}

#[test]
fn the_tenth_copy_is_the_first_whoever_handed_it_on() {
    let dir = fresh("ten");
    let (first, keys) = release(&dir, 9);
    let (mut from, mut zipped) = (first.clone(), None::<Vec<u8>>);
    for n in 0..10 {
        // Each person has a node's home with files of their own, and leaves one
        // in the folder they were given.
        let home = dir.join(format!("home-{n}"));
        std::fs::create_dir_all(home.join("identities")).unwrap();
        std::fs::write(home.join("identities/me"), format!("secret {n}")).unwrap();
        if n > 0 {
            std::fs::write(from.join(format!("notes-of-{n}.txt")), "mine").unwrap();
        }
        let share = Share::new(&home, keys.clone(), QUIET);
        share.take(&from).unwrap();
        let hand = dir.join(format!("drive-{n}"));
        std::fs::create_dir(&hand).unwrap();
        share.give(&hand, false).unwrap();
        share.give(&hand, true).unwrap();
        let z = std::fs::read(hand.join("333-1.0.0.zip")).unwrap();
        assert!(zipped.as_ref().is_none_or(|b| *b == z), "the one file is the same too");
        zipped = Some(z);
        // The next is given the folder and the file by turns.
        from = hand.join("333-1.0.0");
        assert_eq!(all(&from), all(&first), "copy {n}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_changed_a_missing_and_an_unsigned_file_stop_it() {
    let dir = fresh("bad");
    let (root, keys) = release(&dir, 9);
    let home = dir.join("home");
    let share = Share::new(&home, keys.clone(), QUIET);
    let deb = root.join("install/333-standard_amd64.deb");
    std::fs::write(&deb, b"dex").unwrap();
    assert_eq!(share.check(&root), Err(Trouble::Changed("install/333-standard_amd64.deb".into())));
    assert!(share.take(&root).is_err() && !share.kept_file().exists(), "nothing of it is kept");
    std::fs::remove_file(&deb).unwrap();
    assert_eq!(share.check(&root), Err(Trouble::Missing("install/333-standard_amd64.deb".into())));
    std::fs::write(&deb, b"deb").unwrap();
    share.check(&root).unwrap();
    // A list made to fit the changed file has no signature of the release keys.
    let text = std::fs::read_to_string(root.join(TEXT_NAME)).unwrap();
    std::fs::write(root.join(TEXT_NAME), text.replace("issued 9", "issued 10")).unwrap();
    assert_eq!(share.check(&root), Err(Trouble::Unsigned(root.clone())));
    assert_eq!(share.check(&home), Err(Trouble::NotACopy(home.clone())));
    let mistyped = dir.join("no such thing");
    assert_eq!(share.check(&mistyped), Err(Trouble::NotACopy(mistyped.clone())));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn somebody_elses_files_stay_as_they_were() {
    let dir = fresh("others");
    let (root, keys) = release(&dir, 9);
    let share = Share::new(&dir.join("home"), keys.clone(), QUIET);
    share.take(&root).unwrap();
    let drive = dir.join("drive");
    // Folders of theirs under the very names a copy would take.
    for p in ["333-1.0.0/photo.jpg", "333-1.0.0-unfinished/draft.txt", "letters/a.txt"] {
        std::fs::create_dir_all(drive.join(p).parent().unwrap()).unwrap();
        std::fs::write(drive.join(p), p).unwrap();
    }
    std::fs::write(drive.join("333-1.0.0.zip"), "not ours").unwrap();
    let before = all(&drive);
    share.give(&drive, false).unwrap();
    share.give(&drive, true).unwrap();
    let after = all(&drive);
    assert!(before.iter().all(|(p, b)| after.get(p) == Some(b)));
    assert_eq!(all(&drive.join("333-1.0.0-2")), all(&root));
    assert!(drive.join("333-1.0.0-2.zip").is_file());
    // Again: the copy there is enough.
    assert_eq!(share.kept().unwrap().write_folder(&drive, &keys, QUIET), Ok(Given::There(drive.join("333-1.0.0-2"))));
    assert_eq!(all(&drive), after);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_cut_short_takes_away_only_what_it_wrote() {
    let dir = fresh("short");
    let (root, keys) = release(&dir, 9);
    let drive = dir.join("drive");
    std::fs::create_dir(&drive).unwrap();
    std::fs::write(drive.join("mine"), "x").unwrap();
    // The last file is a wrong one: two are written before it stops.
    std::fs::write(root.join("nano/333-nano-1.0.0-x86_64-linux"), b"nanO").unwrap();
    let mut c = Copy::open(&root, &keys).unwrap();
    assert!(c.write_folder(&drive, &keys, QUIET).is_err());
    assert!(c.write_zip(&drive, &keys, QUIET).is_err());
    assert_eq!(all(&drive).len(), 1);
    assert_eq!(std::fs::read_dir(&drive).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_not_333s_is_named_and_the_nodes_home_is_refused() {
    let dir = fresh("extra");
    let (root, keys) = release(&dir, 9);
    let share = Share::new(&dir.join("home"), keys.clone(), QUIET);
    share.take(&root).unwrap();
    std::fs::write(root.join(".DS_Store"), "x").unwrap();
    std::fs::write(root.join("holiday.jpg"), "x").unwrap();
    assert_eq!(Copy::open(&dir, &keys).unwrap().others().own, ["holiday.jpg"]);
    share.check(&root).unwrap();
    // Slipped in among 333's files, it is what the next person would open.
    for planted in ["install/333-NEW-setup.exe", "333-setup.exe", "New/setup.exe"] {
        let at = root.join(planted);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "x").unwrap();
        let no = Err(Trouble::Extra(planted.into()));
        assert_eq!((share.check(&root), share.take(&root)), (no.clone(), no), "{planted}");
        // The same copy with it is not the same copy: another is written beside it.
        share.give(&dir, false).unwrap();
        let beside = dir.join("333-1.0.0-2");
        if root.ends_with("333-1.0.0") {
            assert!(beside.is_dir());
            std::fs::remove_dir_all(&beside).unwrap();
        }
        std::fs::remove_file(&at).unwrap();
    }
    share.check(&root).unwrap();
    assert!(matches!(share.give(&dir.join("home/modules"), false), Err(Trouble::Inside(_))));
    assert!(matches!(share.give(&dir.join("nowhere"), false), Err(Trouble::NoFolder(_))));
    // An older copy does not take the place of the one kept.
    let (old, _) = release(&fresh("extra-old"), 8);
    share.take(&old).unwrap();
    assert_eq!(share.kept().unwrap().list.issued, 9);
    let _ = std::fs::remove_dir_all(old.parent().unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_zip_with_something_slipped_in_is_refused() {
    use std::io::Write;
    let dir = fresh("zip-extra");
    let (root, keys) = release(&dir, 9);
    let share = Share::new(&dir.join("home"), keys.clone(), QUIET);
    share.take(&root).unwrap();
    share.give(&dir, true).unwrap();
    let made = dir.join("333-1.0.0.zip");
    share.check(&made).unwrap();
    for (name, refused) in [("333-1.0.0/install/setup.exe", true), ("setup.exe", true), ("333-1.0.0/sea.jpg", false)] {
        let with = dir.join("with.zip");
        std::fs::copy(&made, &with).unwrap();
        let mut z = zip::ZipWriter::new_append(std::fs::File::options().read(true).write(true).open(&with).unwrap()).unwrap();
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        assert_eq!(matches!(share.check(&with), Err(Trouble::Extra(_))), refused, "{name}");
    }
    // Two files of one name: this reader sees one, another unpacks the other.
    let mut twice = std::fs::read(&made).unwrap();
    let end = twice.len() - 22;
    twice[end + 10] += 1;
    std::fs::write(&made, twice).unwrap();
    assert!(share.check(&made).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A server on the loopback that answers byte ranges, as release servers do.
fn serve(files: BTreeMap<String, Vec<u8>>) -> String {
    use std::io::{BufRead, BufReader, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut r = BufReader::new(s);
            let (mut line, mut from) = (String::new(), 0usize);
            let _ = r.read_line(&mut line);
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).map_or(true, |n| n <= 2) {
                    break;
                }
                if let Some(v) = h.strip_prefix("Range: bytes=") {
                    from = v.trim().trim_end_matches('-').parse().unwrap();
                }
            }
            let mut s = r.into_inner();
            let _ = match files.get(line.split(' ').nth(1).unwrap_or_default().trim_start_matches('/')) {
                Some(b) if from >= b.len() => s.write_all(b"HTTP/1.1 416 No\r\nContent-Length: 0\r\n\r\n"),
                Some(b) if from > 0 => s
                    .write_all(
                        format!("HTTP/1.1 206 Part\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\n\r\n", b.len() - 1, b.len(), b.len() - from)
                            .as_bytes(),
                    )
                    .and_then(|()| s.write_all(&b[from..])),
                Some(b) => s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", b.len()).as_bytes()).and_then(|()| s.write_all(b)),
                None => s.write_all(b"HTTP/1.1 404 No\r\nContent-Length: 0\r\n\r\n"),
            };
        }
    });
    url
}

#[test]
fn a_download_goes_on_from_where_it_stopped_and_only_a_signed_copy_stays() {
    let dir = fresh("get");
    let (root, keys) = release(&dir, 9);
    let zip = dir.join("made.zip");
    Copy::open(&root, &keys).unwrap().keep_at(&zip, QUIET).unwrap();
    let whole = std::fs::read(&zip).unwrap();
    let read = |n: &str| std::fs::read(root.join(n)).unwrap();
    let files =
        |z: Vec<u8>| BTreeMap::from([("333-copy.zip".to_string(), z), (TEXT_NAME.to_string(), read(TEXT_NAME)), (SIG_NAME.to_string(), read(SIG_NAME))]);
    let mut bad = whole.clone();
    let at = bad.windows(4).rposition(|w| w == b"nano").unwrap();
    let body = whole.windows(3).position(|w| w == b"deb").unwrap();
    bad[body + 1] ^= 1;
    bad[at] ^= 1;
    let (good, evil) = (serve(files(whole.clone())), serve(files(bad)));
    let kept = dir.join("kept/copy.zip");
    std::fs::create_dir(dir.join("kept")).unwrap();
    let get = |bases: &[String], have| crate::get::newest(bases, have, &kept, &keys, n333_fetch::Via::Direct, QUIET);
    assert!(matches!(get(std::slice::from_ref(&evil), None), Err(Trouble::Download(_))));
    // Nobody at the address: the window says there is no connection.
    let gone = get(&["http://127.0.0.1:1".to_string()], None).unwrap_err();
    assert!(gone.line().starts_with("trouble offline "), "{}", gone.line());
    assert_eq!(std::fs::read_dir(dir.join("kept")).unwrap().count(), 0, "nothing of a wrong copy stays");
    // Half of it is here from last time, and a mirror that lies is passed over.
    std::fs::write(dir.join("kept/download-9.part"), &whole[..whole.len() / 2]).unwrap();
    assert_eq!(get(std::slice::from_ref(&good), None).unwrap().map(|l| l.issued), Some(9));
    assert_eq!(std::fs::read(&kept).unwrap(), whole);
    assert_eq!(get(&[evil, good], Some(9)), Ok(None), "the newest is here");
    let _ = std::fs::remove_dir_all(&dir);
}
