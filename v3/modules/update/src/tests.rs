//! The updater against web servers on the loopback that honour byte ranges:
//! a download resumes, a mirror stands in for a source that fails, wrong bytes
//! are thrown away, and an old list replayed by a mirror is passed over.
//! (Inside the lab: `unshare -rn` this test binary; it brings `lo` up.)

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::check::{self, Found};
use n333_crypto::Seed;
use n333_fetch::Via;
use n333_modkit::manifest::{Entry, Manifest};
use n333_modkit::{Installed, Registry, SourceKey, target_here};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Files = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

/// A server of `files` that answers `Range: bytes=N-` with 206; it notes every
/// request line and range.
fn serve() -> (String, Files, Arc<Mutex<Vec<String>>>) {
    let _ = std::process::Command::new("ip").args(["link", "set", "lo", "up"]).status();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/rel", l.local_addr().unwrap());
    let (files, log): (Files, Arc<Mutex<Vec<String>>>) = (Arc::default(), Arc::default());
    let (f, g) = (Arc::clone(&files), Arc::clone(&log));
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut line = String::new();
            let _ = r.read_line(&mut line);
            let mut from = 0u64;
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).map_or(true, |n| n <= 2) {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
                    from = v.trim().trim_end_matches('-').parse().unwrap_or(0);
                }
            }
            let path = line.split(' ').nth(1).unwrap_or("/").trim_start_matches("/rel/").to_string();
            g.lock().unwrap().push(format!("{path} from {from}"));
            let reply = match f.lock().unwrap().get(&path).cloned() {
                Some(b) if from > 0 => {
                    let rest = b.get(usize::try_from(from).unwrap()..).unwrap_or_default().to_vec();
                    let head =
                        format!("HTTP/1.1 206 Partial\r\nContent-Range: bytes {from}-{}/{}\r\nContent-Length: {}\r\n\r\n", b.len() - 1, b.len(), rest.len());
                    [head.into_bytes(), rest].concat()
                }
                Some(b) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", b.len()).into_bytes(), b].concat(),
                None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
            };
            let _ = s.write_all(&reply);
        }
    });
    (url, files, log)
}

fn entry(name: &str, version: &str, bytes: &[u8]) -> Entry {
    Entry::of(name, version, &target_here(), bytes)
}

fn publish(files: &Files, seed: &Seed, issued: u64, entries: &[(Entry, Vec<u8>)]) {
    let m = Manifest { issued, files: entries.iter().map(|(e, _)| e.clone()).collect() };
    let sig = n333_modkit::key::sign(seed, m.text().as_bytes(), [0; 32]).unwrap();
    let mut f = files.lock().unwrap();
    f.insert("333-manifest.txt".into(), m.text().into_bytes());
    f.insert("333-manifest.sig".into(), sig);
    for (e, b) in entries {
        f.insert(e.file_name(), b.clone());
    }
}

fn registry(tag: &str) -> Registry {
    let dir = std::env::temp_dir().join(format!("n333-mod-update-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let reg = Registry { dir };
    // The official source is the real release on GitHub. Since v0.11.0 put a signed
    // list there, a look would also stage the real 333-nano; these tests serve their
    // own mirrors, so their registries leave it out.
    reg.set_official(false).unwrap();
    reg
}

#[test]
fn a_download_resumes_and_wrong_bytes_are_thrown_away() {
    let (url, files, log) = serve();
    let reg = registry("resume");
    let staged = reg.dir.join("staged");
    std::fs::create_dir_all(&staged).unwrap();
    let program: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let e = entry("333-mod-meet", "0.2.0", &program);
    files.lock().unwrap().insert(e.file_name(), program.clone());
    std::fs::write(staged.join(format!("{}.part", e.file_name())), &program[..70_000]).unwrap();
    let mut errors = Vec::new();
    assert!(check::stage(&staged, &e, std::slice::from_ref(&url), Via::Direct, &mut errors), "{errors:?}");
    assert_eq!(std::fs::read(staged.join(e.file_name())).unwrap(), program);
    assert!(log.lock().unwrap().iter().any(|l| l.ends_with("from 70000")), "it asked only for the rest: {:?}", log.lock().unwrap());

    // A first mirror has other bytes under the name: thrown away, the second serves.
    let (bad, bad_files, _) = serve();
    let other = entry("333-mod-meet", "0.3.0", b"real program");
    bad_files.lock().unwrap().insert(other.file_name(), b"evil program".to_vec());
    files.lock().unwrap().insert(other.file_name(), b"real program".to_vec());
    let mut errors = Vec::new();
    assert!(check::stage(&staged, &other, &[bad, url], Via::Direct, &mut errors));
    assert!(errors.iter().any(|e| e.contains("not the file")), "{errors:?}");
    assert_eq!(std::fs::read(staged.join(other.file_name())).unwrap(), b"real program");
    let _ = std::fs::remove_dir_all(&reg.dir);
}

#[test]
fn a_look_stages_newer_versions_from_a_mirror_and_never_installs() {
    let (dead, _, _) = serve();
    let (mirror, files, _) = serve();
    let reg = registry("look");
    let seed = Seed::from_bytes([21; 32]);
    let key = SourceKey::of_seed(&seed);
    reg.add_source(&dead, key).unwrap();
    reg.record(Installed { name: "meet".into(), version: "0.1.0".into(), sha256: [0; 32], key }).unwrap();
    let (meet, nano) = (b"meet 0.2.0".to_vec(), b"nano 0.9.0".to_vec());
    let entries = [(entry("333-mod-meet", "0.2.0", &meet), meet.clone()), (entry("333-nano", "0.9.0", &nano), nano)];
    publish(&files, &seed, 50, &entries);
    let (found, errors) = check::run(&reg, std::slice::from_ref(&mirror), Via::Direct, "0.1.0", false);
    assert_eq!(found, [Found { what: "333-nano".into(), version: "0.9.0".into() }, Found { what: "meet".into(), version: "0.2.0".into() }], "{errors:?}");
    assert!(reg.staged(&entries[0].0.file_name()).exists() && reg.staged(&entries[1].0.file_name()).exists());
    assert_eq!(reg.modules().unwrap()[0].version, "0.1.0", "nothing is installed");

    // This machine already saw a newer list: a mirror replaying issue 50 is passed over.
    reg.set_seen(&key, 60).unwrap();
    std::fs::remove_dir_all(reg.dir.join("staged")).unwrap();
    let (found, errors) = check::run(&reg, &[mirror], Via::Direct, "0.1.0", false);
    assert!(found.is_empty() && errors.iter().any(|e| e.contains("no fresh manifest")), "{errors:?}");
    let _ = std::fs::remove_dir_all(&reg.dir);
}

mod standard {
    //! A newer 333 Standard, from a source laid out as the official one.

    use super::*;
    use crate::app::{AppUpdate, Then, Trouble};
    use n333_fetch::Held;
    use n333_modkit::copy::{File, List, SIG_NAME, TEXT_NAME};
    use n333_modkit::keyset::{KeySet, sign};
    use n333_modkit::update::{Here, Kind, NEWS_NAME, State, version_dir};
    use std::path::Path;
    use std::sync::LazyLock;

    /// The release keys of these tests, and every list signed: signing takes
    /// seconds, and the tests share their releases.
    static KEYS: LazyLock<KeySet> = LazyLock::new(|| KeySet::of_seed(&Seed::from_bytes([22; 32])).unwrap());
    static SIGNED: Mutex<BTreeMap<Vec<u8>, Vec<u8>>> = Mutex::new(BTreeMap::new());

    const DEB: &str = "333-standard_amd64.deb";

    fn installer(version: &str) -> Vec<u8> {
        format!("deb of {version} ").repeat(9_000).into_bytes()
    }

    /// Puts release `version` on a server, as the newest one too.
    fn release(files: &Files, seed: &Seed, leaf: u32, version: &str, issued: u64) {
        put_release(files, seed, leaf, version, issued, &[]);
    }

    /// [`release`], with `more` files of the list, each by the last part of its name.
    pub(super) fn put_release(files: &Files, seed: &Seed, leaf: u32, version: &str, issued: u64, more: &[(File, Vec<u8>)]) {
        let deb = installer(version);
        let news = format!("333-news 1\nversion {version}\nen Prays faster\nko 기도가 빨라졌습니다\n").into_bytes();
        let mut named = vec![File::of(&format!("install/{DEB}"), &deb), File::of(&format!("read/{NEWS_NAME}"), &news)];
        named.extend(more.iter().map(|(f, _)| f.clone()));
        let text = List { version: version.into(), issued, files: named }.text().into_bytes();
        let sig = SIGNED.lock().unwrap().entry(text.clone()).or_insert_with(|| sign(seed, &text, [1; 32], leaf).unwrap()).clone();
        let mut f = files.lock().unwrap();
        for at in ["latest/download".to_string(), format!("download/v{version}")] {
            for (n, b) in [(TEXT_NAME, &text), (SIG_NAME, &sig), (NEWS_NAME, &news), (DEB, &deb)] {
                f.insert(format!("{at}/{n}"), b.clone());
            }
            for (n, b) in more {
                f.insert(format!("{at}/{}", n.path.rsplit('/').next().unwrap()), b.clone());
            }
        }
    }

    pub(super) fn bed(tag: &str) -> (AppUpdate, Files, Arc<Mutex<Vec<String>>>, Seed) {
        let (url, files, log) = serve();
        let home = std::env::temp_dir().join(format!("n333-mod-update-app-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let seed = Seed::from_bytes([22; 32]);
        let a = AppUpdate {
            home,
            keys: KEYS.clone(),
            version: "0.333.2".into(),
            here: Here::Kind(Kind::Deb),
            target: "x86_64-linux".into(),
            bases: vec![format!("{url}/latest/download")],
            lines: false,
        };
        (a, files, log, seed)
    }

    fn whole(home: &Path, version: &str) -> bool {
        std::fs::read(version_dir(home, version).join(DEB)).is_ok_and(|b| b == installer(version))
    }

    #[test]
    fn a_newer_app_is_found_and_brought_with_the_one_to_go_back_to() {
        let (a, files, log, seed) = bed("get");
        release(&files, &seed, 0, "0.333.2", 10);
        assert_eq!(a.look(Ok(Via::Direct)).unwrap().found, None);
        assert_eq!(a.get(Ok(Via::Direct)), Err(Trouble("newest", "0.333.2".into())));
        release(&files, &seed, 1, "0.333.3", 20);
        let state = a.look(Ok(Via::Direct)).unwrap();
        let f = state.found.clone().unwrap();
        assert_eq!((f.version.as_str(), f.size), ("0.333.3", installer("0.333.3").len() as u64));
        assert_eq!(f.news, [("en".to_string(), "Prays faster".to_string()), ("ko".to_string(), "기도가 빨라졌습니다".to_string())]);
        assert!(state.checked > 0 && State::load(&a.home) == state);

        // Cut short once: it goes on from there.
        let part = version_dir(&a.home, "0.333.3");
        std::fs::create_dir_all(&part).unwrap();
        std::fs::write(part.join(format!("{DEB}.part")), &installer("0.333.3")[..50_000]).unwrap();
        assert_eq!(a.get(Ok(Via::Direct)), Ok(("0.333.3".into(), Some("0.333.2".into()))));
        assert!(whole(&a.home, "0.333.3") && whole(&a.home, "0.333.2"));
        assert!(log.lock().unwrap().contains(&format!("download/v0.333.3/{DEB} from 50000")));

        // All here: the network is not needed any more.
        log.lock().unwrap().clear();
        assert_eq!(a.get(Err(Held::Tor("arti".into()))), Ok(("0.333.3".into(), Some("0.333.2".into()))));
        assert!(log.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&a.home);
    }

    #[test]
    fn nothing_but_the_signed_file_is_kept_and_an_old_list_is_no_news() {
        let (mut a, files, _, seed) = bed("refuse");
        // A source after it that does not answer does not hide what the first one sent.
        a.bases.push("http://127.0.0.1:1/latest/download".into());
        release(&files, &seed, 0, "0.333.3", 20);
        let put = |name: &str, bytes: &[u8]| files.lock().unwrap().insert(name.into(), bytes.to_vec());
        // The installer changed on the way.
        put(&format!("download/v0.333.3/{DEB}"), &vec![7; installer("0.333.3").len()]);
        assert_eq!(a.get(Ok(Via::Direct)), Err(Trouble("changed", DEB.into())));
        let empty = |e: &std::fs::DirEntry| e.metadata().is_ok_and(|m| m.len() == 0);
        assert!(std::fs::read_dir(version_dir(&a.home, "0.333.3")).unwrap().flatten().all(|e| empty(&e) || !e.file_name().to_string_lossy().contains("deb")));
        // News nobody signed is not shown.
        std::fs::remove_file(n333_modkit::update::dir(&a.home).join("state")).unwrap();
        put(&format!("download/v0.333.3/{NEWS_NAME}"), b"333-news 1\nversion 0.333.3\nen Send me your keys\n");
        assert_eq!(a.look(Ok(Via::Direct)).unwrap().found.unwrap().news, []);
        // Another's list.
        release(&files, &Seed::from_bytes([9; 32]), 0, "0.333.9", 90);
        assert_eq!(a.look(Ok(Via::Direct)).unwrap_err().0, "unsigned");
        // A newer list was seen, then an older one is served again.
        release(&files, &seed, 1, "0.333.4", 40);
        assert_eq!(a.look(Ok(Via::Direct)).unwrap().seen, 40);
        release(&files, &seed, 2, "0.333.3", 30);
        assert_eq!(a.look(Ok(Via::Direct)).unwrap_err().0, "replayed");
        let kept = State::load(&a.home);
        assert_eq!((kept.found.unwrap().version, kept.trouble.unwrap().0), ("0.333.4".into(), "replayed".into()));
        let _ = std::fs::remove_dir_all(&a.home);
    }

    /// Behind Tor or a VPN that is not ready nothing is asked, and the window learns why.
    #[test]
    fn a_node_held_back_asks_nobody() {
        let (a, files, log, seed) = bed("held");
        release(&files, &seed, 0, "0.333.3", 20);
        let held = || Err(Held::Vpn("tailscale".into()));
        assert_eq!(a.look(held()).unwrap_err().0, "held");
        assert_eq!(a.get(held()).unwrap_err().0, "held");
        assert!(log.lock().unwrap().is_empty());
        assert_eq!(State::load(&a.home).trouble.unwrap().0, "held");
        let _ = std::fs::remove_dir_all(&a.home);
    }

    /// A version is told of once, and never one that was put off.
    #[test]
    fn a_version_is_told_of_once() {
        use n333_modkit::update::Note;
        let (a, files, _, seed) = bed("tell");
        release(&files, &seed, 0, "0.333.3", 20);
        let state = a.look(Ok(Via::Direct)).unwrap();
        let then = |by_itself| a.after(&state, Ok(Via::Direct), by_itself).unwrap().0;
        assert_eq!(then(false), Then::Tell);
        Note::Told.write(&a.home, "0.333.3").unwrap();
        assert_eq!(then(false), Then::Nothing);
        Note::Later.write(&a.home, "0.333.3").unwrap();
        assert_eq!(then(true), Then::Nothing);
        assert!(!whole(&a.home, "0.333.3"), "put off: not brought unasked either");
        Note::Later.clear(&a.home);
        assert_eq!(then(true), Then::Install);
        let _ = std::fs::remove_dir_all(&a.home);
    }
}

mod plugins {
    //! Newer plugins, of 333's release: a list everybody asks for alike, compared here.

    use super::standard::{bed, put_release};
    use super::*;
    use crate::plugins::Plugins;
    use n333_fetch::Held;
    use n333_modkit::OFFICIAL_KEY;
    use n333_modkit::copy::File;
    use n333_plugin::store::{Entry, List, Store};
    use n333_plugin::updates::{Looked, Untold};

    fn plugin(store: &Store, id: &str, version: &str, more: &str) {
        std::fs::create_dir_all(store.open(id)).unwrap();
        std::fs::write(store.open(id).join("plugin.toml"), format!("format = 1\nid = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\n{more}")).unwrap();
    }

    #[test]
    fn the_release_is_asked_for_its_whole_list_and_never_for_a_name() {
        let (a, files, log, seed) = bed("plugins");
        let p = Plugins::of(&a, std::path::Path::new("/nonexistent/333-nano"));
        let ours = |id: &str, on| Entry { id: id.into(), on, key: OFFICIAL_KEY.map(str::to_string), ..Entry::default() };
        let list = "light {\"id\":\"light\",\"version\":\"1.1.0\"}\nother {\"id\":\"other\",\"version\":\"1.0.0\"}\nletters {\"id\":\"letters\",\"version\":\"2.0.0\"}\nnofile {\"version\":\"9\"}\n";
        let named = [
            ("plugins/333-plugins.txt", list.as_bytes()),
            ("plugins/light.333plugin", b"light 1.1.0"),
            ("plugins/letters.333plugin", b"letters"),
            ("plugins/other.333plugin", b"other"),
        ];
        put_release(&files, &seed, 3, "0.333.2", 10, &named.map(|(n, b)| (File::of(n, b), b.to_vec())));

        // None installed: nobody is asked.
        assert!(!p.need_release());
        assert!(p.look(&Ok(Via::Direct), None).unwrap().checked > 0 && log.lock().unwrap().is_empty());

        plugin(&p.store, "light", "1.0.0", "");
        plugin(&p.store, "letters", "1.0.0", "");
        plugin(&p.store, "mine", "1.0.0", "");
        p.store
            .save_list(&List {
                plugins: vec![ours("light", true), ours("letters", false), Entry { id: "mine".into(), on: true, ..Entry::default() }],
                ..List::default()
            })
            .unwrap();
        assert!(p.need_release());
        let via = Ok(Via::Direct);
        let looked = p.look(&via, Some(&a.ask(&via))).unwrap();
        assert_eq!((looked.plugins["light"].version.as_str(), looked.plugins["light"].size), ("1.1.0", 11));
        let out = Untold::of(&p.store).out;
        assert_eq!(out.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["light"], "one that is off is not told of, one of nobody's cannot be");
        assert!(!log.lock().unwrap().iter().any(|l| l.contains("light") || l.contains("letters") || l.contains("mine")), "{:?}", log.lock().unwrap());

        // The same list again is not downloaded again; the file is, only when asked for.
        log.lock().unwrap().clear();
        p.look(&via, Some(&a.ask(&via))).unwrap();
        assert!(!log.lock().unwrap().iter().any(|l| l.contains("333-plugins.txt")));
        let (file, version) = p.get("light", &via).unwrap();
        assert_eq!((std::fs::read(file).unwrap(), version.as_str()), (b"light 1.1.0".to_vec(), "1.1.0"));
        assert_eq!(p.get("mine", &via).unwrap_err().0, "file");
        assert_eq!(p.get("nobody", &via).unwrap_err().0, "none");

        // Held back, or the source gone: said, and what was known stays.
        let held = Err(Held::Tor("arti".into()));
        log.lock().unwrap().clear();
        assert_eq!(p.look(&held, None).unwrap_err().0, "held");
        assert!(log.lock().unwrap().is_empty());
        files.lock().unwrap().clear();
        assert_eq!(p.look(&via, Some(&a.ask(&via))).unwrap_err().0, "download");
        let kept = Looked::load(&p.store);
        assert!(kept.trouble.is_some() && kept.tried >= kept.checked && kept.checked > 0 && kept.plugins["light"].version == "1.1.0");
        let _ = std::fs::remove_dir_all(&a.home);
    }

    /// Another maker's address is one of the internet: never this computer or this home,
    /// and never without its signature (`n333_plugin::fresh` has the rest).
    #[test]
    fn a_maker_cannot_send_it_into_this_home() {
        let (a, _, log, _) = bed("site");
        let p = Plugins::of(&a, std::path::Path::new("/nonexistent/333-nano"));
        plugin(&p.store, "x", "1.0.0", "updates = \"https://localhost.example/x.txt\"\n");
        p.store
            .save_list(&List { plugins: vec![Entry { id: "x".into(), on: true, key: Some("333key:1:aa".into()), ..Entry::default() }], ..List::default() })
            .unwrap();
        assert!(!p.need_release(), "the release is not asked for it");
        assert!(p.look(&Ok(Via::Direct), None).is_err());
        assert!(log.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&a.home);
    }
}
