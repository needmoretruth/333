//! The commands that make an identity and end without a node's loop: each
//! must leave a home a node starts from, whatever the running node hands to
//! a thread of its own. A build where `333-nano begin` ended with its first
//! address record nowhere signed said "That file is not 333.txt" and every
//! lab scene stopped at its first step; this fails then. Up to
//! 0.333.4 a release, which pins the genesis of 333, refused every `begin`
//! with those words: the network begun is now the one its home runs.

#![allow(clippy::panic, reason = "a test says what failed by panicking")]

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs 333-nano in `home` with `args`, offline: no entry source is dialled
/// and nothing is listened on (`--listen` is only stated in the record).
fn nano(home: &Path, args: &[&str]) -> (bool, String) {
    let base = ["--home", &home.to_string_lossy(), "--listen", "10.33.0.1:3333", "--no-default-sources", "--no-nearby", "--no-mainline"];
    // The home folder of a user of its own: the backup of a name is saved there.
    let user = user(home);
    let _ = std::fs::create_dir_all(&user);
    let out = Command::new(env!("CARGO_BIN_EXE_333-nano")).args(base).args(args).env("HOME", &user).output();
    // Without the binary there is nothing to test: say so.
    let out = out.unwrap_or_else(|e| panic!("333-nano did not run: {e}"));
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

/// The home folder of the user whose node's folder is `home`.
fn user(home: &Path) -> PathBuf {
    home.parent().unwrap_or(home).to_path_buf()
}

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join(".333-nano")
}

#[test]
fn begin_makes_a_network() {
    let scripture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../site/333.txt");
    let a = fresh("begin");
    let (ok, said) = nano(&a, &["begin", &scripture.to_string_lossy()]);
    assert!(ok && said.contains("Your name: 333"), "begin made a network: {said}");
    let name = said.lines().find_map(|l| l.strip_prefix("Your name: ")).unwrap_or_default();
    let settings = std::fs::read_to_string(a.join("settings")).unwrap_or_default();
    assert!(settings.contains(&format!("genesis {name}")), "its home runs that network: {settings}");
    let (ok, said) = nano(&a, &["begin", &scripture.to_string_lossy()]);
    assert!(!ok && said.contains("already has a name"), "a second network in one home is refused: {said}");
    let _ = std::fs::remove_dir_all(user(&a));
}

#[test]
fn join_makes_an_identity() {
    let b = fresh("join");
    let (ok, said) = nano(&b, &["join", "333a7c01d2e4f596@10.33.0.1:3333"]);
    assert!(ok && said.contains("Your name: 333"), "join made an identity: {said}");
    let way = std::fs::read_to_string(b.join("way")).unwrap_or_default();
    assert!(way.starts_with("direct ") && way.lines().count() == 1 && said.contains("IP address"), "it connects as was said, and says so: {way:?} {said}");
    let (ok, said) = nano(&b, &["join", "333a7c01d2e4f596@10.33.0.1:3333"]);
    assert!(!ok && said.contains("already has a name"), "a second identity is refused, not made: {said}");
    let _ = std::fs::remove_dir_all(user(&b));
}

/// What the user of a computer does with a backup, on the system this runs on:
/// it is saved outside the node's folder when the name is made, shown again,
/// moved, offered to `restore` once the folder is gone, and erased when asked.
#[cfg(not(feature = "lab"))]
#[test]
fn the_backup_is_saved_shown_moved_and_erased() {
    let home = fresh("backup");
    let made = nano(&home, &["join", "333a7c01d2e4f596@10.33.0.1:3333"]).1;
    let code = made.lines().find_map(|l| l.strip_prefix("Your backup: ")).unwrap_or_else(|| panic!("no backup shown: {made}")).to_string();
    let name = made.lines().find_map(|l| l.strip_prefix("Your name: ")).unwrap_or_else(|| panic!("no name shown: {made}")).to_string();
    let file = user(&home).join("333-backups").join(format!("{name}.txt"));
    let holds = |p: &Path| std::fs::read_to_string(p).is_ok_and(|t| t.contains(&code));
    assert!(holds(&file) && made.contains(&file.display().to_string()), "it is saved, and says where: {made}");
    assert!(!holds(&home.join("backup")), "the node's folder does not hold it");
    let (ok, said) = nano(&home, &["backup"]);
    assert!(ok && said.contains(&code), "it is shown again: {said}");
    let (ok, said) = nano(&home, &["backup", "keep", "folder"]);
    assert!(ok && holds(&home.join("backup")) && !file.exists(), "it moved to the node's folder: {said}");
    let (ok, said) = nano(&home, &["backup", "keep", "computer"]);
    assert!(ok && !holds(&home.join("backup")) && holds(&file), "and back: {said}");
    let away = home.with_extension("away");
    assert!(std::fs::rename(&home, &away).is_ok(), "the node's folder is gone");
    assert_eq!(nano(&home, &["backup", "list"]).1.trim(), name, "its name is offered to restore");
    let home_there = home.display().to_string();
    let (ok, said) = nano(&home, &["join", "333a7c01d2e4f596@10.33.0.1:3333"]);
    assert!(ok && said.contains(&name) && said.contains(&format!("--home {home_there} --direct restore")), "a new name says the old one can go on: {said}");
    assert!(std::fs::remove_dir_all(&home).is_ok());
    assert!(std::fs::rename(&away, &home).is_ok());
    let (ok, said) = nano(&home, &["backup", "keep", "none"]);
    assert!(ok && said.contains(&code) && !file.exists() && !holds(&home.join("backup")), "it is erased, shown a last time: {said}");
    let (ok, said) = nano(&home, &["backup"]);
    assert!(!ok && !said.contains(&code), "and is not on this computer: {said}");
    let _ = std::fs::remove_dir_all(user(&home));
}

/// A name search the window runs ends with the window: its input is the
/// window's, and when that closes (the window ended, however) the search stops
/// without making a name, so it never runs where nobody sees it. The window
/// starts it again when it opens (`333 Standard`, `entry::SEARCH`).
#[test]
fn a_search_ends_with_the_window_that_ran_it() {
    use std::io::Read;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let home = fresh("window");
    let base = ["--home", &home.to_string_lossy(), "--listen", "10.33.0.1:3333", "--no-default-sources", "--no-nearby", "--no-mainline"];
    let mut child = Command::new(env!("CARGO_BIN_EXE_333-nano"))
        .args(base)
        .args(["--threes", "15", "join", "333a7c01d2e4f596@10.33.0.1:3333"])
        .env("HOME", user(&home))
        .env("N333_WINDOW_INPUT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("333-nano did not run: {e}"));
    let started = Instant::now();
    while !home.join("naming").exists() && started.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(home.join("naming").exists(), "the search began");
    drop(child.stdin.take());
    let closed = Instant::now();
    let status = loop {
        if let Ok(Some(s)) = child.try_wait() {
            break s;
        }
        if closed.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            panic!("the search went on after its window closed");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut said = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut said);
    }
    assert!(!status.success(), "no name is made: {said}");
    assert!(!home.join("identities").exists() || std::fs::read_dir(home.join("identities")).is_ok_and(|mut d| d.next().is_none()), "no identity was saved");
    assert!(!home.join("naming").exists(), "nothing says a search runs");
    let _ = std::fs::remove_dir_all(user(&home));
}

/// A name runs more nodes and fewer (spec/stable.md 4.2): one more here, its own
/// name and all, listed after the first; taken away again with its files kept
/// beside; the first stays; a file makes one more on another computer, and
/// holds nothing the backup or the first node keeps for itself.
#[test]
fn nodes_are_added_listed_taken_away_and_copied() {
    let (home, there) = (fresh("nodes"), fresh("nodes-there"));
    let first = made(&nano(&home, &["join", "333a7c01d2e4f596@10.33.0.1:3333"]).1);
    let (ok, said) = nano(&home, &["node", "add"]);
    assert!(ok, "one more: {said}");
    let list = nano(&home, &["node", "list"]).1;
    let names: Vec<&str> = list.split_whitespace().filter(|w| w.len() == 64 && w.starts_with("333")).collect();
    let [a, second] = names[..] else { panic!("two nodes are listed: {list}") };
    assert!(a == first && second != first && said.contains(second), "the first one first: {list}");

    let (ok, said) = nano(&home, &["node", "remove", &first]);
    assert!(!ok && said.contains("the first node"), "the name itself stays: {said}");
    let (ok, said) = nano(&home, &["node", "remove", second]);
    assert!(ok && said.contains(second), "the other one goes: {said}");
    let list = nano(&home, &["node", "list"]).1;
    assert!(list.contains(&first) && !list.contains(second), "and is listed no more: {list}");
    assert!(std::fs::read_dir(home.join("removed-nodes")).is_ok_and(|mut d| d.next().is_some()), "its files are kept beside");
    assert!(!nano(&home, &["node", "remove", second]).0, "it is not there to take away twice");

    let file = user(&home).join("copy");
    let path = file.display().to_string();
    assert!(nano(&home, &["node", "copy", &path]).0 && !nano(&home, &["node", "copy", &path]).0, "written once, never over another file");
    let held: Vec<String> =
        std::fs::read_dir(user(&home).join("333-backups")).into_iter().flatten().flatten().filter_map(|f| std::fs::read_to_string(f.path()).ok()).collect();
    let text = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    assert!(held.iter().flat_map(|b| b.lines()).filter(|l| l.starts_with("333backup1")).all(|l| !text.contains(l)), "the file has no backup");
    let (ok, said) = nano(&there, &["--direct", "--node", &path, "join", "333a7c01d2e4f596@10.33.0.1:3333"]);
    assert!(ok && !said.contains("333backup1"), "another computer runs one more, and gets no backup: {said}");
    let one = nano(&there, &["node", "list"]).1;
    assert!(!one.contains(&first) && one.contains("333"), "a node with a name of its own: {one}");
    // Nothing of the network yet: there is nobody who would hear of a move.
    let (ok, said) = nano(&home, &["move"]);
    assert!(!ok && nano(&home, &["node", "list"]).1.contains(&first), "a name moves once its network is known: {said}");
    for h in [&home, &there] {
        let _ = std::fs::remove_dir_all(user(h));
    }
}

/// The name in what the nano said of making it.
fn made(said: &str) -> String {
    said.lines().find_map(|l| l.strip_prefix("Your name: ")).unwrap_or_else(|| panic!("no name shown: {said}")).to_string()
}
