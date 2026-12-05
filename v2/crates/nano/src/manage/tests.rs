//! The manager against a source served over HTTP on the loopback, with the
//! machine's curl or wget, the way a user meets it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::*;
use n333_crypto::Seed;
use n333_modkit::manifest::Manifest;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Files = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

/// A web server on the loopback that serves `files` by path.
fn serve() -> (String, Files) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/rel", l.local_addr().unwrap());
    let files: Files = Arc::default();
    let shared = Arc::clone(&files);
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut line = String::new();
            let mut r = BufReader::new(s.try_clone().unwrap());
            if r.read_line(&mut line).is_err() {
                continue;
            }
            // The headers end at an empty line.
            while r.read_line(&mut String::new()).is_ok_and(|n| n > 2) {}
            let path = line.split(' ').nth(1).unwrap_or("/").trim_start_matches("/rel/").to_string();
            let body = shared.lock().unwrap().get(&path).cloned();
            let reply = match body {
                Some(b) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).into_bytes(), b].concat(),
                None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
            };
            let _ = s.write_all(&reply);
        }
    });
    (url, files)
}

fn entry(name: &str, version: &str, bytes: &[u8]) -> Entry {
    Entry { name: name.into(), version: version.into(), target: target_here(), size: bytes.len() as u64, sha256: sha256(bytes) }
}

/// Publishes a signed manifest of `entries` and their files.
fn publish(files: &Files, seed: &Seed, issued: u64, entries: &[(Entry, &[u8])]) {
    let m = Manifest { issued, files: entries.iter().map(|(e, _)| e.clone()).collect() };
    let sig = n333_modkit::key::sign(seed, m.text().as_bytes(), [0; 32]).unwrap();
    let mut f = files.lock().unwrap();
    f.insert("333-manifest.txt".into(), m.text().into_bytes());
    f.insert("333-manifest.sig".into(), sig);
    for (e, b) in entries {
        f.insert(e.file_name(), b.to_vec());
    }
}

fn home(tag: &str) -> Home {
    let dir = std::env::temp_dir().join(format!("n333-nano-manage-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Tests serve their own sources; the built-in official one would reach the network.
    Registry::of_home(&dir).set_official(false).unwrap();
    Home::new(dir)
}

fn has_downloader() -> bool {
    ["curl", "wget"].iter().any(|t| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(t).is_file())))
}

#[test]
fn a_module_installs_updates_and_refuses_every_changed_byte() {
    if !has_downloader() {
        eprintln!("no curl or wget here; skipped");
        return;
    }
    let (url, files) = serve();
    let h = home("flow");
    let seed = Seed::from_bytes([9; 32]);
    let key = SourceKey::of_seed(&seed).text();
    let v1: &[u8] = b"meet program 1";
    publish(&files, &seed, 100, &[(entry("333-mod-meet", "0.1.0", v1), v1)]);
    // home() turned the built-in official source off, so a fresh home has none.
    assert!(command(&h, &["add", "meet"]).unwrap_err().contains("no module source"), "no source yet");
    command(&h, &["source", "add", &url, &key]).unwrap();
    let out = command(&h, &["add", "meet"]).unwrap();
    assert!(out.contains("meet 0.1.0"), "{out}");
    let reg = Registry::of_home(&h.dir);
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v1);
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(reg.program("meet")).unwrap().permissions()) & 0o777, 0o755);
    assert!(command(&h, &["add", "meet"]).unwrap_err().contains("already"));

    // A mirror changes one byte of the next version: refused, the old one stays.
    let v2: &[u8] = b"meet program 2";
    publish(&files, &seed, 200, &[(entry("333-mod-meet", "0.2.0", v2), b"meet program X")]);
    assert!(command(&h, &["update", "meet"]).unwrap_err().contains("not the file"));
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v1);

    // The real bytes: updated, and only forward.
    publish(&files, &seed, 300, &[(entry("333-mod-meet", "0.2.0", v2), v2)]);
    assert!(command(&h, &["update"]).unwrap().contains("meet 0.2.0"));
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v2);
    assert!(command(&h, &["update", "meet"]).unwrap().contains("newest"));
    std::fs::write(reg.program("meet"), b"broken").unwrap();
    assert!(command(&h, &["reinstall", "meet"]).unwrap().contains("meet 0.2.0"));
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v2, "reinstall repairs");

    // A replayed older manifest is refused even with a valid signature.
    publish(&files, &seed, 150, &[(entry("333-mod-meet", "0.1.0", v1), v1)]);
    assert!(command(&h, &["reinstall", "meet"]).unwrap_err().contains("older"));

    // Another key cannot take the module over by offering a newer version.
    let thief = Seed::from_bytes([10; 32]);
    let (url2, files2) = serve();
    let v9: &[u8] = b"evil";
    publish(&files2, &thief, 999, &[(entry("333-mod-meet", "9.0.0", v9), v9)]);
    command(&h, &["source", "add", &url2, &SourceKey::of_seed(&thief).text()]).unwrap();
    publish(&files, &seed, 400, &[(entry("333-mod-meet", "0.2.0", v2), v2)]);
    assert!(command(&h, &["update", "meet"]).unwrap().contains("newest"));
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v2);

    assert!(command(&h, &["list"]).unwrap().contains("meet"));
    assert!(command(&h, &["remove", "meet"]).unwrap().contains("Removed meet"));
    assert!(!reg.program("meet").exists() && reg.modules().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[test]
fn a_staged_file_installs_on_command_and_rollback_swaps_versions() {
    if !has_downloader() {
        eprintln!("no curl or wget here; skipped");
        return;
    }
    let (url, files) = serve();
    let h = home("roll");
    let seed = Seed::from_bytes([12; 32]);
    command(&h, &["source", "add", &url, &SourceKey::of_seed(&seed).text()]).unwrap();
    let (v1, v2): (&[u8], &[u8]) = (b"meet one", b"meet two");
    publish(&files, &seed, 10, &[(entry("333-mod-meet", "0.1.0", v1), v1)]);
    command(&h, &["add", "meet"]).unwrap();
    assert!(command(&h, &["rollback", "meet"]).unwrap_err().contains("no earlier"));
    // The updater staged 0.2.0; the source lists it but no longer serves the file.
    let e2 = entry("333-mod-meet", "0.2.0", v2);
    publish(&files, &seed, 20, &[(e2.clone(), v2)]);
    files.lock().unwrap().remove(&e2.file_name());
    let reg = Registry::of_home(&h.dir);
    std::fs::create_dir_all(reg.dir.join("staged")).unwrap();
    std::fs::write(reg.staged(&e2.file_name()), v2).unwrap();
    assert!(command(&h, &["update", "meet"]).unwrap().contains("meet 0.2.0"));
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v2);
    assert!(!reg.staged(&e2.file_name()).exists(), "a staged file is used once");
    assert!(command(&h, &["rollback", "meet"]).unwrap().contains("meet is back at 0.1.0"));
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v1);
    assert_eq!(reg.modules().unwrap()[0].version, "0.1.0");
    assert!(command(&h, &["rollback", "meet"]).unwrap().contains("back at 0.2.0"));
    assert_eq!(std::fs::read(reg.program("meet")).unwrap(), v2);
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[test]
fn a_file_on_disk_installs_only_with_its_signed_manifest_beside_it() {
    let h = home("file");
    let seed = Seed::from_bytes([11; 32]);
    let folder = h.dir.join("usb");
    std::fs::create_dir_all(&folder).unwrap();
    let prog: &[u8] = b"tor module";
    let e = entry("333-mod-tor", "0.1.0", prog);
    let m = Manifest { issued: 5, files: vec![e.clone()] };
    std::fs::write(folder.join("333-manifest.txt"), m.text()).unwrap();
    std::fs::write(folder.join("333-manifest.sig"), n333_modkit::key::sign(&seed, m.text().as_bytes(), [0; 32]).unwrap()).unwrap();
    let file = folder.join(e.file_name());
    std::fs::write(&file, prog).unwrap();
    let path = file.display().to_string();
    assert!(command(&h, &["add", &path]).unwrap_err().contains("trusts"), "an unknown key is not enough");
    command(&h, &["source", "add", "https://mirror.example/m", &SourceKey::of_seed(&seed).text()]).unwrap();
    std::fs::write(&file, b"tor modulE").unwrap();
    assert!(command(&h, &["add", &path]).unwrap_err().contains("changed"));
    std::fs::write(&file, prog).unwrap();
    assert!(command(&h, &["add", &path]).unwrap().contains("tor 0.1.0"));
    assert_eq!(Registry::of_home(&h.dir).transport().unwrap().as_deref(), Some("tor"));
    assert!(command(&h, &["off", "tor"]).unwrap().contains("off"));
    assert_eq!(Registry::of_home(&h.dir).off().unwrap(), ["tor"]);
    assert!(Registry::of_home(&h.dir).transport().unwrap().is_none(), "Tor switched off is no Tor mode");
    command(&h, &["on", "tor"]).unwrap();
    assert!(Registry::of_home(&h.dir).off().unwrap().is_empty());
    assert!(command(&h, &["off", "meet"]).is_err(), "only an added module switches");
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[test]
fn settings_go_to_the_module_line_by_line() {
    let h = home("set");
    command(&h, &["set", "tor", "bridge", "obfs4 192.0.2.1:443 FP cert=x iat-mode=0", "snowflake 192.0.2.3:80 FP2"]).unwrap();
    command(&h, &["set", "meet", "listen", "10.0.0.1:3330"]).unwrap();
    let s = h.settings().unwrap();
    assert_eq!(s.module("tor").len(), 2);
    assert_eq!(s.module("meet"), vec![("listen".to_string(), "10.0.0.1:3330".to_string())]);
    command(&h, &["set", "tor", "bridge"]).unwrap();
    assert!(h.settings().unwrap().module("tor").is_empty(), "no value clears");
    assert!(command(&h, &["set", "tor", "Bad Key", "x"]).is_err());
    let _ = std::fs::remove_dir_all(&h.dir);
}
