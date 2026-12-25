//! What goes from a home and what stays.

#![allow(clippy::unwrap_used)]

use super::*;

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("n333-clear-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::canonicalize(d).unwrap()
}

fn put(home: &Path, files: &[&str]) {
    for f in files {
        let p = home.join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "net 1\n").unwrap();
    }
}

/// A file of every kind 333 makes in a home, as a run home had them.
const OURS: &[&str] = &[
    "settings",
    "settings.new",
    "backup",
    "way",
    "kill-switch",
    "prayers",
    "log",
    "log.old",
    "naming",
    "contacts",
    "standard",
    "standard-window",
    "standard-off",
    "standard-seen",
    "standard-job-backup-list.err",
    "identities/0",
    "identities/0.bridges",
    "identities/12.new",
    "journal/inception.log",
    "journal/leaves-1467.log.new",
    "journal/values/aa",
    "archive/chain.zst",
    "archive/half-12.zst.tmp",
    "archive/s3-key",
    "snapshot/manifest",
    "snapshot.new-41/x",
    "modules/installed",
    "modules/333-mod-arti-0.2.0",
    "modules/arti.log",
    "modules/arti/state/keys/a",
    "modules/arti/onion",
    "modules/gone.log",
    "modules/gone/its data",
    "modules/previous/installed",
    "modules/update/app/state",
    "plugins/list.toml",
    "plugins/data/dusk/x",
    "plugins/open/dusk/plugin.toml",
    "names/before",
    "names/1766000000/identities/0",
    "names/1766000000/modules/mail/keys",
    "names/1766000000-2/settings",
    "removed-nodes/333abc",
    "removed-nodes/333abc.bridges",
];

#[test]
fn everything_333_made_goes_and_the_folder_with_it() {
    let d = folder("all");
    let home = d.join("home");
    put(&home, OURS);
    let found = look(&home).unwrap();
    assert_eq!(found.left, Vec::<PathBuf>::new());
    assert_eq!(found.size, 6 * u64::try_from(OURS.len()).unwrap());
    assert_eq!(clear(&home, &[]).unwrap(), Vec::<PathBuf>::new());
    assert!(!home.exists());
    assert_eq!(look(&home), Err(Fault::Nothing));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn what_a_person_put_there_stays_and_is_named() {
    let d = folder("own");
    let home = d.join("home");
    put(&home, OURS);
    let own = [
        "letter.odt",
        "photos/a.jpg",
        "identities/notes.txt",
        "modules/my programs/a",
        "archive/book.pdf",
        "names/friends.txt",
        "plugins/mine.txt",
        "journal/diary",
    ];
    put(&home, &own);
    let left = clear(&home, &[]).unwrap();
    for f in own {
        assert!(home.join(f).exists(), "{f} went");
        assert!(left.iter().any(|l| home.join(f).starts_with(l)), "{f} was not said to stay");
    }
    for f in OURS {
        assert!(!home.join(f).exists(), "{f} stayed");
    }
    assert!(!pending(&home), "done");
    fs::remove_dir_all(d).unwrap();
}

#[cfg(unix)]
#[test]
fn a_link_goes_and_where_it_leads_stays() {
    use std::os::unix::fs::symlink;
    let d = folder("links");
    let (home, out) = (d.join("home"), d.join("out"));
    put(&home, &["settings", "modules/arti/state/a"]);
    put(&out, &["archive/chain.zst", "log", "deep/x"]);
    symlink(out.join("archive"), home.join("archive")).unwrap();
    symlink(out.join("log"), home.join("log")).unwrap();
    symlink(out.join("deep"), home.join("modules/arti/state/deep")).unwrap();
    let left = clear(&home, &[]).unwrap();
    assert!(!home.exists());
    assert!(["archive/chain.zst", "log", "deep/x"].iter().all(|f| out.join(f).is_file()));
    assert!(left.contains(&out.join("archive")) && left.contains(&out.join("log")), "{left:?}");
    // A home that is a link itself: emptied, and the link still leads there.
    put(&out, &["home/settings", "home/identities/0", "home/mine"]);
    symlink(out.join("home"), &home).unwrap();
    assert_eq!(clear(&home, &[]).unwrap(), [out.join("home/mine")]);
    assert!(fs::symlink_metadata(&home).unwrap().is_symlink() && !out.join("home/settings").exists());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_folder_that_is_no_home_is_refused() {
    let d = folder("wrong");
    put(&d, &["settings/x", "log", "names"]);
    // Looked at only: were the refusal ever wrong, a test must not be what finds out.
    let refused = |p: &Path| matches!(look(p), Err(Fault::NotAHome(_)));
    assert!(refused(&d), "a folder of somebody else, though it has names 333 uses");
    assert!(refused(Path::new("")) && refused(Path::new("/")) && refused(Path::new("home")) && refused(Path::new("..")));
    if let Some(own) = os::user_home() {
        assert!(refused(&own), "the user's own folder");
        assert!(own.parent().is_none_or(refused));
    }
    assert!(d.join("log").is_file());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn one_cut_short_is_gone_on_with() {
    let d = folder("cut");
    let home = d.join("home");
    put(&home, OURS);
    fs::write(home.join(MARK), format!("{FIRST_LINE}\n")).unwrap();
    // As the power went after the first few.
    for f in ["settings", "way", "modules/installed", "identities/0"] {
        fs::remove_file(home.join(f)).unwrap();
    }
    assert!(pending(&home));
    assert_eq!(resume(&home).unwrap(), Vec::<PathBuf>::new());
    assert!(!home.exists());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn how_the_home_connects_goes_after_its_names() {
    let d = folder("order");
    put(&d, OURS);
    let found = look(&d).unwrap();
    let at = |f: &str| found.ours.iter().position(|p| *p == d.join(f)).unwrap();
    assert!(at("identities/0") < at("settings") && at("modules/arti") < at("settings") && at("settings") < at("way"));
    fs::remove_dir_all(d).unwrap();
}
