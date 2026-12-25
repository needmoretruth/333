//! Puts a plugin's file into a home: opens it with `333-plugin`, says what it is and
//! whether it may take the place of the one there, puts it in with what its user
//! changed kept as it was, and goes back to the version before. The window asks for
//! this, and so do `333-mod-update` and the nano's commands: nothing here is shown.

use crate::manifest::{Allow, Kind, site_of};
use crate::store::{Ask, Before, Entry, Opened, Refused, Store, Unit, asks, is_native, may_follow};
use crate::{ENDING, limits};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The program that opens and runs plugins, beside the nano.
pub const PROGRAM: &str = n333_modkit::update::PLUGIN;

/// The longest a look into a file may take.
const LONGEST: Duration = Duration::from_secs(90);

/// The program [`PROGRAM`]: beside the nano, where the Linux packages put it, or on
/// the PATH.
#[must_use]
pub fn program(nano: &Path) -> PathBuf {
    let name = n333_modkit::os::program_name(PROGRAM);
    let dir = nano.parent();
    let places = [dir.map(|d| d.join(&name)), dir.map(|d| d.join("../lib/333").join(&name))];
    places.into_iter().flatten().find(|p| p.is_file()).unwrap_or_else(|| PathBuf::from(name))
}

/// Runs [`PROGRAM`] with `words`, ended when it takes too long; what it said.
///
/// # Errors
/// What it said was wrong.
pub fn tool(nano: &Path, words: &[&OsStr]) -> Result<String, String> {
    let mut c = Command::new(program(nano));
    c.args(words).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = n333_modkit::os::no_window(&mut c).spawn().map_err(|e| format!("{PROGRAM}: {e}"))?;
    // It says one short line, which a pipe holds: nothing to read meanwhile.
    let from = Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if from.elapsed() > LONGEST {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("it took more than {} s to open", LONGEST.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let done = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if done.status.success() {
        return Ok(text(&done.stdout));
    }
    let said = text(&done.stderr);
    Err(if said.is_empty() { format!("{PROGRAM}: {}", done.status) } else { said })
}

/// Opens the plugin `from` into the new folder `to`; the key it is signed with.
///
/// # Errors
/// Why it is not a plugin.
pub fn open(nano: &Path, from: &Path, to: &Path) -> Result<Option<String>, String> {
    let said = tool(nano, &["open".as_ref(), from.as_os_str(), to.as_os_str()])?;
    let v: serde_json::Value = serde_json::from_str(&said).map_err(|e| e.to_string())?;
    match v.get("why").and_then(|w| w.as_str()) {
        Some(why) => Err(why.to_string()),
        None => Ok(v.get("key").and_then(|k| k.as_str()).map(str::to_string)),
    }
}

/// What went wrong with a plugin's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// The file could not be read.
    Read(String),
    /// It is not a plugin.
    File(String),
    /// This home could not be written to.
    Disk(String),
}

/// A plugin looked into and not installed yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The folder it is opened in.
    pub dir: PathBuf,
    /// Its file, as it will be kept; `None` for one that is being made.
    pub file: Option<PathBuf>,
    /// What it is.
    pub opened: Opened,
    /// The key it is signed with.
    pub key: Option<String>,
    /// The folder it is being made in.
    pub making: Option<PathBuf>,
    /// The one with its id that is installed now.
    pub old: Option<Entry>,
    /// What that one says, while it can be read.
    pub was: Option<Opened>,
    /// Why it cannot take the place of that one.
    pub refused: Option<Refused>,
}

/// What a newer version does that the one before it did not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct More {
    /// Its modules, each with only what is new in it.
    pub units: Vec<Unit>,
    /// The site it asks for its next versions now, and did not before.
    pub site: Option<String>,
}

impl More {
    /// Whether it does nothing the one before did not.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.units.is_empty() && self.site.is_none()
    }
}

impl Found {
    /// How its user will have it once it is in, with `switched` and `yes` answered now:
    /// what they had of the version before goes on.
    #[must_use]
    pub fn entry(&self, switched: &BTreeMap<String, bool>, yes: &BTreeSet<String>) -> Entry {
        let id = self.opened.manifest.id.clone();
        let mut e = self.old.clone().unwrap_or(Entry { on: true, ..Entry::default() });
        e.id = id;
        e.switched.extend(switched.clone());
        e.yes.extend(yes.iter().cloned());
        e.key.clone_from(&self.key);
        e.making.clone_from(&self.making);
        // A version put off is over once a newer one is in.
        e.later = None;
        e
    }

    /// Its modules when its user switched these besides, were it on.
    #[must_use]
    pub fn units(&self, switched: &BTreeMap<String, bool>) -> Vec<Unit> {
        self.opened.units(&Entry { on: true, ..self.entry(switched, &BTreeSet::new()) })
    }

    /// What has to be asked on its own with these switched, and was not said yes to
    /// before.
    #[must_use]
    pub fn questions(&self, switched: &BTreeMap<String, bool>) -> BTreeSet<Ask> {
        let had = self.old.as_ref().map(|o| &o.yes);
        asks(&self.units(switched)).into_iter().filter(|a| !had.is_some_and(|y| y.contains(&a.word()))).collect()
    }

    /// What it does that the version installed now does not; `None` when none is, or it
    /// cannot be read any more.
    #[must_use]
    pub fn more(&self, switched: &BTreeMap<String, bool>) -> Option<More> {
        let (old, was) = (self.old.as_ref()?, self.was.as_ref()?);
        let before = was.units(&Entry { on: true, ..old.clone() });
        let site = site_of(&self.opened.manifest.updates).filter(|s| site_of(&was.manifest.updates) != Some(s)).map(str::to_string);
        Some(More { units: new_in(&before, &self.units(switched)), site })
    }

    /// Whether it may be put in with nobody asked: an update that does nothing new and
    /// asks nothing.
    #[must_use]
    pub fn is_quiet(&self) -> bool {
        let none = BTreeMap::new();
        self.refused.is_none() && self.more(&none).is_some_and(|m| m.is_empty()) && self.questions(&none).is_empty()
    }

    /// Whether it runs an ordinary program, which nothing shuts in: such a one never
    /// installs itself.
    #[must_use]
    pub fn is_native(&self) -> bool {
        self.units(&BTreeMap::new()).iter().any(|u| matches!(&u.module.what, Kind::Program(p) if is_native(p)))
    }

    /// Lets go of the files it was opened into.
    pub fn forget(&self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        let _ = self.file.as_ref().map(std::fs::remove_file);
    }
}

/// Of the modules `now` that are on, what those of `before` that were on did not do.
fn new_in(before: &[Unit], now: &[Unit]) -> Vec<Unit> {
    let had: Vec<&Unit> = before.iter().filter(|u| u.off.is_none()).collect();
    let set = |k: &str, v: &str| {
        let asked = crate::names::setting(k).is_some_and(|s| s.asks == Some(v));
        // Another value of a setting it gave already is what an update is for, unless
        // it is one that is asked about on its own.
        had.iter().any(|u| matches!(&u.module.what, Kind::Settings(s) if s.get(k).is_some_and(|w| !asked || w == v)))
    };
    let took = |f: &String| had.iter().any(|u| matches!(&u.module.what, Kind::Remove(r) if r.contains(f)));
    let same = |u: &Unit| had.iter().find(|o| o.path == u.path && o.module.what.word() == u.module.what.word());
    let new = |u: &Unit| -> Option<Unit> {
        let mut new = u.clone();
        match &mut new.module.what {
            Kind::Settings(s) => {
                s.retain(|k, v| !set(k, v));
                (!s.is_empty()).then_some(new)
            }
            Kind::Remove(f) => {
                f.retain(|f| !took(f));
                (!f.is_empty()).then_some(new)
            }
            Kind::Program(p) => {
                let Some(Kind::Program(was)) = same(u).map(|o| &o.module.what) else { return Some(new) };
                let any = was.allow.contains(&Allow::AnySite);
                p.allow.retain(|a| !(was.allow.contains(a) || any && matches!(a, Allow::Site(_))));
                if p.folder <= was.folder {
                    p.folder = 0;
                }
                let native = is_native(p) && !is_native(was);
                (native || !p.allow.is_empty() || p.folder > 0).then_some(new)
            }
            Kind::Words { language, .. } => {
                let language = language.clone();
                let knew = had.iter().any(|o| matches!(&o.module.what, Kind::Words { language: l, .. } if *l == language));
                (!knew).then_some(new)
            }
            Kind::Keep(_) | Kind::Plugin { .. } | Kind::Unknown(_) => None,
            Kind::Screen { .. } | Kind::Manual(_) | Kind::Look(_) => same(u).is_none().then_some(new),
        }
    };
    now.iter().filter(|u| u.off.is_none()).filter_map(new).collect()
}

/// Copies the file `path` where it is kept, and opens the copy: what is checked is
/// what is installed. A folder is worked in: `making`, or `path` when it is one.
///
/// # Errors
/// What is wrong with it; nothing of it is left then.
pub fn look_into(nano: &Path, store: &Store, path: &Path, making: Option<PathBuf>) -> Result<Found, Wrong> {
    let to = store.staging();
    let file = to.with_extension(ENDING);
    let done = into(nano, store, path, making, &to, &file);
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&to);
        let _ = std::fs::remove_file(&file);
    }
    done
}

fn into(nano: &Path, store: &Store, path: &Path, making: Option<PathBuf>, to: &Path, file: &Path) -> Result<Found, Wrong> {
    let folder = path.is_dir();
    if !folder {
        let size = std::fs::metadata(path).map_err(|e| Wrong::Read(e.to_string()))?.len();
        if size > limits::PACKED {
            return Err(Wrong::File(format!("larger than {} MB", limits::PACKED >> 20)));
        }
        std::fs::copy(path, file).map_err(|e| Wrong::Disk(e.to_string()))?;
    }
    let key = open(nano, if folder { path } else { file }, to).map_err(Wrong::File)?;
    let opened = Opened::read(to).map_err(|e| Wrong::File(e.0))?;
    let old = store.list().plugins.into_iter().find(|p| p.id == opened.manifest.id);
    let was = old.as_ref().and_then(|o| Opened::read(&store.open(&o.id)).ok());
    // A folder that was dropped is worked in: it has no file that could be kept.
    let making = making.or_else(|| folder.then(|| path.to_path_buf()));
    let refused =
        old.as_ref().filter(|_| making.is_none()).and_then(|o| may_follow(o, was.as_ref().map(|s| &s.manifest), &opened.manifest, key.as_deref()).err());
    Ok(Found { dir: to.to_path_buf(), file: (!folder).then(|| file.to_path_buf()), opened, key, making, old, was, refused })
}

/// Puts the opened files `from` in the place of those of `id`. The programs that may
/// hold them were let go of before: Windows does not move a folder in use.
///
/// # Errors
/// When they cannot be moved; the ones there stay.
pub fn put_open(store: &Store, id: &str, from: &Path) -> std::io::Result<()> {
    let to = store.open(id);
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    if !to.exists() {
        return std::fs::rename(from, to);
    }
    let old = store.staging();
    std::fs::rename(&to, &old)?;
    let done = std::fs::rename(from, &to);
    if done.is_err() {
        let _ = std::fs::rename(&old, &to);
    }
    let _ = std::fs::remove_dir_all(old);
    done
}

/// Installs `f`, over the version there if there is one: that one's file is kept to
/// go back to, and what its user changed goes on.
///
/// # Errors
/// When this home cannot be written to; what was there still is.
pub fn put(store: &Store, f: &Found, switched: &BTreeMap<String, bool>, yes: &BTreeSet<String>) -> std::io::Result<()> {
    let _held = store.hold();
    let mut entry = f.entry(switched, yes);
    let id = entry.id.clone();
    let (file, kept) = (store.file(&id), store.before(&id));
    // The same version again leaves the one before it as it is.
    let was = f.was.as_ref().map(|w| w.manifest.version.clone()).filter(|v| *v != f.opened.manifest.version);
    let (true, Some(version), Some(old)) = (f.file.is_some() && file.is_file(), was, f.old.as_ref().filter(|o| o.making.is_none())) else {
        put_open(store, &id, &f.dir)?;
        return finish(store, f.file.as_deref(), &file, entry, false);
    };
    if let Some(d) = kept.parent() {
        std::fs::create_dir_all(d)?;
    }
    // Under its name only once the new one is in: until then the one before that stays.
    let next = kept.with_extension("next");
    std::fs::copy(&file, &next)?;
    if let Err(e) = put_open(store, &id, &f.dir) {
        let _ = std::fs::remove_file(next);
        return Err(e);
    }
    std::fs::rename(next, kept)?;
    entry.before = Some(Before { version, key: old.key.clone() });
    finish(store, f.file.as_deref(), &file, entry, false)
}

/// Puts `f`, which the app arrived with and this home does not have, under the others
/// and switched off: nobody asked for it yet.
///
/// # Errors
/// When this home cannot be written to.
pub fn put_off(store: &Store, f: &Found) -> std::io::Result<()> {
    let _held = store.hold();
    let entry = Entry { on: false, ..f.entry(&BTreeMap::new(), &BTreeSet::new()) };
    put_open(store, &entry.id, &f.dir)?;
    let file = store.file(&entry.id);
    finish(store, f.file.as_deref(), &file, entry, true)
}

fn finish(store: &Store, from: Option<&Path>, file: &Path, entry: Entry, last: bool) -> std::io::Result<()> {
    if let Some(from) = from {
        file.parent().map_or(Ok(()), std::fs::create_dir_all)?;
        std::fs::rename(from, file)?;
    }
    let mut l = store.list();
    // Over the others: what is installed last is what its user wants to see. An update
    // stays where its user put it.
    match l.plugins.iter_mut().find(|p| p.id == entry.id) {
        Some(p) => *p = entry,
        None if last => l.plugins.push(entry),
        None => l.plugins.insert(0, entry),
    }
    store.save_list(&l)
}

/// Opens the version of `id` its last update replaced, to go back to it.
///
/// # Errors
/// When there is none, or it is not the file that was kept.
pub fn look_back(nano: &Path, store: &Store, id: &str) -> Result<Found, Wrong> {
    let list = store.list();
    let before = list.plugins.iter().find(|p| p.id == id).and_then(|p| p.before.clone()).ok_or_else(|| Wrong::Read("there is no version before".into()))?;
    let mut f = look_into(nano, store, &store.before(id), None)?;
    if f.opened.manifest.id != id || f.opened.manifest.version != before.version || f.key != before.key {
        f.forget();
        return Err(Wrong::File("it is not the version that was kept".into()));
    }
    f.refused = None;
    Ok(f)
}

/// Goes back to `f` ([`look_back`]): the version it leaves is not told of again, and
/// what its programs kept stays.
///
/// # Errors
/// When this home cannot be written to; what was there still is.
pub fn back(store: &Store, f: &Found) -> std::io::Result<()> {
    let _held = store.hold();
    put_open(store, &f.opened.manifest.id, &f.dir)?;
    let mut entry = f.entry(&BTreeMap::new(), &BTreeSet::new());
    entry.before = None;
    entry.later = f.was.as_ref().map(|w| w.manifest.version.clone());
    let (file, kept) = (store.file(&entry.id), store.before(&entry.id));
    finish(store, f.file.as_deref(), &file, entry, false)?;
    let _ = std::fs::remove_file(kept);
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const HEAD: &str = "format = 1\nid = \"p\"\nname = \"P\"\n";

    fn opened(store: &Store, text: &str) -> Found {
        let (dir, file) = (store.staging(), store.staging().with_extension(ENDING));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.toml"), format!("{HEAD}{text}")).unwrap();
        std::fs::write(&file, text).unwrap();
        let old = store.list().plugins.into_iter().find(|p| p.id == "p");
        let was = old.as_ref().and_then(|_| Opened::read(&store.open("p")).ok());
        let key = Some("333key:1:aa".to_string());
        Found { opened: Opened::read(&dir).unwrap(), dir, file: Some(file), key, making: None, old, was, refused: None }
    }

    #[test]
    fn an_update_goes_on_as_its_user_had_it_and_can_be_undone() {
        let home = std::env::temp_dir().join(format!("333-plugin-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let store = Store::of(&home);
        let module = |id: &str, more: &str| format!("[[module]]\nid = \"{id}\"\nkind = \"settings\"\n[module.set]\n{more}\n");
        let one = format!("version = \"1.0.0\"\n{}{}", module("a", "neighbours = \"5\""), module("b", "theme = \"dark\""));
        put(&store, &opened(&store, &one), &[("b".to_string(), false)].into(), &["connection=direct".to_string()].into()).unwrap();
        let mut l = store.list();
        l.plugins.first_mut().unwrap().on = false;
        l.plugins.insert(0, Entry { id: "over".into(), ..Entry::default() });
        store.save_list(&l).unwrap();

        // Another value of the same setting is no more than it did.
        let two = one.replace("1.0.0", "1.1.0").replace("\"5\"", "\"6\"");
        let f = opened(&store, &two);
        assert!(f.is_quiet() && f.more(&BTreeMap::new()).unwrap().is_empty());
        put(&store, &f, &BTreeMap::new(), &BTreeSet::new()).unwrap();
        let e = store.list().plugins.get(1).cloned().unwrap();
        assert_eq!((e.id.as_str(), e.on, e.switched.get("b"), e.yes.len()), ("p", false, Some(&false), 1), "as it was, where it was");
        assert_eq!(e.before, Some(Before { version: "1.0.0".into(), key: e.key.clone() }));
        assert_eq!((std::fs::read_to_string(store.before("p")).unwrap(), std::fs::read_to_string(store.file("p")).unwrap()), (one.clone(), two.clone()));

        // What it did not do before is said, and only that.
        let three = format!("{}{}", two.replace("1.1.0", "1.2.0"), module("c", "history = \"1\"\nneighbours = \"7\""));
        let three = format!("updates = \"https://a.org/p.txt\"\n{three}");
        let f = opened(&store, &three);
        let more = f.more(&BTreeMap::new()).unwrap();
        assert!(!f.is_quiet() && more.site.as_deref() == Some("a.org"));
        assert!(
            matches!(more.units.as_slice(), [u] if u.path == "c" && u.module.what == Kind::Settings([("history".to_string(), "1".to_string())].into())),
            "{more:?}"
        );
        assert!(f.more(&[("c".to_string(), false)].into()).unwrap().units.is_empty(), "switched off, it does nothing");

        // Back to the one before.
        let mut f = opened(&store, &one);
        std::fs::rename(store.before("p"), f.file.as_ref().unwrap()).unwrap();
        f.was = Opened::read(&store.open("p")).ok();
        back(&store, &f).unwrap();
        let e = store.list().plugins.get(1).cloned().unwrap();
        assert_eq!((e.before, e.later.as_deref(), e.on), (None, Some("1.1.0"), false));
        assert_eq!(Opened::read(&store.open("p")).unwrap().manifest.version, "1.0.0");
        assert_eq!(std::fs::read_to_string(store.file("p")).unwrap(), one);

        let _ = std::fs::remove_dir_all(home);
    }
}
