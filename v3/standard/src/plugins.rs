//! The plugins of 333 Standard as the window sees them (`spec/plugins.md`): what
//! is installed, a file being looked into before it is, the ones 333 made, and
//! what their user asks for. The library `n333-plugin` says what a plugin is; the
//! program `333-plugin` opens its file in a process of its own; `link/plugged.rs`
//! carries it out.

use n333_plugin::layers::Record;
use n333_plugin::manifest::Text;
use n333_plugin::store::{Ask as Question, Entry, Opened, Plan, Refused, Store, Unit, asks};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The program that opens and runs plugins, beside the nano.
pub const PROGRAM: &str = n333_modkit::update::PLUGIN;

/// The longest a look into a file may take.
const LONGEST: Duration = Duration::from_secs(90);

/// What the user asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Look into this file or folder, to say what it changes.
    Look(PathBuf),
    /// Work on a plugin in this folder: installed from there, and again at each change.
    Make(PathBuf),
    /// Let go of what was looked into, or of what went wrong.
    Leave,
    /// Install what was looked into, with these answers.
    Put(Answers),
    /// Switch a plugin; with what its user said yes to for it.
    On(String, bool, BTreeSet<String>, Name),
    /// Switch one module of a plugin, by its path in it.
    Module(String, String, bool, BTreeSet<String>, Name),
    /// Remove a plugin and what its programs kept.
    Remove(String),
    /// Put a plugin over the others.
    Top(String),
    /// Switch a feature the app comes with.
    Feature(String, bool),
    /// Give a setting this value, as the user's own choice.
    Choose(String, String),
    /// Let the plugins have a setting the user had changed by hand.
    GiveBack(String),
    /// Save what is on now as one plugin.
    Save(Save),
    /// Ask which plugins needmoretruth made.
    Gallery,
    /// Download the plugin `id` 333 made, and install it.
    Get(String),
    /// Write the sample plugin and the guide for an AI into this folder.
    Sample(PathBuf),
    /// Start a program that ended again.
    Again(String),
}

/// The name a node goes on under once a plugin took it to Tor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Name {
    /// The one it has.
    #[default]
    Keep,
    /// A new one.
    New,
    /// The one in this folder, put away before ([`crate::away`]).
    Kept(String),
}

/// What the user answered before a plugin is installed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers {
    /// The modules they switched, by their path in it.
    pub switched: BTreeMap<String, bool>,
    /// What they said yes to on its own.
    pub yes: BTreeSet<String>,
    /// The name the node goes on under when this takes it to Tor.
    pub name: Name,
}

/// What is on now, as one plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Save {
    /// Its name.
    pub name: String,
    /// What it says it changes.
    pub about: String,
    /// Whether the settings its maker changed by hand go with it.
    pub own: bool,
    /// The folder the file goes in.
    pub to: PathBuf,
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
    /// Why it cannot take the place of that one.
    pub refused: Option<Refused>,
}

impl Found {
    /// Its modules when its user switched these.
    #[must_use]
    pub fn units(&self, switched: &BTreeMap<String, bool>) -> Vec<Unit> {
        self.opened.units(&Entry { on: true, switched: switched.clone(), ..Entry::default() })
    }

    /// What has to be asked on its own with these switched.
    #[must_use]
    pub fn questions(&self, switched: &BTreeMap<String, bool>) -> BTreeSet<Question> {
        asks(&self.units(switched))
    }
}

/// What the modules make of the setting `name`.
#[must_use]
pub fn sets(units: &[Unit], name: &str) -> Option<String> {
    units.iter().filter(|u| u.off.is_none()).find_map(|u| match &u.module.what {
        n333_plugin::manifest::Kind::Settings(s) => s.get(name).cloned(),
        _ => None,
    })
}

/// What is being done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doing {
    /// A file is looked into.
    Look,
    /// The plugin of this id comes from 333's release.
    Get(String),
    /// It is put in, with what it changes.
    Put,
    /// What is on is saved.
    Save,
    /// The node goes on under another name.
    Name,
}

/// What went wrong: the key of its sentence in the catalogue, and what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// The catalogue's key.
    pub key: &'static str,
    /// In the words of whoever met it, for a maker.
    pub about: String,
}

/// A plugin 333 made, before it is here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// Its id.
    pub id: String,
    /// Its version.
    pub version: String,
    /// Its name.
    pub name: Text,
    /// What it changes.
    pub about: Text,
    /// Where a picture of it lies as plain pixels, for each language that has one.
    pub picture: BTreeMap<String, PathBuf>,
    /// The bytes of its file.
    pub size: u64,
}

impl Offer {
    /// Its picture in the language `code`, else in English.
    #[must_use]
    pub fn picture_in(&self, code: &str) -> Option<&PathBuf> {
        self.picture.get(code).or_else(|| self.picture.get("en")).or_else(|| self.picture.values().next())
    }
}

/// The plugins needmoretruth made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Gallery {
    /// Not asked for yet.
    #[default]
    Unasked,
    /// Being asked for.
    Asking,
    /// These.
    Here(Vec<Offer>),
    /// They could not be read.
    Failed(Trouble),
}

/// What the window knows of its plugins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// What the installed ones come to.
    pub plan: Arc<Plan>,
    /// Changes with `plan`.
    pub rev: u64,
    /// Changes when the window's own choices were changed for a plugin.
    pub window: u64,
    /// Whose value each setting has.
    pub record: Arc<Record>,
    /// What was looked into.
    pub found: Option<Arc<Found>>,
    /// What is being done.
    pub doing: Option<Doing>,
    /// What went wrong last.
    pub trouble: Option<Trouble>,
    /// The file the last save made.
    pub saved: Option<PathBuf>,
    /// Those 333 made.
    pub gallery: Gallery,
    /// What every setting is now.
    pub values: Arc<BTreeMap<String, String>>,
    /// What the app shows of the node, by the names a plugin uses.
    pub facts: Arc<BTreeMap<String, String>>,
}

impl View {
    /// Whether the feature `name` is there.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.plan.has(name)
    }

    /// The name of the plugin the module `path` is of, in the language `code`.
    #[must_use]
    pub fn whose(&self, path: &str, code: &str) -> Option<String> {
        let id = path.split('/').next()?;
        let p = self.plan.plugins.iter().find(|p| p.entry.id == id)?;
        Some(p.opened.as_ref().map_or_else(|_| id.to_string(), |o| o.manifest.name.get(code).to_string()))
    }
}

/// Puts the words and the pages of the plugins of `plan` in the window: before the
/// window's own choices are read, which can name a language a plugin adds.
pub fn show_words(plan: &Plan) {
    let ours = |path: &str| {
        let id = path.split('/').next().unwrap_or_default();
        // The words of a plugin inside another are its own maker's, whom nobody checked.
        path.matches('/').count() == 1 && plan.plugins.iter().any(|p| p.entry.id == id && is_ours(p.entry.key.as_deref()) && p.entry.making.is_none())
    };
    let sheets: Vec<_> = plan
        .words
        .iter()
        .map(|w| crate::catalog::Sheet { language: w.language.clone(), name: w.name.clone(), file: w.file.clone(), ours: ours(&w.path) })
        .collect();
    crate::catalog::lay_over(&sheets);
    let pages = plan.pages.iter().map(|p| crate::manual::Added { path: p.path.clone(), plugin: p.plugin.clone(), dir: p.dir.clone(), file: p.file.clone() });
    // One the app shows only with a plugin is not told of before.
    let without = n333_plugin::names::FEATURES.iter().filter(|f| f.apart && !plan.has(f.name)).map(|f| f.name);
    crate::manual::put(pages.collect(), !plan.has("manual"), without.collect());
}

/// The fonts the plugins bring with their words, each once.
#[must_use]
pub fn fonts(plan: &Plan) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = plan.words.iter().filter_map(|w| w.font.clone()).collect();
    all.sort();
    all.dedup();
    all
}

/// Whether `key` is 333's own.
#[must_use]
pub fn is_ours(key: Option<&str>) -> bool {
    key.is_some() && key == n333_modkit::OFFICIAL_KEY
}

/// The end of a key, short enough for a person to compare.
#[must_use]
pub fn short(key: &str) -> String {
    let hex = key.rsplit(':').next().unwrap_or(key);
    hex.get(..16).unwrap_or(hex).as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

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
pub fn tool(nano: &Path, words: &[&std::ffi::OsStr]) -> Result<String, String> {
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

/// The plain pixels of the picture `name` of the plugin opened in `dir`.
#[must_use]
pub fn pixels(dir: &Path, name: &str) -> PathBuf {
    dir.join(".px").join(name)
}

/// What the module `share` says of the plugins needmoretruth made (`share --lines plugins`).
#[must_use]
pub fn offers(nano: &Path, home: &Path, said: &str) -> Vec<Offer> {
    let to = Store::of(home).dir.join("offers");
    let mut all = read_offers(said);
    for o in &mut all {
        // Drawn from plain pixels, as every picture of a plugin.
        let drawn = |p: PathBuf| tool(nano, &["picture".as_ref(), p.as_os_str(), to.as_os_str()]).ok().map(PathBuf::from);
        o.picture = std::mem::take(&mut o.picture).into_iter().filter_map(|(lang, p)| Some((lang, drawn(p)?))).collect();
    }
    all
}

fn read_offers(said: &str) -> Vec<Offer> {
    // Where the pictures lie is said apart, a line each.
    let picture = |id: &str| -> BTreeMap<String, PathBuf> {
        let one = |l: &str| l.strip_prefix("picture ")?.strip_prefix(id)?.strip_prefix(' ')?.split_once(' ').map(|(lang, p)| (lang.into(), p.into()));
        said.lines().filter_map(one).collect()
    };
    let one = |l: &str| {
        let (size, said) = l.strip_prefix("plugin ")?.split_once(' ')?;
        let v: serde_json::Value = serde_json::from_str(said).ok()?;
        let word = |k: &str| v.get(k).and_then(|w| w.as_str()).unwrap_or_default().to_string();
        let text = |k: &str| v.get(k).and_then(|t| serde_json::from_value(t.clone()).ok()).unwrap_or_default();
        let id = Some(word("id")).filter(|i| n333_plugin::manifest::is_id(i, true))?;
        Some(Offer { picture: picture(&id), id, version: word("version"), name: text("name"), about: text("about"), size: size.parse().unwrap_or(0) })
    };
    said.lines().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_reads_and_what_is_none_is_left_out() {
        let said = r#"asking
plugin 3 {"id":"a","version":"1.0.0","name":{"en":"A","ko":"가"},"about":"b"}
picture a en /p q/a.png
picture a ko /p q/a.ko.png
plugin 3 {"id":"../x"}
plugin nonsense"#;
        let o = read_offers(said);
        assert_eq!(o.len(), 1);
        assert!(o.first().is_some_and(|o| o.name.get("ko") == "가"
            && o.size == 3
            && o.picture_in("ko") == Some(&PathBuf::from("/p q/a.ko.png"))
            && o.picture_in("fr") == Some(&PathBuf::from("/p q/a.png"))));
        assert_eq!(short("333key:1:0123456789abcdef00"), "0123 4567 89ab cdef");
        assert!(!is_ours(None) && !is_ours(Some("333key:1:00")) && is_ours(n333_modkit::OFFICIAL_KEY));
    }
}
