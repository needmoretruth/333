//! The updater against web servers on the loopback that honour byte ranges:
//! a download resumes, a mirror stands in for a source that fails, wrong bytes
//! are thrown away, and an old list replayed by a mirror is passed over.
//! (Inside the lab: `unshare -rn` this test binary; it brings `lo` up.)

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::check::{self, Found};
use crate::http::Via;
use n333_crypto::Seed;
use n333_modkit::manifest::{Entry, Manifest, sha256};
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
    Entry { name: name.into(), version: version.into(), target: target_here(), size: bytes.len() as u64, sha256: sha256(bytes) }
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
    let (found, errors) = check::run(&reg, std::slice::from_ref(&mirror), Via::Direct, "0.1.0");
    assert_eq!(found, [Found { what: "333-nano".into(), version: "0.9.0".into() }, Found { what: "meet".into(), version: "0.2.0".into() }], "{errors:?}");
    assert!(reg.staged(&entries[0].0.file_name()).exists() && reg.staged(&entries[1].0.file_name()).exists());
    assert_eq!(reg.modules().unwrap()[0].version, "0.1.0", "nothing is installed");

    // This machine already saw a newer list: a mirror replaying issue 50 is passed over.
    reg.set_seen(&key, 60).unwrap();
    std::fs::remove_dir_all(reg.dir.join("staged")).unwrap();
    let (found, errors) = check::run(&reg, &[mirror], Via::Direct, "0.1.0");
    assert!(found.is_empty() && errors.iter().any(|e| e.contains("no fresh manifest")), "{errors:?}");
    let _ = std::fs::remove_dir_all(&reg.dir);
}
