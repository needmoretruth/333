//! Opens a plugin: a file (an archive, or the text of its `plugin.toml` alone) or
//! a folder, into a new folder of files the window can read.
//!
//! Nothing the file says is taken at its word: names, sizes and counts are
//! checked while it is read, and only what passed is written.

use n333_plugin::manifest::{self, Kind, Manifest};
use n333_plugin::mark::{self, Files};
use n333_plugin::store::INNER;
use n333_plugin::{MANIFEST, limits};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// What a plugin holds and by whom, once it is opened.
#[derive(Debug)]
pub(crate) struct Found {
    /// What it says.
    pub manifest: Manifest,
    /// The key it is signed with.
    pub key: Option<String>,
    /// Its files.
    pub files: Files,
}

/// What may still be read, over a plugin and the ones inside it.
struct Room {
    bytes: u64,
}

impl Room {
    /// Reads `from` whole, at most `most` bytes, and takes it from the room.
    fn read(&mut self, from: impl Read, most: u64, name: &str) -> Result<Vec<u8>, String> {
        let most = most.min(self.bytes);
        let mut out = Vec::new();
        from.take(most + 1).read_to_end(&mut out).map_err(|e| format!("{name}: {e}"))?;
        let size = u64::try_from(out.len()).unwrap_or(u64::MAX);
        if size > most {
            return Err(format!("{name}: larger than a plugin may be ({} MB a file, {} MB in all)", limits::FILE >> 20, limits::UNPACKED >> 20));
        }
        self.bytes -= size;
        Ok(out)
    }
}

/// Files a system leaves in folders and archives, which are no part of a plugin.
fn is_litter(name: &str) -> bool {
    name.split('/').any(|p| (p.starts_with('.') && p != "." && p != "..") || p == "__MACOSX")
        || matches!(name.rsplit('/').next(), Some("Thumbs.db" | "desktop.ini"))
}

fn is_text(name: &str) -> bool {
    [".toml", ".md", ".txt", ".rhai", ".wat"].iter().any(|e| name.ends_with(e))
}

const fn most(name: &str, text: bool) -> u64 {
    let _ = name;
    if text { limits::TEXT } else { limits::FILE }
}

/// The names of the archive's files, by their place in it; a folder that holds
/// everything is taken off.
fn names(zip: &mut zip::ZipArchive<File>) -> Result<BTreeMap<String, usize>, String> {
    if zip.len() > limits::FILES * 2 {
        return Err(format!("more than {} files", limits::FILES));
    }
    let mut out = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        let name = std::str::from_utf8(f.name_raw()).map_err(|_| "a file's name is not in UTF-8".to_string())?.replace('\\', "/");
        if f.encrypted() {
            return Err(format!("{name}: locked with a password"));
        }
        if name.ends_with('/') || is_litter(&name) {
            continue;
        }
        if f.unix_mode().is_some_and(|m| m & 0o170_000 != 0 && m & 0o170_000 != 0o100_000) {
            return Err(format!("{name}: not a plain file"));
        }
        if !manifest::is_inside(&name) {
            return Err(format!("{name:?}: not a name a file inside a plugin can have"));
        }
        // Two names that are one file on Windows and macOS.
        if !seen.insert(name.to_lowercase()) {
            return Err(format!("{name}: in it twice"));
        }
        out.insert(name, i);
    }
    if !out.contains_key(MANIFEST) {
        let top = out.keys().next().and_then(|n| n.split_once('/')).map(|(t, _)| format!("{t}/")).unwrap_or_default();
        if !top.is_empty() && out.contains_key(&format!("{top}{MANIFEST}")) && out.keys().all(|n| n.starts_with(&top)) {
            out = out.into_iter().filter_map(|(n, i)| Some((n.strip_prefix(&top)?.to_string(), i))).collect();
        }
    }
    if out.len() > limits::FILES {
        return Err(format!("more than {} files", limits::FILES));
    }
    Ok(out)
}

/// Puts `bytes` in the new file `name` of `to`.
fn put(to: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let path = to.join(name);
    let wrong = |e: io::Error| format!("{name}: {e}");
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(wrong)?;
    }
    File::options().write(true).create_new(true).open(&path).and_then(|mut f| f.write_all(bytes)).map_err(wrong)
}

/// The text an AI answered with, saved as it came: the lines around the code are
/// no part of it.
fn unfenced(text: &str) -> &str {
    let text = text.trim_start_matches('\u{feff}').trim();
    let Some(rest) = text.strip_prefix("```") else { return text };
    let rest = rest.split_once('\n').map_or("", |(_, r)| r);
    rest.rsplit_once("```").map_or(rest, |(r, _)| r)
}

/// Every plain file under `dir` by its name, without what a system leaves there.
pub(crate) fn walk(dir: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut out = BTreeMap::new();
    let mut open = vec![(dir.to_path_buf(), String::new())];
    while let Some((at, before)) = open.pop() {
        for e in fs::read_dir(&at).map_err(|e| format!("{}: {e}", at.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            let Some(own) = e.file_name().to_str().map(str::to_string) else { return Err(format!("{}: its name is not in UTF-8", e.path().display())) };
            let name = format!("{before}{own}");
            // What the app wrote beside a sample is for its maker.
            if is_litter(&name) || [n333_plugin::guide::FILE, n333_plugin::guide::WORDS].contains(&name.as_str()) {
                continue;
            }
            // A link would bring a file from elsewhere on this computer along.
            let kind = e.file_type().map_err(|e| format!("{name}: {e}"))?;
            if kind.is_dir() {
                open.push((e.path(), format!("{name}/")));
            } else if kind.is_file() {
                if !manifest::is_inside(&name) {
                    return Err(format!("{name:?}: not a name a file inside a plugin can have"));
                }
                out.insert(name, e.path());
            } else {
                return Err(format!("{name}: not a plain file"));
            }
            if out.len() > limits::FILES {
                return Err(format!("more than {} files", limits::FILES));
            }
        }
    }
    Ok(out)
}

/// Brings the files of `from` into `to`; their hashes and sizes.
fn bring(from: &Path, to: &Path, room: &mut Room) -> Result<Files, String> {
    let mut files = Files::new();
    let mut take = |name: &str, bytes: &[u8]| {
        files.insert(name.to_string(), (n333_crypto::Family::Sha2.digest(bytes), u64::try_from(bytes.len()).unwrap_or(u64::MAX)));
        put(to, name, bytes)
    };
    if from.is_dir() {
        for (name, path) in walk(from)? {
            let f = File::open(&path).map_err(|e| format!("{name}: {e}"))?;
            take(&name, &room.read(f, most(&name, is_text(&name)), &name)?)?;
        }
        return Ok(files);
    }
    let whose = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut f = File::open(from).map_err(|e| format!("{whose}: {e}"))?;
    if f.metadata().map_err(|e| format!("{whose}: {e}"))?.len() > limits::PACKED {
        return Err(format!("{whose}: larger than {} MB", limits::PACKED >> 20));
    }
    let mut start = [0u8; 4];
    let n = f.read(&mut start).map_err(|e| format!("{whose}: {e}"))?;
    if start != *b"PK\x03\x04" || n < 4 {
        // The text of a `plugin.toml` that needs no other file is a plugin too.
        let f = File::open(from).map_err(|e| format!("{whose}: {e}"))?;
        let bytes = room.read(f, limits::TEXT, &whose)?;
        let text = String::from_utf8(bytes).map_err(|_| format!("{whose}: neither an archive (zip) nor the text of a {MANIFEST}"))?;
        take(MANIFEST, unfenced(&text).as_bytes())?;
        return Ok(files);
    }
    let f = File::open(from).map_err(|e| format!("{whose}: {e}"))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("{whose}: {e}"))?;
    for (name, i) in names(&mut zip)? {
        let entry = zip.by_index(i).map_err(|e| format!("{name}: {e}"))?;
        take(&name, &room.read(entry, most(&name, is_text(&name)), &name)?)?;
    }
    Ok(files)
}

/// Checks each file the plugin names, and makes what the window reads of it.
fn look_into(dir: &Path, m: &Manifest, files: &Files) -> Result<(), String> {
    for name in m.files() {
        if !files.contains_key(&name) {
            return Err(format!("{MANIFEST} names the file `{name}`, which is not in the plugin"));
        }
    }
    let text = |name: &str| fs::read_to_string(dir.join(name)).map_err(|_| format!("{name}: not text in UTF-8"));
    for x in &m.modules {
        match &x.what {
            Kind::Manual(t) => {
                let all = match t {
                    manifest::Text::One(s) => vec![s],
                    manifest::Text::Each(m) => m.values().collect(),
                };
                for f in all {
                    if !text(f)?.lines().any(|l| l.starts_with("# ")) {
                        return Err(format!("{f}: a page of the manual starts with `# ` and its title"));
                    }
                }
            }
            Kind::Words { file, font, .. } => {
                text(file)?;
                font.as_ref().map_or(Ok(()), |f| crate::fonts::check(dir, f))?;
            }
            Kind::Look(folder) => {
                text(&format!("{folder}/{}", manifest::LOOK))?;
                for f in files.keys().filter(|f| f.strip_prefix(folder).is_some_and(|f| f.starts_with('/'))) {
                    let ends = |all: &[&str]| all.iter().any(|e| f.to_ascii_lowercase().ends_with(e));
                    if ends(&[".ttf", ".otf"]) {
                        crate::fonts::check(dir, f)?;
                    } else if ends(&[".png"]) {
                        crate::pictures::read(dir, f)?;
                    }
                }
            }
            Kind::Program(p) => {
                if let Some(f) = &p.file {
                    crate::run::check(dir, f, p.memory).map_err(|e| format!("{f}: {e}"))?;
                }
            }
            _ => {}
        }
    }
    let shown = m.modules.iter().filter_map(|x| if let Kind::Screen { parts, .. } = &x.what { Some(parts) } else { None });
    let mut wanted: BTreeSet<String> = shown.flatten().filter_map(|p| p.file().map(str::to_string)).chain(m.pictures()).collect();
    // A program may draw any picture it brought.
    if m.modules.iter().any(|x| matches!(x.what, Kind::Program(_))) {
        wanted.extend(files.keys().filter(|f| crate::pictures::is_one(f)).cloned());
    }
    wanted.iter().try_for_each(|f| crate::pictures::turn(dir, f))
}

fn open_at(from: &Path, to: &Path, room: &mut Room, deep: usize) -> Result<Found, String> {
    if deep > limits::DEEP {
        return Err(format!("more than {} plugins inside one another", limits::DEEP));
    }
    fs::create_dir(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let files = bring(from, to, room)?;
    if !files.contains_key(MANIFEST) {
        return Err(format!("there is no {MANIFEST} in it"));
    }
    let text = fs::read_to_string(to.join(MANIFEST)).map_err(|_| format!("{MANIFEST}: not text in UTF-8"))?;
    let m = Manifest::parse(&text).map_err(|e| e.0)?;
    let key = match fs::read_to_string(to.join(mark::FILE)) {
        Ok(sig) => Some(mark::signer(&sig, &files).map_err(|e| e.0)?.text()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", mark::FILE)),
    };
    look_into(to, &m, &files)?;
    for x in &m.modules {
        if let Kind::Plugin { file, .. } = &x.what {
            fs::create_dir_all(to.join(INNER)).map_err(|e| e.to_string())?;
            open_at(&to.join(file), &to.join(INNER).join(&x.id), room, deep + 1).map_err(|e| format!("{file}: {e}"))?;
        }
    }
    Ok(Found { manifest: m, key, files })
}

/// Opens the plugin `from` into the new folder `to`; nothing is left of it when
/// it is not one.
pub(crate) fn open(from: &Path, to: &Path) -> Result<Found, String> {
    let found = open_at(from, to, &mut Room { bytes: limits::UNPACKED }, 0);
    if found.is_err() {
        let _ = fs::remove_dir_all(to);
    }
    found
}

/// `333-plugin open`: one line of JSON for the window.
pub(crate) fn for_window(from: &Path, to: &Path) -> ExitCode {
    crate::run::hold_memory(limits::UNPACKED >> 20);
    let said = match open(from, to) {
        Ok(f) => serde_json::json!({ "id": f.manifest.id, "key": f.key }),
        Err(why) => serde_json::json!({ "why": why }),
    };
    n333_modkit::outln!("{said}");
    ExitCode::SUCCESS
}

/// `333-plugin check`: what a plugin is, in words.
pub(crate) fn check(from: &Path) -> Result<String, String> {
    let to = std::env::temp_dir().join(format!("333-plugin-check-{}", std::process::id()));
    let _ = fs::remove_dir_all(&to);
    let found = open(from, &to);
    let _ = fs::remove_dir_all(&to);
    let f = found?;
    let mut out = format!("OK  {} {} ({} modules, {} files)", f.manifest.id, f.manifest.version, f.manifest.modules.len(), f.files.len());
    if let Some(k) = f.key {
        out.push_str(&format!("\nsigned by {k}"));
    }
    for (id, what) in f.manifest.unknown() {
        out.push_str(&format!("\nnot known to this version of 333, and does nothing: {what} (module {id})"));
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use n333_plugin::manifest::Allow;
    use n333_plugin::{names, talk};
    use zip::write::SimpleFileOptions;

    fn at(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("333-plugin-open-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    const SMALL: &str = "format = 1\nid = \"a\"\nname = \"A\"\n";

    fn zipped(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join("a.333plugin");
        let mut z = zip::ZipWriter::new(File::create(&path).unwrap());
        for (n, b) in files {
            z.start_file(*n, SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
        path
    }

    fn refuses(tag: &str, files: &[(&str, &[u8])], why: &str) {
        let d = at(tag);
        let e = open(&zipped(&d, files), &d.join("to")).unwrap_err();
        assert!(e.contains(why), "{tag}: {e}");
        assert!(!d.join("to").exists(), "{tag}: something was left");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_archive_a_folder_and_a_text_are_plugins() {
        let d = at("forms");
        let page = "# Hello\n\nWords.\n";
        let toml = format!("{SMALL}[[module]]\nid = \"p\"\nkind = \"manual\"\nfile = \"a.md\"\n");
        // As a person zips a folder on macOS, the folder around it and litter with it.
        let f = zipped(&d, &[("a/plugin.toml", toml.as_bytes()), ("a/a.md", page.as_bytes()), ("__MACOSX/a/._a.md", b"x"), ("a/.DS_Store", b"x")]);
        let found = open(&f, &d.join("one")).unwrap();
        assert_eq!((found.manifest.id.as_str(), found.files.len(), found.key), ("a", 2, None));
        assert_eq!(fs::read_to_string(d.join("one/a.md")).unwrap(), page);
        fs::create_dir(d.join("src")).unwrap();
        fs::write(d.join("src/plugin.toml"), &toml).unwrap();
        assert!(open(&d.join("src"), &d.join("two")).unwrap_err().contains("names the file `a.md`"));
        fs::write(d.join("src/a.md"), page).unwrap();
        assert!(open(&d.join("src"), &d.join("two")).is_ok());
        fs::write(d.join("a.txt"), format!("```toml\n{SMALL}```\n")).unwrap();
        assert!(open(&d.join("a.txt"), &d.join("three")).is_ok(), "an AI's answer as it was saved");
        let _ = fs::remove_dir_all(&d);
    }

    /// What a program says at `events` is all something the window can do.
    fn plays(dir: &Path, file: &str, allow: &[Allow], events: &[&str]) {
        let said = crate::run::Said::default();
        let mut guest = crate::run::load(dir, file, 64, said.clone()).unwrap();
        for e in events {
            guest.hear(e).unwrap_or_else(|why| panic!("{file} at {e}: {why}"));
            for line in said.take() {
                let say: talk::Say = talk::read(&line).unwrap_or_else(|why| panic!("{file} at {e}: {why}: {line}"));
                assert!(crate::run::allowed(&say, &allow.iter().cloned().collect()).is_ok(), "{file}: {line}");
                match say {
                    talk::Say::Show { screen, parts } => parts.iter().for_each(|p| p.check(&screen).unwrap()),
                    talk::Say::Log { text } => panic!("{file} at {e}: {text}"),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn the_plugins_333_makes_open_and_play() {
        let all = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins");
        let facts = |way: &str, lang: &str| {
            let f: BTreeMap<&str, &str> =
                names::FACTS.iter().map(|(n, _)| (*n, "3")).chain([("connection", way), ("language", lang), ("connected", "yes"), ("zone", "32400")]).collect();
            serde_json::json!({ "event": "facts", "facts": f }).to_string()
        };
        for name in ["anon", "letters", "light"] {
            let dir = at(name);
            let found = open(&all.join(name), &dir.join("x")).unwrap();
            assert_eq!(found.manifest.unknown(), []);
            for m in &found.manifest.modules {
                let Kind::Program(p) = &m.what else { continue };
                let start = facts("direct", "en").replacen("facts", "start", 1);
                let mut events = vec![start, r#"{"event":"size","id":"any","width":600.0,"height":300.0}"#.into()];
                for (way, lang) in [("tor", "ko"), ("vpn", "ko"), ("held", "en"), ("tor", "en")] {
                    events.push(facts(way, lang));
                }
                for hops in [r#""192.0.2.1","192.0.2.2","192.0.2.3""#, r#""192.0.2.1""#] {
                    events.push(format!(
                        r#"{{"event":"circuits","circuits":[{{"onion":true,"hops":[{hops}],"open":true}},{{"onion":false,"hops":["192.0.2.1","192.0.2.7","192.0.2.8"],"open":false}}]}}"#
                    ));
                }
                events.extend(
                    [r#"{"event":"press","id":"renew"}"#, r#"{"event":"tick","now":4000000000}"#, r#"{"event":"circuits","circuits":[]}"#].map(String::from),
                );
                plays(&dir.join("x"), p.file.as_ref().unwrap(), &p.allow, &events.iter().map(String::as_str).collect::<Vec<_>>());
            }
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn a_name_that_leads_out_is_refused() {
        for (tag, name) in [("up", "../x"), ("root", "/tmp/x"), ("deep", "a/../../x"), ("win", "C:\\x"), ("back", "..\\x")] {
            refuses(tag, &[("plugin.toml", SMALL.as_bytes()), (name, b"x")], "not a name");
        }
        refuses("twice", &[("plugin.toml", SMALL.as_bytes()), ("A.md", b"x"), ("a.md", b"y")], "twice");
    }

    /// 1 GB of zeros in about 1 MB, and a text far past its size.
    #[test]
    fn a_small_file_does_not_become_a_large_one() {
        let zeros = vec![0u8; usize::try_from(limits::FILE).unwrap() + 1];
        refuses("bomb", &[("plugin.toml", SMALL.as_bytes()), ("x.bin", &zeros)], "larger than");
        let some = vec![0u8; 100 << 20];
        let many: Vec<(String, &[u8])> = (0..6).map(|i| (format!("{i}.bin"), some.as_slice())).collect();
        let mut all: Vec<(&str, &[u8])> = vec![("plugin.toml", SMALL.as_bytes())];
        all.extend(many.iter().map(|(n, b)| (n.as_str(), *b)));
        refuses("bombs", &all, "larger than");
        refuses("text", &[("plugin.toml", &vec![b'#'; usize::try_from(limits::TEXT).unwrap() + 1])], "larger than");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_brings_nothing_of_this_computer() {
        let d = at("link");
        fs::create_dir(d.join("src")).unwrap();
        fs::write(d.join("src/plugin.toml"), SMALL).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", d.join("src/a.md")).unwrap();
        assert!(open(&d.join("src"), &d.join("to")).unwrap_err().contains("not a plain file"));
        let path = d.join("l.333plugin");
        let mut z = zip::ZipWriter::new(File::create(&path).unwrap());
        z.start_file("plugin.toml", SimpleFileOptions::default()).unwrap();
        z.write_all(SMALL.as_bytes()).unwrap();
        z.add_symlink("a.md", "/etc/passwd", SimpleFileOptions::default()).unwrap();
        z.finish().unwrap();
        assert!(open(&path, &d.join("to")).unwrap_err().contains("not a plain file"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_plugin_inside_itself_ends() {
        let d = at("nest");
        let mut inside = zipped(&d, &[("plugin.toml", SMALL.as_bytes())]);
        for i in 0..=limits::DEEP {
            let toml = format!("{SMALL}[[module]]\nid = \"m\"\nkind = \"plugin\"\nfile = \"i.333plugin\"\n");
            let bytes = fs::read(&inside).unwrap();
            fs::create_dir_all(d.join(i.to_string())).unwrap();
            inside = zipped(&d.join(i.to_string()), &[("plugin.toml", toml.as_bytes()), ("i.333plugin", &bytes)]);
            let done = open(&inside, &d.join(format!("to{i}")));
            assert_eq!(done.is_ok(), i < limits::DEEP, "{i}: {done:?}");
        }
        let _ = fs::remove_dir_all(&d);
    }
}
