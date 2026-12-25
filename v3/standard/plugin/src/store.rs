//! The plugins of a home, and what they come to together.
//!
//! ```text
//! <home>/plugins/list.toml          the plugins, the highest first, their switches
//! <home>/plugins/record.toml        whose value each setting has (layers)
//! <home>/plugins/file/ID.333plugin  each plugin's file as it came, to hand on
//! <home>/plugins/before/ID.333plugin  the file an update replaced, to go back to
//! <home>/plugins/updates.toml       what the last look for newer ones found (updates)
//! <home>/plugins/open/ID/           its files, opened and checked by 333-plugin
//! <home>/plugins/data/ID/MODULE/    the folder of its program
//! ```
//!
//! A plugin inside a plugin is opened beside the files of the one it is in, in
//! `.in/MODULE/`, a name no file of a plugin can have.

use crate::layers::{Record, Values, Want};
use crate::manifest::{Allow, Bad, Kind, Manifest, Module, Program, Text, bad};
use crate::parts::Part;
use crate::{ENDING, MANIFEST, limits, names};
use n333_modkit::installed::replace;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// The folder of the plugins in a home.
pub const DIR: &str = "plugins";

/// Where the opened files of a plugin inside a plugin are.
pub const INNER: &str = ".in";

/// What the node says of itself beside its name: empty while the feature `tags`
/// is away. No plugin can give them a value.
pub const TAG_AFFILIATION: &str = "tag.affiliation";
/// See [`TAG_AFFILIATION`].
pub const TAG_MESSAGE: &str = names::MESSAGE;

/// What the user is asked about on its own: an ordinary program, which nothing
/// shuts in.
pub const NATIVE: &str = "native";

/// One plugin of the home, as its user has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The plugin's id.
    pub id: String,
    /// Whether it is on.
    #[serde(default)]
    pub on: bool,
    /// The modules its user switched, by their path inside it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub switched: BTreeMap<String, bool>,
    /// What its user said yes to when asked on its own ([`Ask::word`]).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub yes: BTreeSet<String>,
    /// The key its file was signed with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The folder it is being made in: read from there, and again when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub making: Option<PathBuf>,
    /// The version the last update replaced, kept to go back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Before>,
    /// A newer version its user put off or went back from: they are not told of it
    /// again, and it does not install itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later: Option<String>,
}

/// A version that was installed before the one that is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    /// Its version.
    pub version: String,
    /// The key its file was signed with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// The plugins of a home, the highest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    /// The features of the app its user switched off themselves.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub away: BTreeSet<String>,
    /// The features they want whatever a plugin says.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub kept: BTreeSet<String>,
    /// The plugins.
    #[serde(default, rename = "plugin")]
    pub plugins: Vec<Entry>,
}

/// Every file 333 makes in `<home>/plugins`, whoever writes it: the list, whose value
/// each setting has, the newer versions found and told of, the mark of a window that is
/// opening, the lock of the list, and the key plugins made here are signed with.
/// Emptying a home takes what is named here and in [`FOLDERS`], and leaves the rest as
/// somebody's own (`n333_run_std::clear`).
pub const FILES: [&str; 7] = ["list.toml", "record.toml", "updates.toml", "told.toml", "opening", "lock", "key"];
/// Every folder 333 makes there.
pub const FOLDERS: [&str; 6] = ["file", "before", "look", "open", "data", "offers"];

/// The places of a home's plugins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    /// `<home>/plugins`.
    pub dir: PathBuf,
}

pub(crate) fn read<T: Default + serde::de::DeserializeOwned>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

impl Store {
    /// The plugins of the home at `home`.
    #[must_use]
    pub fn of(home: &Path) -> Self {
        Self { dir: home.join(DIR) }
    }

    /// The list as it is saved.
    #[must_use]
    pub fn list(&self) -> List {
        read(&self.dir.join("list.toml"))
    }

    /// Whose value each setting has, as it is saved.
    #[must_use]
    pub fn record(&self) -> Record {
        read(&self.dir.join("record.toml"))
    }

    pub(crate) fn write(&self, name: &str, text: Result<String, toml::ser::Error>) -> io::Result<()> {
        debug_assert!(FILES.contains(&name), "{name} is not in FILES: emptying a home would leave it");
        std::fs::create_dir_all(&self.dir)?;
        n333_modkit::os::make_private_dir(&self.dir)?;
        replace(&self.dir.join(name), text.map_err(io::Error::other)?.as_bytes())
    }

    /// Saves the list, whole or not at all.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn save_list(&self, list: &List) -> io::Result<()> {
        self.write("list.toml", toml::to_string(list))
    }

    /// Saves whose value each setting has, whole or not at all.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn save_record(&self, record: &Record) -> io::Result<()> {
        self.write("record.toml", toml::to_string(record))
    }

    /// The file plugin `id` came in.
    #[must_use]
    pub fn file(&self, id: &str) -> PathBuf {
        self.dir.join("file").join(format!("{id}.{ENDING}"))
    }

    /// The file the last update of plugin `id` replaced.
    #[must_use]
    pub fn before(&self, id: &str) -> PathBuf {
        self.dir.join("before").join(format!("{id}.{ENDING}"))
    }

    /// A folder that is not there yet, for files that are being looked into.
    #[must_use]
    pub fn staging(&self) -> PathBuf {
        let dir = self.dir.join("look");
        let _ = std::fs::create_dir_all(&dir);
        let _ = n333_modkit::os::make_private_dir(&self.dir);
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
        dir.join(format!("{now}-{}", std::process::id()))
    }

    /// Holds the list while it is changed: the window and a command of the nano may
    /// both be at it. Free again when what this gives is dropped.
    #[must_use]
    pub fn hold(&self) -> Option<std::fs::File> {
        std::fs::create_dir_all(&self.dir).ok()?;
        let f = std::fs::File::options().write(true).create(true).truncate(false).open(self.dir.join("lock")).ok()?;
        f.lock().ok().map(|()| f)
    }

    /// The key the plugins made in this home are signed with, as others see it; `None`
    /// until one was saved.
    #[must_use]
    pub fn signer(&self) -> Option<String> {
        let seed: [u8; 32] = std::fs::read(self.dir.join("key")).ok()?.try_into().ok()?;
        Some(n333_modkit::SourceKey::of_seed(&n333_crypto::Seed::from_bytes(seed)).text())
    }

    /// The folder its files are opened in.
    #[must_use]
    pub fn open(&self, id: &str) -> PathBuf {
        self.dir.join("open").join(id)
    }

    /// The folder of what its programs keep; that of the program at `path` is in it.
    #[must_use]
    pub fn data(&self, id: &str) -> PathBuf {
        self.dir.join("data").join(id)
    }
}

/// A plugin as its opened files say it.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    /// The folder of its files.
    pub dir: PathBuf,
    /// What it says.
    pub manifest: Manifest,
    /// The plugins inside it, by the module that holds them.
    pub inner: BTreeMap<String, Opened>,
}

impl Opened {
    /// Reads the plugin opened in `dir`.
    ///
    /// # Errors
    /// When it is not one.
    pub fn read(dir: &Path) -> Result<Self, Bad> {
        Self::read_at(dir, 0)
    }

    fn read_at(dir: &Path, deep: usize) -> Result<Self, Bad> {
        if deep > limits::DEEP {
            return Err(bad(format!("more than {} plugins inside one another", limits::DEEP)));
        }
        let text = std::fs::read_to_string(dir.join(MANIFEST)).map_err(|e| bad(format!("{MANIFEST}: {e}")))?;
        let manifest = Manifest::parse(&text)?;
        let mut inner = BTreeMap::new();
        for m in &manifest.modules {
            if let Kind::Plugin { file, .. } = &m.what {
                let it = Self::read_at(&dir.join(INNER).join(&m.id), deep + 1).map_err(|e| bad(format!("{file}: {e}")))?;
                inner.insert(m.id.clone(), it);
            }
        }
        Ok(Self { dir: dir.to_path_buf(), manifest, inner })
    }

    /// Its modules, those of the plugins inside it after the module that holds
    /// them, each with whether it is on for `entry`.
    #[must_use]
    pub fn units(&self, entry: &Entry) -> Vec<Unit> {
        let mut out = Vec::new();
        let start = if entry.on { None } else { Some(Off::Plugin) };
        self.gather("", start.as_ref(), &entry.switched, &BTreeMap::new(), &mut out);
        out
    }

    /// `above`: why nothing in this plugin is on. `set`: how the plugins around it
    /// have its modules, by their path from here.
    fn gather(&self, before: &str, above: Option<&Off>, switched: &BTreeMap<String, bool>, set: &BTreeMap<String, bool>, out: &mut Vec<Unit>) {
        let path = |id: &str| if before.is_empty() { id.to_string() } else { format!("{before}/{id}") };
        let on = |m: &Module| switched.get(&path(&m.id)).or_else(|| set.get(&m.id)).copied().unwrap_or(m.on) && !matches!(m.what, Kind::Unknown(_));
        // What a module needs may itself need another: off until nothing changes.
        let mut off: BTreeMap<&str, Off> = BTreeMap::new();
        for m in &self.manifest.modules {
            if let Kind::Unknown(_) = m.what {
                off.insert(&m.id, Off::Unknown);
            } else if !on(m) {
                off.insert(&m.id, Off::Chosen);
            }
        }
        loop {
            let more: Vec<(&str, Off)> = self
                .manifest
                .modules
                .iter()
                .filter(|m| !off.contains_key(m.id.as_str()))
                .filter_map(|m| m.needs.iter().find(|n| off.contains_key(n.as_str())).map(|n| (m.id.as_str(), Off::Needs(n.clone()))))
                .collect();
            if more.is_empty() {
                break;
            }
            off.extend(more);
        }
        for m in &self.manifest.modules {
            let why = above.cloned().or_else(|| off.get(m.id.as_str()).cloned());
            let at = path(&m.id);
            out.push(Unit { path: at.clone(), dir: self.dir.clone(), module: m.clone(), chosen: on(m), off: why.clone() });
            if let (Kind::Plugin { off, on, .. }, Some(inner)) = (&m.what, self.inner.get(&m.id)) {
                let start = format!("{}/", m.id);
                let mut mine: BTreeMap<String, bool> = off.iter().map(|p| (p.clone(), false)).chain(on.iter().map(|p| (p.clone(), true))).collect();
                mine.extend(set.iter().filter_map(|(p, v)| Some((p.strip_prefix(&start)?.to_string(), *v))));
                let above = why.map(|w| if w == Off::Plugin { w } else { Off::Around(m.id.clone()) });
                inner.gather(&at, above.as_ref(), switched, &mine, out);
            }
        }
    }
}

/// Why a module does nothing now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Off {
    /// Its own switch is off.
    Chosen,
    /// Its plugin is off.
    Plugin,
    /// The module that holds its plugin is off.
    Around(String),
    /// It needs this module, which is off.
    Needs(String),
    /// This build does not know its kind.
    Unknown,
}

/// A module of a plugin of the home.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// Its path inside the plugin (`module`, `module/module`).
    pub path: String,
    /// The folder of its plugin's files.
    pub dir: PathBuf,
    /// What it is.
    pub module: Module,
    /// Whether its own switch is on.
    pub chosen: bool,
    /// Why it does nothing, or `None` while it does.
    pub off: Option<Off>,
}

/// Something the user is asked about on its own before a plugin does it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// A setting that shows others more of the user or takes a protection away.
    Setting(String, String),
    /// Ordinary programs, which nothing shuts in.
    Native,
}

impl Ask {
    /// The word an answer is kept under.
    #[must_use]
    pub fn word(&self) -> String {
        match self {
            Self::Setting(name, value) => format!("{name}={value}"),
            Self::Native => NATIVE.to_string(),
        }
    }
}

/// The word a program's module is for this system in `native`.
#[must_use]
pub fn system() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Whether a program runs as an ordinary one here: it has a file for this system
/// and none that runs shut in.
#[must_use]
pub fn is_native(p: &Program) -> bool {
    p.file.is_none() && p.native.contains_key(&system())
}

/// What a plugin's modules that are on ask of the user on its own.
#[must_use]
pub fn asks(units: &[Unit]) -> BTreeSet<Ask> {
    let mut out = BTreeSet::new();
    for u in units.iter().filter(|u| u.off.is_none()) {
        match &u.module.what {
            Kind::Settings(set) => {
                for (k, v) in set {
                    if names::setting(k).is_some_and(|s| s.asks == Some(v.as_str())) {
                        out.insert(Ask::Setting(k.clone(), v.clone()));
                    }
                }
            }
            Kind::Program(p) if is_native(p) => {
                out.insert(Ask::Native);
            }
            _ => {}
        }
    }
    out
}

/// A module that is on, by its whole path (`plugin/module`), with what it needs
/// to be shown or run.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// `plugin/module`.
    pub path: String,
    /// The plugin's name.
    pub plugin: Text,
    /// The folder of its files.
    pub dir: PathBuf,
    /// The module's name.
    pub name: Text,
    /// The file, by the language's code.
    pub file: Text,
}

/// Words a module brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// `plugin/module`.
    pub path: String,
    /// The language's code.
    pub language: String,
    /// Its name in itself.
    pub name: String,
    /// The file.
    pub file: PathBuf,
    /// Its font.
    pub font: Option<PathBuf>,
}

/// A screen a module brings.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// `plugin/module`.
    pub path: String,
    /// The folder of its files.
    pub dir: PathBuf,
    /// Its name.
    pub name: Text,
    /// Where it is.
    pub place: String,
    /// What it shows until its program says otherwise.
    pub parts: Vec<Part>,
    /// The program that hears it, by its whole path.
    pub program: Option<String>,
}

/// A program a module brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runs {
    /// `plugin/module`.
    pub path: String,
    /// Its name.
    pub name: Text,
    /// The folder of its plugin's files.
    pub dir: PathBuf,
    /// The folder of what it keeps.
    pub data: PathBuf,
    /// What it is and what it may use.
    pub program: Program,
}

/// A plugin of the home with its modules.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// What the user has of it.
    pub entry: Entry,
    /// What it says, or why it cannot be read any more.
    pub opened: Result<Opened, Bad>,
    /// Its modules.
    pub units: Vec<Unit>,
}

/// What the plugins of a home come to together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// The plugins, the highest first.
    pub plugins: Vec<Shown>,
    /// The features its user switched off themselves.
    pub own_away: BTreeSet<String>,
    /// The features that stay whatever a plugin says: its user's, and those a
    /// plugin keeps from the ones under it.
    pub kept: BTreeSet<String>,
    /// Every feature that is away, by its name, with the module that takes it
    /// away (empty for the user).
    pub away: BTreeMap<String, String>,
    /// What the plugins want settings to be, the highest first.
    pub wants: Vec<Want>,
    /// The pages of the manual.
    pub pages: Vec<Page>,
    /// The words, the highest first.
    pub words: Vec<Words>,
    /// The screens.
    pub screens: Vec<Screen>,
    /// The programs.
    pub programs: Vec<Runs>,
    /// The look: its folder, with its module.
    pub look: Option<(String, PathBuf)>,
}

impl Plan {
    /// What the plugins of `store` come to.
    #[must_use]
    pub fn read(store: &Store) -> Self {
        Self::of(store, store.list())
    }

    /// What the plugins of `list` come to, opened in `store`.
    #[must_use]
    pub fn of(store: &Store, list: List) -> Self {
        let mut plan = Self { own_away: list.away.clone(), kept: list.kept.clone(), ..Self::default() };
        for name in &list.away {
            plan.take_away(name, "");
        }
        // A feature that is away until somebody has it: its user switching it on is what
        // starts its module, as a plugin that brings it does.
        for m in list.kept.iter().filter_map(|name| names::feature_of(name)).filter(|f| f.apart).filter_map(|f| f.module) {
            plan.wants.push(Want { name: format!("module.{m}"), value: "on".into(), by: String::new(), over: false });
        }
        for entry in list.plugins {
            let opened = Opened::read(&store.open(&entry.id));
            let units = opened.as_ref().map(|o| o.units(&entry)).unwrap_or_default();
            if let Ok(o) = &opened {
                units.iter().filter(|u| u.off.is_none()).for_each(|u| plan.put(store, &entry, o, u));
            }
            plan.plugins.push(Shown { entry, opened, units });
        }
        for f in names::FEATURES.iter().filter(|f| f.apart) {
            if !plan.kept.contains(f.name) {
                plan.away.entry(f.name.to_string()).or_default();
            }
        }
        plan
    }

    /// What every setting is to be, the highest first, with what the programs that
    /// are on said since (`said`, by their path): over the values of their own
    /// plugin, under those of the plugins above it.
    #[must_use]
    pub fn wants_with(&self, said: &BTreeMap<String, Values>) -> Vec<Want> {
        let of = |path: &str| path.split('/').next().and_then(|id| self.plugins.iter().position(|p| p.entry.id == id));
        let mut out = self.wants.clone();
        for r in self.programs.iter().filter(|r| r.program.allow.contains(&Allow::Settings)) {
            let mine = of(&r.path);
            for (name, value) in said.get(&r.path).into_iter().flatten() {
                let at = out.iter().position(|w| !w.over && of(&w.by) >= mine).unwrap_or(out.len());
                out.insert(at, Want { name: name.clone(), value: value.clone(), by: r.path.clone(), over: false });
            }
        }
        out
    }

    /// Whether the feature `name` is there.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        !self.away.contains_key(name)
    }

    fn take_away(&mut self, name: &str, by: &str) {
        let Some(f) = names::feature_of(name) else { return };
        self.away.entry(name.to_string()).or_insert_with(|| by.to_string());
        if let Some(m) = f.module {
            self.wants.insert(0, Want { name: format!("module.{m}"), value: "off".into(), by: by.to_string(), over: true });
        }
        if name == "tags" {
            for what in [TAG_AFFILIATION, TAG_MESSAGE] {
                self.wants.insert(0, Want { name: what.into(), value: String::new(), by: by.to_string(), over: true });
            }
        }
    }

    fn put(&mut self, store: &Store, entry: &Entry, opened: &Opened, u: &Unit) {
        let path = format!("{}/{}", entry.id, u.path);
        match &u.module.what {
            Kind::Settings(set) => {
                for (name, value) in set {
                    let asked = names::setting(name).is_some_and(|s| s.asks == Some(value.as_str()));
                    if names::setting(name).is_none() || (asked && !entry.yes.contains(&Ask::Setting(name.clone(), value.clone()).word())) {
                        continue;
                    }
                    self.wants.push(Want { name: name.clone(), value: value.clone(), by: path.clone(), over: asked });
                }
            }
            Kind::Remove(features) => {
                let kept = self.kept.clone();
                features.iter().filter(|f| !kept.contains(*f)).for_each(|f| self.take_away(f, &path));
            }
            Kind::Keep(features) => self.kept.extend(features.iter().filter(|f| !self.away.contains_key(*f)).cloned()),
            Kind::Manual(file) => {
                self.pages.push(Page { path, plugin: opened.manifest.name.clone(), dir: u.dir.clone(), name: u.module.name.clone(), file: file.clone() });
            }
            Kind::Words { language, name, file, font } => {
                let font = font.as_ref().map(|f| u.dir.join(f));
                self.words.push(Words { path, language: language.clone(), name: name.clone(), file: u.dir.join(file), font });
            }
            Kind::Screen { place, parts, program } => {
                let beside = path.rsplit_once('/').map_or("", |(p, _)| p).to_string();
                self.screens.push(Screen {
                    path,
                    dir: u.dir.clone(),
                    name: u.module.name.clone(),
                    place: place.clone(),
                    parts: parts.clone(),
                    program: program.as_ref().map(|p| format!("{beside}/{p}")),
                });
            }
            Kind::Program(p) => {
                if is_native(p) && !entry.yes.contains(NATIVE) || (p.file.is_none() && !is_native(p)) {
                    return;
                }
                let data = store.data(&entry.id).join(u.path.replace('/', "."));
                self.programs.push(Runs { path, name: u.module.name.clone(), dir: u.dir.clone(), data, program: p.clone() });
            }
            Kind::Look(folder) => {
                self.look.get_or_insert((path, u.dir.join(folder)));
            }
            Kind::Plugin { .. } | Kind::Unknown(_) => {}
        }
    }
}

/// Why a plugin's file cannot take the place of the one that is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The one there was signed, and this one is not.
    Unsigned,
    /// It is signed with a key the one there does not name.
    OtherMaker,
    /// Its version is lower than that of the one there.
    Older,
}

/// Whether the file of `now`, signed with `key`, may take the place of the plugin
/// `old`, which says `said`: signed with the same key, or one the old one named for
/// this, and no older.
///
/// # Errors
/// Why it may not.
pub fn may_follow(old: &Entry, said: Option<&Manifest>, now: &Manifest, key: Option<&str>) -> Result<(), Refused> {
    let older = said.is_some_and(|m| n333_modkit::manifest::newer(&m.version, &now.version));
    match (&old.key, key) {
        (Some(_), None) => Err(Refused::Unsigned),
        (Some(was), Some(is)) if was != is && !said.is_some_and(|m| m.next.iter().any(|n| n == is)) => Err(Refused::OtherMaker),
        _ if older => Err(Refused::Older),
        _ => Ok(()),
    }
}

/// What goes into a plugin made of the ones that are on.
#[derive(Clone, Debug, Default)]
pub struct Bundle {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// What it says it changes.
    pub about: String,
    /// Settings its maker changed by hand, to go with it; empty for none.
    pub own: Values,
}

/// A plugin made of the plugins of `plan` that are on, each whole and as its
/// maker signed it, with the switches as they are now: its `plugin.toml`, and
/// the plugins to put beside it, by the name of their file there.
///
/// # Errors
/// When there is nothing to put in it.
pub fn bundle(plan: &Plan, b: &Bundle) -> Result<(String, Vec<(String, String)>), Bad> {
    let mut modules: Vec<toml::Value> = Vec::new();
    let mut files = Vec::new();
    let mut put = |id: String, kind: &str, more: Vec<(&str, toml::Value)>| {
        let mut t = toml::Table::new();
        t.insert("id".into(), id.into());
        t.insert("kind".into(), kind.into());
        more.into_iter().for_each(|(k, v)| drop(t.insert(k.into(), v)));
        modules.push(t.into());
    };
    let called = |en: &str, ko: &str| toml::Value::Table([("en", en), ("ko", ko)].into_iter().map(|(k, v)| (k.to_string(), v.into())).collect());
    let texts = |v: Vec<String>| toml::Value::Array(v.into_iter().map(Into::into).collect());
    // The modules the user's own features started go with them, unless set by hand.
    let mut own = b.own.clone();
    for w in plan.wants.iter().filter(|w| w.by.is_empty() && !w.over) {
        own.entry(w.name.clone()).or_insert_with(|| w.value.clone());
    }
    if !own.is_empty() {
        let set: toml::Table = own.iter().map(|(k, v)| (k.clone(), v.clone().into())).collect();
        put("own-settings".into(), "settings", vec![("name", called("Settings of my own", "직접 바꾼 설정")), ("set", set.into())]);
    }
    if !plan.own_away.is_empty() {
        put("own-less".into(), "remove", vec![("name", called("Features taken out", "뺀 기능")), ("features", texts(plan.own_away.iter().cloned().collect()))]);
    }
    if !plan.kept.is_empty() {
        put("own-kept".into(), "keep", vec![("name", called("Features left in", "남긴 기능")), ("features", texts(plan.kept.iter().cloned().collect()))]);
    }
    for p in plan.plugins.iter().filter(|p| p.entry.on) {
        let Ok(o) = &p.opened else { continue };
        let file = format!("plugins/{}.{ENDING}", p.entry.id);
        let of = |on: bool| texts(p.units.iter().filter(|u| p.entry.switched.get(&u.path) == Some(&on)).map(|u| u.path.clone()).collect());
        let name = toml::Value::try_from(&o.manifest.name).map_err(|e| bad(e.to_string()))?;
        put(p.entry.id.replace('.', "-"), "plugin", vec![("name", name), ("file", file.clone().into()), ("off", of(false)), ("with", of(true))]);
        files.push((p.entry.id.clone(), file));
    }
    if modules.is_empty() {
        return Err(bad("nothing is on"));
    }
    let mut t = toml::Table::new();
    t.insert("format".into(), i64::from(crate::FORMAT).into());
    for (k, v) in [("id", &b.id), ("name", &b.name), ("version", &b.version), ("about", &b.about)] {
        if !v.is_empty() {
            t.insert(k.into(), v.clone().into());
        }
    }
    t.insert("module".into(), modules.into());
    let text = toml::to_string_pretty(&t).map_err(|e| bad(e.to_string()))?;
    Manifest::parse(&text)?;
    Ok((text, files))
}

/// Whether a program may use `what`.
#[must_use]
pub fn may(p: &Program, what: &Allow) -> bool {
    p.allow.contains(what)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn store(tag: &str) -> Store {
        let home = std::env::temp_dir().join(format!("n333-plugin-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        Store::of(&home)
    }

    fn put(s: &Store, dir: &Path, text: &str) {
        let dir = s.dir.join("open").join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST), text).unwrap();
    }

    fn entry(id: &str) -> Entry {
        Entry { id: id.into(), on: true, ..Entry::default() }
    }

    const ONE: &str = r#"
format = 1
id = "one"
name = "One"
[[module]]
id = "tor"
kind = "settings"
set = { connection = "tor", kill-switch = "off" }
[[module]]
id = "less"
kind = "remove"
features = ["archive"]
[[module]]
id = "page"
kind = "manual"
file = "a.md"
needs = ["less"]
[[module]]
id = "extra"
kind = "manual"
file = "b.md"
on = false
"#;

    const TWO: &str = r#"
format = 1
id = "two"
name = "Two"
[[module]]
id = "first"
kind = "plugin"
file = "one.333plugin"
off = ["less"]
with = ["extra"]
[[module]]
id = "fewer"
kind = "settings"
set = { neighbours = 3 }
"#;

    #[test]
    fn a_module_goes_off_with_what_it_needs() {
        let s = store("needs");
        put(&s, Path::new("one"), ONE);
        let mut e = entry("one");
        let on = |e: &Entry| {
            let p = Plan::of(&s, List { plugins: vec![e.clone()], ..List::default() });
            p.plugins.first().unwrap().units.iter().map(|u| u.off.clone()).collect::<Vec<_>>()
        };
        assert_eq!(on(&e), [None, None, None, Some(Off::Chosen)]);
        e.switched.insert("less".into(), false);
        assert_eq!(on(&e), [None, Some(Off::Chosen), Some(Off::Needs("less".into())), Some(Off::Chosen)]);
        e.on = false;
        assert!(on(&e).iter().all(|o| *o == Some(Off::Plugin)));
        let _ = std::fs::remove_dir_all(s.dir.parent().unwrap());
    }

    #[test]
    fn what_takes_a_protection_away_waits_for_a_yes() {
        let s = store("ask");
        put(&s, Path::new("one"), ONE);
        let mut e = entry("one");
        let plan = |e: &Entry| Plan::of(&s, List { plugins: vec![e.clone()], ..List::default() });
        let p = plan(&e);
        assert_eq!(asks(&p.plugins.first().unwrap().units).into_iter().map(|a| a.word()).collect::<Vec<_>>(), ["kill-switch=off"]);
        assert!(!p.wants.iter().any(|w| w.name == "kill-switch") && p.wants.iter().any(|w| w.name == "connection"));
        assert!(!p.has("archive") && p.has("share"));
        e.yes.insert("kill-switch=off".into());
        assert!(plan(&e).wants.iter().any(|w| w.name == "kill-switch" && w.over));
        let _ = std::fs::remove_dir_all(s.dir.parent().unwrap());
    }

    #[test]
    fn a_plugin_inside_a_plugin_has_the_switches_of_both() {
        let s = store("inner");
        put(&s, Path::new("two"), TWO);
        put(&s, &Path::new("two").join(INNER).join("first"), ONE);
        let mut e = entry("two");
        let plan = |e: &Entry| Plan::of(&s, List { plugins: vec![e.clone()], ..List::default() });
        let p = plan(&e);
        let on: Vec<&str> = p.plugins.first().unwrap().units.iter().filter(|u| u.off.is_none()).map(|u| u.path.as_str()).collect();
        assert_eq!(on, ["first", "first/tor", "first/extra", "fewer"]);
        assert_eq!(p.pages.first().unwrap().path, "two/first/extra");
        e.switched.insert("first/less".into(), true);
        assert!(!plan(&e).has("archive"), "its user's own switch wins");
        e.switched.insert("first".into(), false);
        assert_eq!(plan(&e).plugins.first().unwrap().units.get(1).unwrap().off, Some(Off::Around("first".into())));
        let _ = std::fs::remove_dir_all(s.dir.parent().unwrap());
    }

    #[test]
    fn what_is_on_now_goes_into_one_plugin() {
        let s = store("bundle");
        put(&s, Path::new("one"), ONE);
        let mut e = entry("one");
        e.switched.insert("less".into(), false);
        e.switched.insert("extra".into(), true);
        let list = List { away: ["update".to_string()].into(), kept: BTreeSet::new(), plugins: vec![e, Entry { on: false, ..entry("gone") }] };
        let b = Bundle { id: "mine".into(), name: "Mine".into(), own: [("relay".to_string(), "off".to_string())].into(), ..Bundle::default() };
        let (text, files) = bundle(&Plan::of(&s, list), &b).unwrap();
        assert_eq!(files, [("one".to_string(), "plugins/one.333plugin".to_string())]);
        // Opened elsewhere, it says the same.
        let t = store("bundle-there");
        put(&t, Path::new("mine"), &text);
        put(&t, &Path::new("mine").join(INNER).join("one"), ONE);
        let p = Plan::of(&t, List { plugins: vec![entry("mine")], ..List::default() });
        let on: Vec<&str> = p.plugins.first().unwrap().units.iter().filter(|u| u.off.is_none()).map(|u| u.path.as_str()).collect();
        assert_eq!(on, ["own-settings", "own-less", "one", "one/tor", "one/extra"]);
        assert!(!p.has("update") && p.has("archive"));
        for x in [s, t] {
            let _ = std::fs::remove_dir_all(x.dir.parent().unwrap());
        }
    }

    #[test]
    fn a_feature_its_user_switched_on_starts_its_module_and_goes_into_a_plugin_whole() {
        let s = store("kept");
        let mail = |p: &Plan| p.wants_with(&BTreeMap::new()).iter().find(|w| w.name == "module.mail").map(|w| w.value.clone());
        assert_eq!(mail(&Plan::of(&s, List::default())), None, "away until somebody has it, and nobody's setting");
        let p = Plan::of(&s, List { kept: ["letters".to_string(), "archive".to_string()].into(), ..List::default() });
        assert!(p.has("letters"));
        assert_eq!(mail(&p).as_deref(), Some("on"));
        assert_eq!(p.wants.len(), 1, "a feature that is there anyway starts nothing");
        let (text, _) = bundle(&p, &Bundle { id: "mine".into(), name: "Mine".into(), ..Bundle::default() }).unwrap();
        let t = store("kept-there");
        put(&t, Path::new("mine"), &text);
        let there = Plan::of(&t, List { plugins: vec![entry("mine")], ..List::default() });
        assert!(there.has("letters"));
        assert_eq!(mail(&there).as_deref(), Some("on"));
        for x in [s, t] {
            let _ = std::fs::remove_dir_all(x.dir.parent().unwrap());
        }
    }

    #[test]
    fn what_a_program_set_goes_when_it_does() {
        let s = store("said");
        let program = "format = 1\nid = \"p\"\nname = \"P\"\n[[module]]\nid = \"d\"\nkind = \"settings\"\nset = { neighbours = 5 }\n[[module]]\nid = \"r\"\nkind = \"program\"\nfile = \"a.rhai\"\nallow = [\"settings\"]\n";
        put(&s, Path::new("p"), program);
        put(&s, Path::new("one"), ONE);
        let said: BTreeMap<String, Values> = [("p/r".to_string(), [("neighbours".to_string(), "9".to_string())].into())].into();
        let first = |list: Vec<Entry>| {
            let w = Plan::of(&s, List { plugins: list, ..List::default() }).wants_with(&said);
            w.into_iter().find(|w| w.name == "neighbours").map(|w| w.value)
        };
        assert_eq!(first(vec![entry("one"), entry("p")]).as_deref(), Some("9"));
        let mut off = entry("p");
        off.switched.insert("r".into(), false);
        assert_eq!(first(vec![off]).as_deref(), Some("5"));
        let _ = std::fs::remove_dir_all(s.dir.parent().unwrap());
    }

    #[test]
    fn only_the_same_maker_replaces_a_signed_plugin() {
        let signed = Entry { key: Some("333key:1:aa".into()), ..entry("a") };
        let said = Manifest { next: vec!["333key:1:bb".into()], ..Manifest::default() };
        assert_eq!(may_follow(&entry("a"), None, &said, None), Ok(()));
        assert_eq!(may_follow(&signed, Some(&said), &said, Some("333key:1:aa")), Ok(()));
        assert_eq!(may_follow(&signed, Some(&said), &said, Some("333key:1:bb")), Ok(()), "the key it named");
        assert_eq!(may_follow(&signed, Some(&said), &said, Some("333key:1:cc")), Err(Refused::OtherMaker));
        assert_eq!(may_follow(&signed, Some(&said), &said, None), Err(Refused::Unsigned));
        let of = |v: &str| Manifest { version: v.into(), ..said.clone() };
        assert_eq!(may_follow(&signed, Some(&of("1.10.0")), &of("1.9.0"), Some("333key:1:aa")), Err(Refused::Older));
        assert_eq!(may_follow(&signed, Some(&of("1.9.0")), &of("1.10.0"), Some("333key:1:aa")), Ok(()));
        assert_eq!(may_follow(&signed, Some(&of("1.9.0")), &of("1.10.0"), Some("333key:1:cc")), Err(Refused::OtherMaker));
    }
}
