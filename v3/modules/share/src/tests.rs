//! A copy handed on ten times, one tampered with, and one put beside somebody
//! else's files, each with a key set made for the test.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::Share;
use crate::copy::Copy;
use crate::say::{Out, Trouble};
use crate::take::examine;
use crate::what::What;
use crate::write::Given;
use n333_crypto::Seed;
#[cfg(not(target_os = "macos"))]
use n333_modkit::copy::{APP_SIG_NAME, APP_TEXT_NAME};
use n333_modkit::copy::{File, List, SIG_NAME, TEXT_NAME};
use n333_modkit::keyset::{self, KeySet};
#[cfg(not(target_os = "macos"))]
use n333_modkit::manifest::{Entry, Manifest};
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

/// The signatures of `text`, made once for each leaf.
fn sign(leaf: u64, text: &str) -> Vec<u8> {
    let seed = Seed::from_bytes([3; 32]);
    let make = || keyset::sign(&seed, text.as_bytes(), [0; 32], u32::try_from(leaf).unwrap()).unwrap();
    MADE.lock().unwrap().entry(leaf).or_insert_with(make).clone()
}

/// A signed copy of four small files in `dir`; its folder and key set.
fn release(dir: &Path, issued: u64) -> (PathBuf, KeySet) {
    let files: [(&str, &[u8]); 4] = [
        ("START-HERE.html", b"<p>hello"),
        ("install/333-Standard-windows-x86_64-setup.exe", b"exe"),
        ("install/333-standard_amd64.deb", b"deb"),
        ("nano/333-nano-1.0.0-x86_64-linux", b"nano"),
    ];
    let list = List { version: "1.0.0".into(), issued, files: files.iter().map(|(p, b)| File::of(p, b)).collect() };
    let root = dir.join("333-1.0.0");
    for (p, b) in files {
        std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
        std::fs::write(root.join(p), b).unwrap();
    }
    std::fs::write(root.join(TEXT_NAME), list.text()).unwrap();
    std::fs::write(root.join(SIG_NAME), sign(issued, &list.text())).unwrap();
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
    assert_eq!(examine(&share, &root).unwrap().changed, ["install/333-standard_amd64.deb"]);
    let alone = dir.join("alone");
    std::fs::create_dir(&alone).unwrap();
    std::fs::copy(&deb, alone.join("333-standard_amd64.deb")).unwrap();
    assert!(share.take(&alone).is_err() && share.known().is_empty(), "nothing of it is kept");
    std::fs::write(&deb, b"deb").unwrap();
    share.check(&root).unwrap();
    // What is whole of a copy with one changed file is kept, and that one is not.
    std::fs::write(&deb, b"dex").unwrap();
    share.take(&root).unwrap();
    share.export(What::Windows, &dir, true).unwrap();
    assert!(!share.kept_file().exists() && share.known()[0].files_of(What::Linux).iter().all(|f| !share.known()[0].has(f)));
    std::fs::write(&deb, b"deb").unwrap();
    // A list made to fit the changed file has no signature of the release keys.
    let text = std::fs::read_to_string(root.join(TEXT_NAME)).unwrap();
    std::fs::write(root.join(TEXT_NAME), text.replace("issued 9", "issued 10")).unwrap();
    assert_eq!(share.check(&root), Err(Trouble::Unsigned(root.clone())));
    let empty = dir.join("empty");
    std::fs::create_dir(&empty).unwrap();
    assert_eq!(share.check(&empty), Err(Trouble::NotACopy(empty.clone())));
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
    assert_eq!(share.kept().unwrap().write(What::All, &drive, false, &keys, QUIET), Ok(Given::There(drive.join("333-1.0.0-2"))));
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
    assert!(c.write(What::All, &drive, false, &keys, QUIET).is_err());
    assert!(c.write(What::All, &drive, true, &keys, QUIET).is_err());
    assert_eq!(all(&drive).len(), 1);
    assert_eq!(std::fs::read_dir(&drive).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_not_333s_is_named_and_left_and_the_nodes_home_is_refused() {
    let dir = fresh("extra");
    let (root, keys) = release(&dir, 9);
    std::fs::write(root.join(".DS_Store"), "x").unwrap();
    std::fs::write(root.join("holiday.jpg"), "x").unwrap();
    // Slipped in among 333's files, it is what the next person would open.
    let planted = ["333-setup.exe", "New/setup.exe", "install/333-NEW-setup.exe"];
    for p in planted {
        std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
        std::fs::write(root.join(p), "x").unwrap();
    }
    let share = Share::new(&dir.join("home"), keys.clone(), QUIET);
    let r = examine(&share, &root).unwrap();
    assert_eq!((r.others.own, r.others.planted), (vec!["holiday.jpg".to_string()], planted.map(str::to_string).to_vec()));
    // Somebody's folder with it all: 333 is taken out of it, and nothing else.
    share.take(&dir).unwrap();
    let hand = dir.join("hand");
    std::fs::create_dir(&hand).unwrap();
    share.give(&hand, false).unwrap();
    assert_eq!(all(&hand.join("333-1.0.0")).len(), 6);
    // The same copy with something in it is not the same copy: another is
    // written beside it.
    std::fs::write(hand.join("333-1.0.0/setup.exe"), "x").unwrap();
    share.give(&hand, false).unwrap();
    assert!(hand.join("333-1.0.0-2").is_dir());
    assert!(matches!(share.give(&dir.join("home/modules"), false), Err(Trouble::Inside(_))));
    assert!(matches!(share.export(What::Same, &dir.join("home/modules"), false), Err(Trouble::Inside(_))));
    assert!(matches!(share.give(&dir.join("nowhere"), false), Err(Trouble::NoFolder(_))));
    // An older copy does not take the place of the one kept.
    let (old, _) = release(&fresh("extra-old"), 8);
    share.take(&old).unwrap();
    assert_eq!(share.kept().unwrap().list.issued, 9);
    let _ = std::fs::remove_dir_all(old.parent().unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_was_slipped_into_a_zip_is_named_and_left() {
    use std::io::Write;
    let dir = fresh("zip-extra");
    let (root, keys) = release(&dir, 9);
    let share = Share::new(&dir.join("home"), keys, QUIET);
    share.take(&root).unwrap();
    share.give(&dir, true).unwrap();
    let made = dir.join("333-1.0.0.zip");
    share.check(&made).unwrap();
    for (name, planted) in [("333-1.0.0/install/setup.exe", true), ("333-setup.exe", true), ("333-1.0.0/sea.jpg", false)] {
        let with = dir.join("with.zip");
        std::fs::copy(&made, &with).unwrap();
        let mut z = zip::ZipWriter::new_append(std::fs::File::options().read(true).write(true).open(&with).unwrap()).unwrap();
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        let r = examine(&share, &with).unwrap();
        assert_eq!((r.copies.len(), r.others.planted.len(), r.others.own.len()), (1, usize::from(planted), usize::from(!planted)), "{name}");
    }
    // Two files of one name: this reader sees one, another unpacks the other.
    let mut twice = std::fs::read(&made).unwrap();
    let end = twice.len() - 22;
    twice[end + 10] += 1;
    std::fs::write(&made, twice).unwrap();
    assert!(share.check(&made).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Everything in the zip file `file`, by its path.
fn unzipped(file: &Path) -> BTreeMap<String, Vec<u8>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let (name, mut b) = (f.name().unwrap().to_string(), Vec::new());
            f.read_to_end(&mut b).unwrap();
            (name, b)
        })
        .collect()
}

/// An installed app in `dir`, its modules' manifest signed; its node.
#[cfg(not(target_os = "macos"))]
fn installed(dir: &Path) -> PathBuf {
    let target = n333_modkit::target_here();
    let (window, nano) = (n333_modkit::os::program_name("333-standard"), n333_modkit::os::program_name("333-nano"));
    let share = format!("333-mod-share-1.0.0-{target}");
    let m = Manifest { issued: 5, files: vec![Entry::of("333-mod-share", "1.0.0", &target, b"share"), Entry::of("333-nano", "1.0.0", &target, b"node")] };
    let text = m.text_2().unwrap();
    let (sig, old) = (sign(5, &text), m.text());
    let files: [(String, &[u8]); 6] = [
        (window, &[7; 5000]),
        (nano.clone(), b"node"),
        (format!("modules/{share}"), b"share"),
        ("modules/333-manifest.txt".into(), old.as_bytes()),
        ("modules/333-manifest-2.txt".into(), text.as_bytes()),
        ("modules/333-manifest-2.sig".into(), &sig),
    ];
    for (p, b) in files {
        std::fs::create_dir_all(dir.join(&p).parent().unwrap()).unwrap();
        std::fs::write(dir.join(p), b).unwrap();
    }
    dir.join(nano)
}

/// A person with a home of their own, who runs the app of `nano`.
#[cfg(not(target_os = "macos"))]
fn person(home: &Path, nano: &Path) -> Share {
    let mut s = Share::new(home, KEYS.clone(), QUIET);
    s.nano = Some((nano.to_path_buf(), "1.0.0".into()));
    s
}

/// The app's list for this computer, signed.
#[cfg(not(target_os = "macos"))]
fn app_list(app: &Path) -> (String, Vec<u8>) {
    let target = n333_modkit::target_here();
    let pieces = n333_modkit::app::App::of_folder(app, &target).pieces(&target);
    let files = pieces.iter().map(|p| File::of(&format!("{target}/{}", p.path), &std::fs::read(&p.from).unwrap())).collect();
    let text = List { version: "1.0.0".into(), issued: 6, files }.app_text();
    let sig = sign(6, &text);
    (text, sig)
}

#[cfg(not(target_os = "macos"))]
#[test]
fn the_app_is_handed_on_as_it_is_with_no_internet_and_nothing_of_its_owner() {
    let dir = fresh("same");
    let mut nano = installed(&dir.join("programs"));
    let mut first: Option<Vec<u8>> = None;
    for n in 0..4 {
        // Everything a person may have, in the node's home and strewn about the
        // very folder the app runs from.
        let (home, app) = (dir.join(format!("home-{n}")), nano.parent().unwrap().to_path_buf());
        for root in [&home, &app] {
            let own = [
                "identity",
                "settings",
                "node/identities/me",
                "modules/installed",
                "modules/arti/key",
                "333-backup.txt",
                "licenses/LICENSE.me",
                "modules/333-mod-mine-9.9.9-x86_64-linux",
            ];
            for p in own {
                std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
                std::fs::write(root.join(p), format!("SECRET {n}")).unwrap();
            }
        }
        let share = person(&home, &nano);
        // Tor is chosen and off: nothing may go out, and nothing has to.
        n333_modkit::way::keep_to_tor(&home).unwrap();
        let hand = dir.join(format!("hand-{n}"));
        std::fs::create_dir(&hand).unwrap();
        share.export(What::Same, &hand, true).unwrap();
        share.export(What::Same, &hand, true).unwrap();
        assert_eq!(std::fs::read_dir(&hand).unwrap().count(), 1, "the same again is there already");
        let file = std::fs::read_dir(&hand).unwrap().next().unwrap().unwrap().path();
        for (p, b) in unzipped(&file) {
            assert!(!b.windows(6).any(|w| w == b"SECRET"), "{p}");
            let last = p.rsplit('/').next().unwrap();
            assert!(last.starts_with("333-") || last.starts_with("START-HERE") || ["LICENSE", "NOTICE"].contains(&last), "{p}");
        }
        let bytes = std::fs::read(&file).unwrap();
        assert!(first.as_ref().is_none_or(|b| *b == bytes), "the file is the same however often it is handed on");
        first = Some(bytes);
        share.export(What::Same, &hand, false).unwrap();
        assert_eq!(all(&file.with_extension("")).len(), unzipped(&file).len(), "the folder holds the same");
        // The next person runs it from where they unpacked it.
        let next = dir.join(format!("next-{n}"));
        for (p, b) in unzipped(&file) {
            let to = next.join(p.split_once('/').unwrap().1);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::write(to, b).unwrap();
        }
        nano = next.join("app").join(nano.file_name().unwrap());
    }
    // A module that is not the signed one is not handed on.
    std::fs::write(nano.with_file_name("modules").join(format!("333-mod-share-1.0.0-{}", n333_modkit::target_here())), "sharE").unwrap();
    assert!(matches!(person(&dir.join("home-0"), &nano).export(What::Same, &dir, true), Err(Trouble::Changed(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn an_app_somebody_gave_is_kept_once_the_signed_list_tells_it() {
    let dir = fresh("app");
    let nano = installed(&dir.join("programs"));
    let (from, to) = (person(&dir.join("a"), &nano), Share::new(&dir.join("b"), KEYS.clone(), QUIET));
    for h in [&from.home, &to.home] {
        n333_modkit::way::keep_to_tor(h).unwrap();
    }
    let hand = dir.join("hand");
    std::fs::create_dir(&hand).unwrap();
    from.export(What::Same, &hand, true).unwrap();
    let file = std::fs::read_dir(&hand).unwrap().next().unwrap().unwrap().path();
    // The modules are signed; whether the window is 333's nobody here can tell.
    assert!(matches!(to.take(&file), Err(Trouble::Unproven(_))));
    let (text, sig) = app_list(&dir.join("programs"));
    let lists = from.lists_dir().join("1.0.0");
    std::fs::create_dir_all(&lists).unwrap();
    std::fs::write(lists.join(APP_TEXT_NAME), &text).unwrap();
    std::fs::write(lists.join(APP_SIG_NAME), &sig).unwrap();
    let with = dir.join("with");
    std::fs::create_dir(&with).unwrap();
    from.export(What::Same, &with, true).unwrap();
    std::fs::write(with.join("letter.txt"), "x").unwrap();
    to.take(&with).unwrap();
    // It answers whoever needs 333 for such a computer, with no internet.
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    to.export(What::of_target(&n333_modkit::target_here()).unwrap(), &out, true).unwrap();
    assert_eq!(all(&out).into_values().next(), std::fs::read(with.join(file.file_name().unwrap())).ok());
    // Whoever runs it from there hands on the same file, list and all.
    let next = dir.join("next");
    for (p, b) in unzipped(&with.join(file.file_name().unwrap())) {
        let p = next.join(p.split_once('/').unwrap().1);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b).unwrap();
    }
    let again = dir.join("again");
    std::fs::create_dir(&again).unwrap();
    person(&dir.join("c"), &next.join("app").join(n333_modkit::os::program_name("333-nano"))).export(What::Same, &again, true).unwrap();
    assert_eq!(all(&again).into_values().next(), all(&out).into_values().next());
    // The window changed by one byte is told by the same list.
    std::fs::write(dir.join("programs").join(n333_modkit::os::program_name("333-standard")), [8; 5000]).unwrap();
    assert!(matches!(from.export(What::Same, &out, false), Err(Trouble::Changed(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_what_was_chosen_is_downloaded_and_only_once() {
    let dir = fresh("part");
    let (root, keys) = release(&dir, 9);
    let read = |n: &str| std::fs::read(root.join(n)).unwrap();
    let setup = "333-Standard-windows-x86_64-setup.exe";
    // The server has nothing but the lists and that one file.
    let url = serve(BTreeMap::from([
        (TEXT_NAME.to_string(), read(TEXT_NAME)),
        (SIG_NAME.to_string(), read(SIG_NAME)),
        (setup.to_string(), read(&format!("install/{setup}"))),
    ]));
    let share = Share::new(&dir.join("home"), keys.clone(), QUIET);
    std::fs::create_dir_all(share.home.join("modules")).unwrap();
    n333_modkit::Registry::of_home(&share.home).set_official(false).unwrap();
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    std::fs::write(share.home.join("settings"), format!("mod.share.mirror {url}\n")).unwrap();
    // Held back by Tor: nothing goes out.
    n333_modkit::way::keep_to_tor(&share.home).unwrap();
    assert!(matches!(share.export(What::Windows, &out, true), Err(Trouble::Held(_))));
    assert!(share.known().is_empty());
    n333_modkit::way::choose_direct(&share.home).unwrap();
    share.export(What::Windows, &out, true).unwrap();
    let file = out.join("333-1.0.0-windows.zip");
    let names: Vec<String> = unzipped(&file).into_keys().collect();
    let start = "333-1.0.0-windows/";
    assert_eq!(names.iter().filter(|n| !n.starts_with(&format!("{start}START-HERE"))).count(), 3, "{names:?}");
    assert!(names.contains(&format!("{start}install/{setup}")));
    assert!(share.export(What::Linux, &out, true).is_err(), "the source does not have it");
    // With no source at all it is made again, and elsewhere from the file alone.
    std::fs::write(share.home.join("settings"), "").unwrap();
    std::fs::remove_file(&file).unwrap();
    share.export(What::Windows, &out, true).unwrap();
    let next = Share::new(&dir.join("next"), keys.clone(), QUIET);
    n333_modkit::way::keep_to_tor(&next.home).unwrap();
    next.take(&file).unwrap();
    next.export(What::Windows, &out, false).unwrap();
    assert_eq!(all(&out.join("333-1.0.0-windows")).len(), names.len());
    // The installer by itself is told by the list that computer has now.
    let r = examine(&next, &root.join("install").join(setup)).unwrap();
    assert_eq!(r.copies[0].what, [What::Windows]);
    next.forget().unwrap();
    assert_eq!(next.keeps(), 0);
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

/// A release with one plugin, its picture and the list of them, in `dir`.
fn with_plugins(dir: &Path) -> PathBuf {
    let files: [(&str, &[u8]); 5] = [
        ("START-HERE.html", b"<p>hello"),
        ("plugins/333-plugins.txt", b"quiet {\"id\":\"quiet\",\"version\":\"1\",\"name\":\"Quiet\",\"about\":\"\"}\ngone {\"id\":\"gone\"}\n"),
        ("plugins/quiet.333plugin", b"the plugin"),
        ("plugins/quiet.png", b"the picture"),
        ("plugins/quiet.ko.png", b"the Korean one"),
    ];
    let list = List { version: "1.0.1".into(), issued: 21, files: files.iter().map(|(p, b)| File::of(p, b)).collect() };
    std::fs::create_dir_all(dir.join("plugins")).unwrap();
    for (p, b) in files {
        std::fs::write(dir.join(p), b).unwrap();
    }
    std::fs::write(dir.join(TEXT_NAME), list.text()).unwrap();
    std::fs::write(dir.join(SIG_NAME), sign(21, &list.text())).unwrap();
    dir.to_path_buf()
}

#[test]
fn a_plugin_of_333_comes_from_the_release_and_never_past_tor() {
    let dir = fresh("plugins");
    let root = with_plugins(&dir.join("made"));
    let at = |n: &str| if n.starts_with("333-copy") { root.join(n) } else { root.join("plugins").join(n) };
    let names = [TEXT_NAME, SIG_NAME, "333-plugins.txt", "quiet.333plugin", "quiet.png", "quiet.ko.png"];
    let mut files: BTreeMap<String, Vec<u8>> = names.iter().map(|n| ((*n).to_string(), std::fs::read(at(n)).unwrap())).collect();
    let url = serve(files.clone());
    files.insert("quiet.333plugin".into(), b"the plugiN".to_vec());
    let evil = serve(files);
    let home = |name: &str, url: &str| {
        let share = Share::new(&dir.join(name), KEYS.clone(), QUIET);
        std::fs::create_dir_all(share.home.join("modules")).unwrap();
        n333_modkit::Registry::of_home(&share.home).set_official(false).unwrap();
        std::fs::write(share.home.join("settings"), format!("mod.share.mirror {url}\n")).unwrap();
        share
    };
    let share = home("a", &url);
    n333_modkit::way::keep_to_tor(&share.home).unwrap();
    assert!(matches!(crate::plugins::list(&share), Err(Trouble::Held(_))));
    assert!(share.known().is_empty(), "nothing went out");
    n333_modkit::way::choose_direct(&share.home).unwrap();
    crate::plugins::list(&share).unwrap();
    let laid = share.dir.join("plugins");
    assert_eq!(std::fs::read(laid.join("quiet.png")).unwrap(), b"the picture");
    assert_eq!(std::fs::read(laid.join("quiet.ko.png")).unwrap(), b"the Korean one");
    assert!(!laid.join("quiet.333plugin").exists(), "the list alone brings no plugin");
    crate::plugins::get(&share, "quiet").unwrap();
    assert_eq!(std::fs::read(laid.join("quiet.333plugin")).unwrap(), b"the plugin");
    assert!(crate::plugins::get(&share, "gone").is_err());
    // What came stays: with no internet it is there again.
    std::fs::write(share.home.join("settings"), "mod.share.mirror http://127.0.0.1:1\n").unwrap();
    std::fs::remove_dir_all(&laid).unwrap();
    crate::plugins::list(&share).unwrap();
    crate::plugins::get(&share, "quiet").unwrap();
    assert!(laid.join("quiet.333plugin").exists());
    // A server that hands out another file under the same name.
    let share = home("b", &evil);
    n333_modkit::way::choose_direct(&share.home).unwrap();
    crate::plugins::list(&share).unwrap();
    assert!(crate::plugins::get(&share, "quiet").is_err());
    assert!(!share.dir.join("plugins/quiet.333plugin").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
