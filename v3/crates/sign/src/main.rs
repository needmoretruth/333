//! `n333-sign`: the release side of module sources (`spec/modules.md`, section 3).
//!
//! ```text
//! n333-sign keygen SEEDFILE        make a new source key; prints its text
//! n333-sign key SEEDFILE           print the key of a seed
//! n333-sign keys SEEDFILE          print the key set of a seed (spec/modules.md 3)
//! n333-sign manifest SEEDFILE DIR  list and sign every program file in DIR:
//!                                  version 1 with the key, version 2 with the
//!                                  key set (its BLAKE2s leaf noted beside the
//!                                  seed, in SEEDFILE.leaves, never used again)
//! n333-sign verify DIR [KEY]       check DIR's manifest and files as a node would
//!                                  (KEY: a key or key set; the official one
//!                                  when left out)
//! n333-sign release TAG SEED DIR PLUGINS   sign a release the release workflow built
//! n333-sign copy SEEDFILE DIR      check the whole copy n333-pack laid out in DIR
//!                                  against its list and sign the list with the
//!                                  key set
//! n333-sign app SEEDFILE DIR       check the lists of the installed apps' files that
//!                                  n333-pack made for each system
//!                                  (DIR/333-app-TARGET.txt) against the signed
//!                                  manifest in DIR, and sign them as one:
//!                                  333-app.txt and 333-app.sig
//! n333-sign pin IDENTITY           print the PINNED_GENESIS line of the main
//!                                  network whose genesis is IDENTITY
//! ```
//!
//! A program file is named `<program>-<version>-<arch>-<os>`, for example
//! `333-mod-tor-0.1.0-x86_64-linux`. The seed file is 32 bytes; whoever holds it
//! can ship code to every node that trusts its key, so it stays off GitHub.

#![forbid(unsafe_code)]

mod release;

use n333_crypto::Seed;
use n333_modkit::key::{SourceKey, sign};
use n333_modkit::keyset::{self, KeySet};
use n333_modkit::manifest::{Entry, Manifest, SIG_NAME, SIG_NAME_2, TEXT_NAME, TEXT_NAME_2, sha256};
use std::path::Path;
use std::process::ExitCode;

fn read_seed(path: &str) -> Result<Seed, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let b: [u8; 32] = bytes.try_into().map_err(|_| format!("{path}: a seed file is 32 bytes"))?;
    Ok(Seed::from_bytes(b))
}

fn random() -> Result<[u8; 32], String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| format!("no randomness: {e}"))?;
    Ok(b)
}

fn keygen(path: &str) -> Result<String, String> {
    use std::io::Write as _;
    let b = random()?;
    let mut f = n333_modkit::os::create_private(std::path::Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    f.write_all(&b).map_err(|e| format!("{path}: {e}"))?;
    Ok(SourceKey::of_seed(&Seed::from_bytes(b)).text())
}

/// The entry of a program file named `<program>-<version>-<arch>-<os>`.
fn entry(name: &str, bytes: &[u8]) -> Option<Entry> {
    let mut parts: Vec<&str> = name.rsplitn(4, '-').collect();
    parts.reverse();
    let [program, version, arch, os] = parts.as_slice() else { return None };
    let line = format!("333-manifest 1\nissued 0\nfile {program} {version} {arch}-{os} {} {}\n", bytes.len(), n333_modkit::key::hex(&sha256(bytes)));
    let e = Manifest::parse(&line)?.files.into_iter().next()?;
    Some(Entry::of(&e.name, &e.version, &e.target, bytes))
}

/// The first day leaves are counted from (2026-01-01, unix seconds).
const LEAF_DAY_ZERO: u64 = 1_767_225_600;

/// The BLAKE2s leaf to sign a manifest issued at `issued` with: the day's
/// number, or the leaf after the last one `ledger` lists if that is later.
/// Written to the ledger before it signs anything, so a run that fails after
/// signing never signs with it again.
fn next_leaf(ledger: &Path, issued: u64) -> Result<u32, String> {
    use std::io::Write as _;
    let text = std::fs::read_to_string(ledger).unwrap_or_default();
    let last = text.lines().filter_map(|l| l.trim().parse::<u32>().ok()).max();
    let day = u32::try_from(issued.saturating_sub(LEAF_DAY_ZERO) / 86_400).map_err(|_| "the date is out of range")?;
    let leaf = last.map_or(day, |l| day.max(l + 1));
    if leaf >= n333_crypto::release::RELEASE_LEAVES {
        return Err("the key set's BLAKE2s tree has no leaf left".into());
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(ledger).map_err(|e| format!("{}: {e}", ledger.display()))?;
    writeln!(f, "{leaf}").and_then(|()| f.sync_all()).map_err(|e| format!("{}: {e}", ledger.display()))?;
    Ok(leaf)
}

fn manifest(seed_path: &str, dir: &str) -> Result<String, String> {
    let seed = read_seed(seed_path)?;
    let mut files = Vec::new();
    for e in std::fs::read_dir(dir).map_err(|e| format!("{dir}: {e}"))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if [TEXT_NAME, SIG_NAME, TEXT_NAME_2, SIG_NAME_2].contains(&name.as_str()) {
            continue;
        }
        let bytes = std::fs::read(e.path()).map_err(|err| format!("{name}: {err}"))?;
        files.push(entry(&name, &bytes).ok_or_else(|| format!("{name} is not named <program>-<version>-<arch>-<os>"))?);
    }
    files.sort_by_key(Entry::file_name);
    let issued = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let m = Manifest { issued, files };
    let text = m.text();
    let sig = sign(&seed, text.as_bytes(), random()?).ok_or("signing failed")?;
    let text2 = m.text_2().ok_or("a file without digests")?;
    let leaf = next_leaf(Path::new(&format!("{seed_path}.leaves")), issued)?;
    let sig2 = keyset::sign(&seed, text2.as_bytes(), random()?, leaf).ok_or("signing with the key set failed")?;
    for (name, bytes) in [(TEXT_NAME, text.as_bytes()), (SIG_NAME, &sig), (TEXT_NAME_2, text2.as_bytes()), (SIG_NAME_2, &sig2)] {
        std::fs::write(Path::new(dir).join(name), bytes).map_err(|e| e.to_string())?;
    }
    Ok(format!("{text}signed by {}\n{TEXT_NAME_2} signed by its key set (BLAKE2s leaf {leaf})", SourceKey::of_seed(&seed).text()))
}

/// Signs the list of the whole copy in `dir` (`n333-pack copy`), once every file
/// it names is there as it says and nothing else is.
fn copy(seed_path: &str, dir: &str) -> Result<String, String> {
    use n333_modkit::copy::{List, SIG_NAME, TEXT_NAME};
    let (seed, root) = (read_seed(seed_path)?, Path::new(dir));
    let text = std::fs::read_to_string(root.join(TEXT_NAME)).map_err(|e| format!("{TEXT_NAME}: {e}"))?;
    let list = List::parse(&text).ok_or("the copy's list does not read")?;
    for f in &list.files {
        let bytes = std::fs::read(root.join(&f.path)).map_err(|e| format!("{}: {e}", f.path))?;
        if !f.matches(&bytes) {
            return Err(format!("{} is not the file the list names", f.path));
        }
    }
    let (mut found, mut todo) = (0, vec![root.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?.flatten() {
            if e.path().is_dir() { todo.push(e.path()) } else { found += 1 }
        }
    }
    let signed = usize::from(root.join(SIG_NAME).exists());
    if found != list.files.len() + 1 + signed {
        return Err(format!("{dir} holds {found} files, the list names {}", list.files.len()));
    }
    let leaf = next_leaf(Path::new(&format!("{seed_path}.leaves")), list.issued)?;
    let sig = keyset::sign(&seed, text.as_bytes(), random()?, leaf).ok_or("signing with the key set failed")?;
    let keys = KeySet::of_seed(&seed).ok_or("the key set could not be made")?;
    if List::signed(text.as_bytes(), &sig, &keys).is_none() {
        return Err("the signature made does not verify".into());
    }
    std::fs::write(root.join(SIG_NAME), &sig).map_err(|e| e.to_string())?;
    Ok(format!("333 {}: {} files, {} bytes, signed (BLAKE2s leaf {leaf})", list.version, list.files.len(), list.size()))
}

/// Signs the list of the files installed apps are made of: the lists of every
/// system in `dir`, once the node and the modules in each are those of the signed
/// manifest there. The window is what the packages workflow built and attested.
fn app(seed_path: &str, dir: &str) -> Result<String, String> {
    use n333_modkit::copy::{APP_SIG_NAME, APP_TEXT_NAME, List};
    let (seed, root) = (read_seed(seed_path)?, Path::new(dir));
    let read = |n: &str| std::fs::read(root.join(n)).map_err(|e| format!("{n}: {e}"));
    let keys = KeySet::of_seed(&seed).ok_or("the key set could not be made")?;
    let text = read(TEXT_NAME_2)?;
    if !keys.verifies(&text, &read(SIG_NAME_2)?) {
        return Err(format!("{TEXT_NAME_2} is not signed by this seed"));
    }
    let m = std::str::from_utf8(&text).ok().and_then(Manifest::parse).ok_or("the manifest does not read")?;
    let mut all: Option<List> = None;
    for target in ["aarch64-macos", "x86_64-linux", "x86_64-macos", "x86_64-windows"] {
        let name = format!("333-app-{target}.txt");
        let one = std::str::from_utf8(&read(&name)?).ok().and_then(List::parse_app).ok_or(format!("{name} does not read"))?;
        for f in &one.files {
            let path = f.path.strip_prefix(target).and_then(|p| p.strip_prefix('/')).ok_or(format!("{name}: {} is not under {target}/", f.path))?;
            if !n333_modkit::app::belongs(path, target) {
                return Err(format!("{name}: {path} is no file of the app"));
            }
            let last = path.rsplit('/').next().unwrap_or_default();
            // On a Mac the node in the app is signed again, so its bytes differ.
            let listed = if last.starts_with(n333_modkit::PROGRAM_PREFIX) {
                Some(m.by_file_name(last))
            } else {
                (last.trim_end_matches(".exe") == "333-nano" && !target.ends_with("-macos"))
                    .then(|| m.files.iter().find(|e| e.name == "333-nano" && e.target == target && e.version == one.version))
            };
            if listed.is_some_and(|e| e.is_none_or(|e| e.size != f.size || [Some(e.sha256), e.sha3, e.blake2s] != f.digests.map(Some))) {
                return Err(format!("{name}: {path} is not the file the manifest lists"));
            }
        }
        match &mut all {
            Some(l) if l.version != one.version => return Err(format!("{name} is of {}, the others of {}", one.version, l.version)),
            Some(l) => {
                l.issued = l.issued.max(one.issued);
                l.files.extend(one.files);
            }
            None => all = Some(one),
        }
    }
    let list = all.ok_or("no list")?;
    let text = list.app_text();
    let leaf = next_leaf(Path::new(&format!("{seed_path}.leaves")), list.issued)?;
    let sig = keyset::sign(&seed, text.as_bytes(), random()?, leaf).ok_or("signing with the key set failed")?;
    if List::signed_app(text.as_bytes(), &sig, &keys).as_ref() != Some(&list) {
        return Err("the signature made does not verify".into());
    }
    for (name, bytes) in [(APP_TEXT_NAME, text.as_bytes()), (APP_SIG_NAME, &sig)] {
        std::fs::write(root.join(name), bytes).map_err(|e| e.to_string())?;
    }
    Ok(format!("the apps of 333 {}: {} files, signed (BLAKE2s leaf {leaf})", list.version, list.files.len()))
}

fn verify(dir: &str, key: &str) -> Result<String, String> {
    let set = KeySet::parse(key);
    let (text_name, sig_name) = if set.is_some() { (TEXT_NAME_2, SIG_NAME_2) } else { (TEXT_NAME, SIG_NAME) };
    let text = std::fs::read(Path::new(dir).join(text_name)).map_err(|e| e.to_string())?;
    let sig = std::fs::read(Path::new(dir).join(sig_name)).map_err(|e| e.to_string())?;
    let signed = match &set {
        Some(s) => s.verifies(&text, &sig),
        None => SourceKey::parse(key).ok_or("a key looks like 333key:1:HEX or 333keys:1:HEX,2:HEX,4:HEX")?.verifies(&text, &sig),
    };
    if !signed {
        return Err("the signature does not verify with that key".into());
    }
    let m = std::str::from_utf8(&text).ok().and_then(Manifest::parse).ok_or("the manifest does not read")?;
    if set.is_some() && m.text_2().is_none() {
        return Err("the manifest names a file without all three digests".into());
    }
    for f in &m.files {
        let bytes = std::fs::read(Path::new(dir).join(f.file_name())).map_err(|e| format!("{}: {e}", f.file_name()))?;
        if !f.matches(&bytes) {
            return Err(format!("{} is not the file the manifest lists", f.file_name()));
        }
    }
    Ok(format!("{} files verify (issued {})", m.files.len(), m.issued))
}

/// The line of `crates/run-std/src/node.rs` that ties every program of a release to
/// the network whose genesis is `text`.
fn pin(text: &str) -> Result<String, String> {
    let id = n333_wire::Identity::typed(text).map_err(|_| "not an identity: the 64 hex digits 333-nano prints, which start with 333")?;
    let bytes: Vec<String> = id.0.iter().map(|b| format!("0x{b:02x}")).collect();
    Ok(format!("pub const PINNED_GENESIS: Option<Identity> = Some(Identity([{}]));", bytes.join(", ")))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        ["keygen", path] => keygen(path),
        ["key", path] => read_seed(path).map(|s| SourceKey::of_seed(&s).text()),
        ["keys", path] => read_seed(path).and_then(|s| KeySet::of_seed(&s).map(|k| k.text()).ok_or_else(|| "the key set could not be made".into())),
        ["manifest", seed, dir] => manifest(seed, dir),
        ["app", seed, dir] => app(seed, dir),
        ["copy", seed, dir] => copy(seed, dir),
        ["verify", dir, key] => verify(dir, key),
        ["verify", dir] => keyset::OFFICIAL_KEYS
            .or(n333_modkit::OFFICIAL_KEY)
            .ok_or_else(|| "this build has no official key".to_string())
            .and_then(|key| verify(dir, key)),
        ["release", tag, seed, dir, plugins] => release::release(tag, seed, dir, plugins),
        ["pin", id] => pin(id),
        _ => Err("usage: n333-sign keygen SEEDFILE | key SEEDFILE | keys SEEDFILE | manifest SEEDFILE DIR | copy SEEDFILE DIR | app SEEDFILE DIR | verify DIR [KEY] | release TAG SEEDFILE DIR PLUGINS | pin IDENTITY".into()),
    };
    match result {
        Ok(text) => {
            n333_modkit::outln!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            n333_modkit::errln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_gives_its_entry() {
        let e = entry("333-mod-tor-0.1.0-x86_64-linux", b"abc").unwrap();
        assert_eq!((e.name.as_str(), e.version.as_str(), e.target.as_str(), e.size), ("333-mod-tor", "0.1.0", "x86_64-linux", 3));
        assert_eq!(entry("333-nano-1.2.3-aarch64-macos", b"").unwrap().name, "333-nano");
        assert!(entry("notes.txt", b"").is_none());
    }

    #[test]
    fn the_pin_line_names_the_identity_it_was_given() {
        let id = n333_wire::Identity([0x33u8; 32]);
        let line = pin(&id.text()).unwrap();
        assert!(line.starts_with("pub const PINNED_GENESIS: Option<Identity> = Some(Identity([0x33, 0x33,"), "{line}");
        assert_eq!(line.matches("0x33").count(), 32);
        assert!(pin("333qtypo").is_err());
    }

    #[test]
    fn a_whole_copy_is_signed_only_as_its_list_says() {
        use n333_modkit::copy::{File, List, SIG_NAME, TEXT_NAME};
        let dir = std::env::temp_dir().join(format!("n333-sign-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("333-1.0");
        std::fs::create_dir_all(root.join("install")).unwrap();
        let seed = dir.join("seed");
        std::fs::write(&seed, [9u8; 32]).unwrap();
        std::fs::write(root.join("install/a.deb"), b"a").unwrap();
        let list = List { version: "1.0".into(), issued: LEAF_DAY_ZERO, files: vec![File::of("install/a.deb", b"a")] };
        std::fs::write(root.join(TEXT_NAME), list.text()).unwrap();
        let (s, r) = (seed.to_str().unwrap(), root.to_str().unwrap());
        std::fs::write(root.join("notes"), b"left here").unwrap();
        assert!(copy(s, r).is_err(), "a file the list does not name");
        std::fs::remove_file(root.join("notes")).unwrap();
        copy(s, r).unwrap();
        let keys = KeySet::of_seed(&read_seed(s).unwrap()).unwrap();
        let sig = std::fs::read(root.join(SIG_NAME)).unwrap();
        assert_eq!(List::signed(list.text().as_bytes(), &sig, &keys), Some(list));
        std::fs::write(root.join("install/a.deb"), b"b").unwrap();
        assert!(copy(s, r).is_err(), "a file the list names otherwise");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_apps_of_every_system_are_signed_as_one_list_when_their_nodes_are_the_released_ones() {
        use n333_modkit::copy::{APP_SIG_NAME, APP_TEXT_NAME, File, List};
        let dir = std::env::temp_dir().join(format!("n333-sign-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let seed = dir.join("seed");
        std::fs::write(&seed, [9u8; 32]).unwrap();
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let targets = ["aarch64-macos", "x86_64-linux", "x86_64-macos", "x86_64-windows"];
        for t in targets {
            std::fs::write(out.join(format!("333-nano-1.0.0-{t}")), t).unwrap();
        }
        let (s, o) = (seed.to_str().unwrap(), out.to_str().unwrap());
        manifest(s, o).unwrap();
        let lay = |target: &str, node: &[u8], more: Option<&str>| {
            let nano = match target {
                "x86_64-windows" => "333-nano.exe",
                t if t.ends_with("-macos") => "Contents/MacOS/333-nano",
                _ => "333-nano",
            };
            let files = std::iter::once(nano).chain(more).map(|p| File::of(&format!("{target}/{p}"), node)).collect();
            let list = List { version: "1.0.0".into(), issued: LEAF_DAY_ZERO, files };
            std::fs::write(out.join(format!("333-app-{target}.txt")), list.app_text()).unwrap();
        };
        assert!(app(s, o).is_err(), "no lists");
        for t in targets {
            // A Mac signs the node in the app again: its bytes are others there.
            lay(t, if t.ends_with("-macos") { b"signed again" } else { t.as_bytes() }, None);
        }
        app(s, o).unwrap();
        let read = |n: &str| std::fs::read(out.join(n)).unwrap();
        let keys = KeySet::of_seed(&read_seed(s).unwrap()).unwrap();
        let list = List::signed_app(&read(APP_TEXT_NAME), &read(APP_SIG_NAME), &keys).unwrap();
        assert_eq!(list.files.len(), 4);
        assert!(List::signed(&read(APP_TEXT_NAME), &read(APP_SIG_NAME), &keys).is_none(), "it is no list of a whole copy");
        lay("x86_64-linux", b"another node", None);
        assert!(app(s, o).is_err(), "a node the manifest does not list");
        lay("x86_64-linux", b"x86_64-linux", Some("notes.txt"));
        assert!(app(s, o).is_err(), "a file no app has");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_signed_folder_verifies_and_a_changed_file_does_not() {
        let dir = std::env::temp_dir().join(format!("n333-sign-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let seed = dir.join("seed");
        std::fs::write(&seed, [9u8; 32]).unwrap();
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("333-mod-meet-0.1.0-x86_64-linux"), b"program").unwrap();
        let (s, o) = (seed.to_str().unwrap(), out.to_str().unwrap());
        manifest(s, o).unwrap();
        let key = SourceKey::of_seed(&read_seed(s).unwrap()).text();
        assert!(verify(o, &key).unwrap().starts_with("1 files verify"));
        let set = KeySet::of_seed(&read_seed(s).unwrap()).unwrap().text();
        assert!(verify(o, &set).unwrap().starts_with("1 files verify"), "the version 2 manifest verifies with the key set");
        // The leaf ledger: a second signing takes the next leaf.
        manifest(s, o).unwrap();
        let leaves = std::fs::read_to_string(format!("{s}.leaves")).unwrap();
        let used: Vec<u32> = leaves.lines().map(|l| l.parse().unwrap()).collect();
        assert!(matches!(used[..], [a, b] if b == a + 1), "{used:?}");
        std::fs::write(out.join("333-mod-meet-0.1.0-x86_64-linux"), b"programs").unwrap();
        assert!(verify(o, &key).is_err());
        assert!(verify(o, &set).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
