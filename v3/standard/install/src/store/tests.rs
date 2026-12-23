//! What an attacker who can write the folder handed over, but not the store, can
//! do: nothing but have a newer 333 installed.

use super::*;
use n333_crypto::Seed;
use n333_modkit::copy::File as Entry;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

const TARGET: &str = "x86_64-linux";
const RPM: &str = "333-standard-x86_64.rpm";

/// The release keys of these tests, and every list they signed: signing takes
/// seconds, and the tests share their releases.
static KEYS: LazyLock<KeySet> = LazyLock::new(|| KeySet::of_seed(&seed()).unwrap());
static SIGNED: Mutex<BTreeMap<String, Vec<u8>>> = Mutex::new(BTreeMap::new());

fn seed() -> Seed {
    Seed::from_bytes([3; 32])
}

fn signature(text: &str) -> Vec<u8> {
    let mut signed = SIGNED.lock().unwrap();
    let leaf = u32::try_from(signed.len()).unwrap();
    signed.entry(text.into()).or_insert_with(|| n333_modkit::keyset::sign(&seed(), text.as_bytes(), [1; 32], leaf).unwrap()).clone()
}

struct Bed {
    dir: PathBuf,
    keys: &'static KeySet,
}

impl Bed {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("n333-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self { dir, keys: &KEYS }
    }

    /// A folder with a signed release, as the updater downloads one.
    fn release(&self, version: &str, issued: u64) -> PathBuf {
        let dir = self.dir.join(format!("{version}-{issued}"));
        std::fs::create_dir_all(&dir).unwrap();
        let rpm = format!("rpm of {version}");
        let deb = format!("deb of {version}");
        let files = vec![Entry::of("install/333-standard-x86_64.rpm", rpm.as_bytes()), Entry::of("install/333-standard_amd64.deb", deb.as_bytes())];
        let text = List { version: version.into(), issued, files }.text();
        std::fs::write(dir.join(SIG_NAME), signature(&text)).unwrap();
        std::fs::write(dir.join(TEXT_NAME), text).unwrap();
        std::fs::write(dir.join(RPM), rpm).unwrap();
        std::fs::write(dir.join("333-standard_amd64.deb"), deb).unwrap();
        dir
    }

    fn store(&self) -> PathBuf {
        self.dir.join("store")
    }

    fn put(&self, version: &str, new: &Path, old: Option<&Path>, sys: &System) -> Result<String, Trouble> {
        let store = self.store();
        let m = Machine { store: &store, version, kind: Kind::Rpm, target: TARGET, keys: self.keys };
        m.put(new, old, &mut Hands { install: &mut |f| sys.install(f), works: &mut |v| sys.works(v), whole: &mut |_| !sys.half.get() })
    }

    fn back(&self, version: &str, sys: &System) -> Result<String, Trouble> {
        let store = self.store();
        let m = Machine { store: &store, version, kind: Kind::Rpm, target: TARGET, keys: self.keys };
        m.back(&mut Hands { install: &mut |f| sys.install(f), works: &mut |v| sys.works(v), whole: &mut |_| !sys.half.get() })
    }
}

impl Drop for Bed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A system that installs whatever bytes it is given.
#[derive(Default)]
struct System {
    /// The bytes of each installer that ran, in order.
    ran: RefCell<Vec<String>>,
    /// Versions that do not run here.
    broken: Vec<&'static str>,
    /// Versions its installer refuses.
    refuses: Vec<&'static str>,
    /// Whether the last change was cut short, until an installer runs whole.
    half: std::cell::Cell<bool>,
    /// Done as each installer starts: what somebody does at the worst moment.
    meanwhile: Option<Box<dyn Fn()>>,
}

impl System {
    fn install(&self, file: &Path) -> Result<(), Trouble> {
        if let Some(f) = &self.meanwhile {
            f();
        }
        let bytes = std::fs::read_to_string(file).unwrap();
        if self.refuses.iter().any(|v| bytes.ends_with(v)) {
            return Err(Trouble::Manager("nothing provides it".into()));
        }
        self.ran.borrow_mut().push(bytes);
        self.half.set(false);
        Ok(())
    }

    fn works(&self, version: &str) -> bool {
        self.ran.borrow().last().is_none_or(|b| b.ends_with(version)) && !self.broken.contains(&version)
    }

    fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }
}

fn refused(r: Refused) -> Result<String, Trouble> {
    Err(Trouble::Refused(r))
}

#[test]
fn a_newer_release_goes_in_and_the_one_before_comes_back() {
    let b = Bed::new("put");
    let (old, new) = (b.release("0.333.2", 10), b.release("0.333.3", 20));
    let sys = System::default();
    assert_eq!(b.put("0.333.2", &new, Some(&old), &sys), Ok("0.333.3".into()));
    assert_eq!(b.back("0.333.3", &sys), Ok("0.333.2".into()));
    assert_eq!(b.back("0.333.2", &sys), Err(Trouble::NoPrevious));
    assert_eq!(b.put("0.333.2", &new, None, &sys), Ok("0.333.3".into()), "and forward again");
    assert_eq!(sys.ran(), ["rpm of 0.333.3", "rpm of 0.333.2", "rpm of 0.333.3"]);
}

#[test]
fn nothing_but_a_newer_signed_installer_of_this_system_ever_runs() {
    let b = Bed::new("refuse");
    let (old, new) = (b.release("0.333.2", 10), b.release("0.333.3", 20));
    let sys = System::default();
    let changed = |f: &dyn Fn(&Path)| {
        let d = b.dir.join("changed");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for e in std::fs::read_dir(&new).unwrap().flatten() {
            std::fs::copy(e.path(), d.join(e.file_name())).unwrap();
        }
        f(&d);
        b.put("0.333.2", &d, Some(&old), &sys)
    };
    let not_it = || refused(Refused::Changed(RPM.into()));
    let put = |d: &Path, name: &str, bytes: &[u8]| std::fs::write(d.join(name), bytes).unwrap();

    assert_eq!(changed(&|d| put(d, RPM, b"rpm of 0.333")), not_it(), "cut short");
    assert_eq!(changed(&|d| put(d, RPM, b"rpm of 0.333.4")), not_it(), "changed");
    assert_eq!(changed(&|d| put(d, RPM, b"rpm of 0.333.3 and more")), not_it(), "longer");
    assert_eq!(changed(&|d| put(d, RPM, b"deb of 0.333.3")), not_it(), "another system's file under this one's name");
    let text = std::fs::read_to_string(new.join(TEXT_NAME)).unwrap();
    assert_eq!(changed(&|d| put(d, TEXT_NAME, text.replace("version 0.333.3", "version 0.333.4").as_bytes())), refused(Refused::Unsigned));
    let theirs = Entry::of("install/333-standard-x86_64.rpm", b"evil");
    let own_list = List { version: "0.333.9".into(), issued: 99, files: vec![theirs] }.text();
    assert_eq!(
        changed(&|d| {
            put(d, RPM, b"evil");
            put(d, TEXT_NAME, own_list.as_bytes());
        }),
        refused(Refused::Unsigned),
        "a list of their own"
    );
    let sig = std::fs::read(new.join(SIG_NAME)).unwrap();
    let mut parts = n333_modkit::keyset::decode(&sig).unwrap();
    parts.pop();
    assert_eq!(changed(&|d| put(d, SIG_NAME, &n333_modkit::keyset::encode(&parts).unwrap())), refused(Refused::Unsigned), "two of the three keys");
    #[cfg(unix)]
    assert!(
        matches!(
            changed(&|d| {
                std::fs::rename(d.join(RPM), d.join("aside")).unwrap();
                std::os::unix::fs::symlink(d.join("aside"), d.join(RPM)).unwrap();
            }),
            Err(Trouble::Refused(Refused::Files(_)))
        ),
        "a link"
    );

    assert_eq!(b.put("0.333.3", &old, None, &sys), refused(Refused::Older("0.333.2".into())), "an older release, signed as it is");
    assert_eq!(b.put("0.333.3", &new, None, &sys), refused(Refused::Older("0.333.3".into())), "the same one");
    assert_eq!(b.put("0.333.10", &new, None, &sys), refused(Refused::Older("0.333.3".into())), "numbers, not letters");
    assert!(sys.ran().is_empty(), "none of it reached the system's installer");
}

#[test]
fn a_release_older_than_the_newest_seen_is_not_an_update() {
    let b = Bed::new("replay");
    let (two, three, four) = (b.release("0.333.2", 10), b.release("0.333.3", 20), b.release("0.333.4", 30));
    let sys = System::default();
    assert_eq!(b.put("0.333.2", &four, Some(&two), &sys), Ok("0.333.4".into()));
    assert_eq!(b.back("0.333.4", &sys), Ok("0.333.2".into()));
    assert_eq!(b.put("0.333.2", &three, None, &sys), refused(Refused::Replayed), "0.333.3 is newer than what runs, and older than what is known");
    assert_eq!(b.put("0.333.2", &four, None, &sys), Ok("0.333.4".into()));
}

#[test]
fn what_runs_is_what_was_checked_however_the_file_is_swapped() {
    let b = Bed::new("swap");
    let (old, new) = (b.release("0.333.2", 10), b.release("0.333.3", 20));
    let (theirs, folder) = (new.join(RPM), new.clone());
    // The moment the installer starts, long after the check, the file handed over
    // is replaced, and then the whole folder.
    let sys = System {
        meanwhile: Some(Box::new(move || {
            let _ = std::fs::write(&theirs, "evil");
            let _ = std::fs::rename(&folder, folder.with_extension("gone"));
            let _ = std::fs::create_dir_all(&folder);
            let _ = std::fs::write(folder.join(RPM), "evil");
        })),
        ..System::default()
    };
    assert_eq!(b.put("0.333.2", &new, Some(&old), &sys), Ok("0.333.3".into()));
    assert_eq!(sys.ran(), ["rpm of 0.333.3"]);
    assert_eq!(std::fs::read_to_string(b.store().join("current").join(RPM)).unwrap(), "rpm of 0.333.3");
}

/// The same with somebody writing the file over and over from another thread:
/// whichever bytes are read, only the signed ones run.
#[test]
fn a_file_written_all_the_while_is_installed_whole_or_not_at_all() {
    let b = Bed::new("race");
    let (old, new) = (b.release("0.333.2", 10), b.release("0.333.3", 20));
    let sys = System::default();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut taken = 0;
    std::thread::scope(|s| {
        s.spawn(|| {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = std::fs::write(new.join(RPM), "evil of 0.33.3");
                let _ = std::fs::write(new.join(RPM), "rpm of 0.333.3");
            }
        });
        for _ in 0..40 {
            match b.put("0.333.2", &new, Some(&old), &sys) {
                Ok(_) => taken += 1,
                Err(e) => assert_eq!(e, Trouble::Refused(Refused::Changed(RPM.into()))),
            }
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    assert_eq!(sys.ran().len(), taken);
    std::fs::write(new.join(RPM), "rpm of 0.333.3").unwrap();
    assert_eq!(b.put("0.333.2", &new, Some(&old), &sys), Ok("0.333.3".into()), "left alone it goes in");
    assert!(sys.ran().iter().all(|r| r == "rpm of 0.333.3"), "{:?}", sys.ran());
}

#[cfg(unix)]
#[test]
fn nobody_else_can_write_the_store() {
    use std::os::unix::fs::MetadataExt;
    let b = Bed::new("modes");
    let (old, new) = (b.release("0.333.2", 10), b.release("0.333.3", 20));
    let sys = System::default();
    b.put("0.333.2", &new, Some(&old), &sys).unwrap();
    let mut todo = vec![b.store()];
    while let Some(p) = todo.pop() {
        let m = std::fs::symlink_metadata(&p).unwrap();
        assert_eq!(m.mode() & 0o022, 0, "{}", p.display());
        if m.is_dir() {
            todo.extend(std::fs::read_dir(&p).unwrap().flatten().map(|e| e.path()));
        }
    }
}

#[test]
fn a_version_that_does_not_run_here_gives_way_to_the_one_before() {
    let b = Bed::new("unfit");
    let (old, new) = (b.release("0.333.2", 10), b.release("0.333.3", 20));
    let sys = System { broken: vec!["0.333.3"], ..System::default() };
    assert_eq!(b.put("0.333.2", &new, Some(&old), &sys), Err(Trouble::Unfit("0.333.3".into())));
    assert_eq!(sys.ran(), ["rpm of 0.333.3", "rpm of 0.333.2"]);
    // The system's installer refused it: the one before was never away.
    let sys = System { refuses: vec!["0.333.3"], ..System::default() };
    assert_eq!(b.put("0.333.2", &new, Some(&old), &sys), Err(Trouble::Manager("nothing provides it".into())));
    assert!(sys.ran().is_empty());
}

#[test]
fn a_run_cut_short_is_put_right_by_the_next() {
    let b = Bed::new("cut");
    let (two, three, four) = (b.release("0.333.2", 10), b.release("0.333.3", 20), b.release("0.333.4", 30));
    let sys = System::default();
    b.put("0.333.2", &three, Some(&two), &sys).unwrap();
    // 0.333.4 went in, and the computer went off before the folders moved.
    let (store, was) = (b.store(), b.dir.join("was"));
    std::fs::create_dir_all(&was).unwrap();
    let m = Machine { store: &store, version: "0.333.3", kind: Kind::Rpm, target: TARGET, keys: b.keys };
    let r = m.release(&four).unwrap();
    m.lay("next", &r, &r.installer(&four).unwrap()).unwrap();
    assert_eq!(b.back("0.333.4", &sys), Ok("0.333.3".into()));
    // And before it went in.
    m.lay("next", &r, &r.installer(&four).unwrap()).unwrap();
    assert_eq!(b.put("0.333.3", &four, None, &sys), Ok("0.333.4".into()));
    assert_eq!(b.back("0.333.4", &sys), Ok("0.333.3".into()));
    // Half in: the same installer finishes it, a changed one does not, and the way
    // back stays.
    sys.half.set(true);
    assert_eq!(b.put("0.333.4", &three, None, &sys), refused(Refused::Older("0.333.3".into())));
    let ran = sys.ran().len();
    assert_eq!(b.put("0.333.4", &four, None, &sys), Ok("0.333.4".into()));
    assert_eq!(sys.ran().len(), ran + 1);
    assert_eq!(b.put("0.333.4", &four, None, &sys), refused(Refused::Older("0.333.4".into())), "whole again");
    assert_eq!(b.back("0.333.4", &sys), Ok("0.333.3".into()));
    // Two at once: the second waits for nobody and does nothing.
    let _held = m.hold().unwrap();
    assert_eq!(b.put("0.333.3", &four, None, &sys), Err(Trouble::Busy));
}

/// Nothing beyond the store and the installer is ever written, a node's home
/// least of all.
#[test]
fn a_nodes_home_is_not_touched() {
    let b = Bed::new("home");
    let home = b.dir.join("home/identities/me");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("seed"), "secret").unwrap();
    let (old, new) = (b.release("0.333.2", 10), b.release("0.333.3", 20));
    let sys = System::default();
    b.put("0.333.2", &new, Some(&old), &sys).unwrap();
    b.back("0.333.3", &sys).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(&b.dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["0.333.2-10", "0.333.3-20", "home", "store"]);
    assert_eq!(std::fs::read_to_string(home.join("seed")).unwrap(), "secret");
}
