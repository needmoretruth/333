//! What a plugin's `plugin.toml` says.

use crate::parts::Part;
use crate::{FORMAT, limits, names};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Why a plugin cannot be used, in the words of its maker's language (English):
/// the window says in its own what kind of thing went wrong, and shows this
/// under it, for the maker or the AI that helps them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bad(pub String);

impl std::fmt::Display for Bad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub(crate) fn bad(why: impl Into<String>) -> Bad {
    Bad(why.into())
}

/// Words a person reads: one text, or one for each language by its code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    /// The same in every language.
    One(String),
    /// By the language's code.
    Each(BTreeMap<String, String>),
}

impl Default for Text {
    fn default() -> Self {
        Self::One(String::new())
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Self::One(s.to_string())
    }
}

impl Text {
    /// The text in the language `code`, else in English, else the first there is.
    #[must_use]
    pub fn get(&self, code: &str) -> &str {
        match self {
            Self::One(s) => s,
            Self::Each(m) => m.get(code).or_else(|| m.get("en")).or_else(|| m.values().next()).map_or("", String::as_str),
        }
    }

    /// Whether it says nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::One(s) => s.trim().is_empty(),
            Self::Each(m) => m.values().all(|s| s.trim().is_empty()),
        }
    }
}

/// A plugin, as its `plugin.toml` says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    /// The version of the format it is written in.
    pub format: u32,
    /// What tells it from every other plugin.
    pub id: String,
    /// Its name.
    pub name: Text,
    /// Its version.
    pub version: String,
    /// What it changes, in two or three sentences.
    pub about: Text,
    /// Who made it, in their own words: nobody checks it.
    pub maker: String,
    /// The keys (`333key:...`) that may sign its next versions besides its own.
    pub next: Vec<String>,
    /// Where its maker says which version is the newest ([`crate::fresh`]); empty
    /// for one that is updated only with a file.
    pub updates: String,
    /// A picture of what it looks like, or one for each language; empty for none.
    pub picture: Text,
    /// What it is made of.
    pub modules: Vec<Module>,
}

/// One module of a plugin.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    /// What tells it from the plugin's others.
    pub id: String,
    /// Its name.
    pub name: Text,
    /// What it does.
    pub about: Text,
    /// The heading it stands under in the list of modules.
    pub group: Text,
    /// Whether it is on when the plugin is installed.
    pub on: bool,
    /// The modules of the same plugin it does nothing without.
    pub needs: Vec<String>,
    /// What it is.
    pub what: Kind,
}

/// The kinds of module.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Values for settings of the app.
    Settings(BTreeMap<String, String>),
    /// Features of the app that go away.
    Remove(Vec<String>),
    /// Features that stay though a plugin under this one takes them away.
    Keep(Vec<String>),
    /// A page of the manual: its file by the language's code.
    Manual(Text),
    /// Words of the app said another way, or a language it does not have.
    Words {
        /// The language's code.
        language: String,
        /// Its name in itself, for a language the app does not have.
        name: String,
        /// The file of `key = words` lines.
        file: String,
        /// A font for letters the app has none for.
        font: Option<String>,
    },
    /// A screen.
    Screen {
        /// Where it is ([`names::PLACES`]).
        place: String,
        /// What it shows.
        parts: Vec<Part>,
        /// The program module that hears it and can redraw it.
        program: Option<String>,
    },
    /// A program.
    Program(Program),
    /// How the app looks: the folder with its `look.toml` ([`LOOK`]).
    Look(String),
    /// Another plugin, whole.
    Plugin {
        /// Its file.
        file: String,
        /// Its modules that are off here (`module`, or `module/module` further in).
        off: Vec<String>,
        /// Its modules that are on here though they are off in it.
        on: Vec<String>,
    },
    /// A kind this build does not know.
    Unknown(String),
}

impl Kind {
    /// Its word in `plugin.toml`.
    #[must_use]
    pub fn word(&self) -> &str {
        match self {
            Self::Settings(_) => "settings",
            Self::Remove(_) => "remove",
            Self::Keep(_) => "keep",
            Self::Manual(_) => "manual",
            Self::Words { .. } => "words",
            Self::Screen { .. } => "screen",
            Self::Program(_) => "program",
            Self::Look(_) => "look",
            Self::Plugin { .. } => "plugin",
            Self::Unknown(w) => w,
        }
    }
}

/// The file of a look, in its folder; the fonts and pictures it names are beside it.
pub const LOOK: &str = "look.toml";

/// A program and what it may use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// The file that runs shut in: `.wasm`, `.wat` or `.rhai`.
    pub file: Option<String>,
    /// Ordinary programs by system (`linux-x86_64`, `windows-x86_64`,
    /// `macos-aarch64`), which nothing shuts in.
    pub native: BTreeMap<String, String>,
    /// What it may use.
    pub allow: Vec<Allow>,
    /// The most memory it may have, in MB.
    pub memory: u32,
    /// The most it may keep in its folder, in MB.
    pub folder: u32,
}

/// Something a program may use, as the user is told before it is installed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Allow {
    /// Reading what the app shows of the node ([`names::FACTS`]).
    Facts,
    /// Reading from this site on the internet, over HTTPS and only the way the
    /// node connects.
    Site(String),
    /// Reading from any site.
    AnySite,
    /// Reading from this address on this computer or in the home (`HOST:PORT`).
    Near(String),
    /// Changing settings of the app, as the user would.
    Settings,
    /// Showing the system's own notice.
    Notice,
    /// Sending and receiving messages between believers.
    Messages,
    /// Seeing the Tor circuits of the node, and asking for new ones.
    Circuits,
    /// Something this build does not know.
    Unknown(String),
}

impl Allow {
    /// Reads one word of `allow`.
    #[must_use]
    pub fn parse(word: &str) -> Self {
        match word.split_once(':') {
            None if word == "facts" => Self::Facts,
            None if word == "settings" => Self::Settings,
            None if word == "notice" => Self::Notice,
            None if word == "messages" => Self::Messages,
            None if word == "circuits" => Self::Circuits,
            Some(("internet", "*")) => Self::AnySite,
            Some(("internet", host)) if is_host(host) => Self::Site(host.to_ascii_lowercase()),
            Some(("near", at)) if is_near(at) => Self::Near(at.to_ascii_lowercase()),
            _ => Self::Unknown(word.to_string()),
        }
    }

    /// The word it is written as.
    #[must_use]
    pub fn word(&self) -> String {
        match self {
            Self::Facts => "facts".into(),
            Self::Site(h) => format!("internet:{h}"),
            Self::AnySite => "internet:*".into(),
            Self::Near(a) => format!("near:{a}"),
            Self::Settings => "settings".into(),
            Self::Notice => "notice".into(),
            Self::Messages => "messages".into(),
            Self::Circuits => "circuits".into(),
            Self::Unknown(w) => w.clone(),
        }
    }
}

/// Whether `host` is the name of a site: not a number, and not a name of this
/// computer or this home.
#[must_use]
pub fn is_host(host: &str) -> bool {
    let labels = host.split('.');
    let fine =
        |l: &str| !l.is_empty() && l.len() <= 63 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !l.starts_with('-') && !l.ends_with('-');
    let last = host.rsplit('.').next().unwrap_or_default();
    host.len() <= 253
        && host.contains('.')
        && labels.clone().all(fine)
        && last.bytes().any(|b| b.is_ascii_alphabetic())
        && !["localhost", "local", "internal", "lan", "home", "arpa"].contains(&last.to_ascii_lowercase().as_str())
}

/// The site an `updates` address is on, when it is one: https on its usual port, a
/// site of the internet, a file there, and nothing that names who asks.
#[must_use]
pub fn site_of(url: &str) -> Option<&str> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let fine = url.len() <= 500 && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-._~%+".contains(&b));
    let file = path.rsplit('/').next().unwrap_or_default();
    (fine && is_host(host) && is_inside(file)).then_some(host)
}

/// Whether `at` is `HOST:PORT` of this computer or of this home.
fn is_near(at: &str) -> bool {
    let Some((host, port)) = at.rsplit_once(':') else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let near = host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| !is_public(ip));
    near && port.parse::<u16>().is_ok_and(|p| p > 0)
}

/// Whether an address is one of the internet at large, not of this computer, this
/// home or no one's.
#[must_use]
pub fn is_public(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(a) => {
            let [x, y, z, _] = a.octets();
            !(a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                || a.is_broadcast()
                || a.is_documentation()
                || a.is_multicast()
                || x == 0
                || x >= 240
                || (x == 100 && (64..128).contains(&y))
                || (x == 192 && y == 0 && z == 0)
                || (x == 198 && (18..20).contains(&y)))
        }
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => is_public(IpAddr::V4(v4)),
            // 2000::/3 holds every address given out; in it, not the documents'
            // range nor the ones that carry an IPv4 address inside.
            None => {
                a.segments()[0] & 0xe000 == 0x2000
                    && a.segments()[0] != 0x2002
                    && !(a.segments()[0] == 0x2001 && (a.segments()[1] == 0xdb8 || a.segments()[1] == 0))
            }
        },
    }
}

/// Whether `id` can name a plugin or a module: small letters, digits, `-` and,
/// for a plugin, `.`.
#[must_use]
pub fn is_id(id: &str, dots: bool) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || (dots && b == b'.'))
        && !id.starts_with(['.', '-'])
        && !id.ends_with(['.', '-'])
        && !id.contains("..")
}

/// Whether `path` names a file inside a plugin and nothing outside it, on every
/// system.
#[must_use]
pub fn is_inside(path: &str) -> bool {
    let reserved = |s: &str| {
        let stem = s.split('.').next().unwrap_or_default().to_ascii_lowercase();
        ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")))
    };
    !path.is_empty()
        && path.len() <= limits::PATH
        && path.split('/').all(|s| !s.is_empty() && !s.starts_with('.') && !s.ends_with(['.', ' ']) && !reserved(s))
        && !path.chars().any(|c| c.is_control() || r#"\:*?"<>|"#.contains(c))
}

/// Every key of [`Raw`].
const KEYS: [&str; 10] = ["format", "id", "name", "version", "about", "maker", "next", "updates", "picture", "module"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    format: u32,
    id: String,
    name: Text,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    about: Text,
    #[serde(default)]
    maker: String,
    #[serde(default)]
    next: Vec<String>,
    #[serde(default)]
    updates: String,
    #[serde(default)]
    picture: Text,
    #[serde(default)]
    module: Vec<toml::Table>,
}

#[derive(Deserialize)]
struct Head {
    id: String,
    kind: String,
    #[serde(default)]
    name: Text,
    #[serde(default)]
    about: Text,
    #[serde(default)]
    group: Text,
    #[serde(default = "yes")]
    on: bool,
    #[serde(default)]
    needs: Vec<String>,
}

const fn yes() -> bool {
    true
}

/// The keys of a module every kind has.
const COMMON: [&str; 7] = ["id", "kind", "name", "about", "group", "on", "needs"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSettings {
    set: BTreeMap<String, toml::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRemove {
    features: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    file: Text,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFolder {
    folder: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWords {
    language: String,
    #[serde(default)]
    called: String,
    file: String,
    #[serde(default)]
    font: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawScreen {
    place: String,
    #[serde(default)]
    program: Option<String>,
    #[serde(default)]
    parts: Vec<Part>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProgram {
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    native: BTreeMap<String, String>,
    #[serde(default)]
    allow: Vec<String>,
    #[serde(default)]
    memory: Option<u32>,
    #[serde(default)]
    folder: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlugin {
    file: String,
    #[serde(default)]
    off: Vec<String>,
    #[serde(default)]
    with: Vec<String>,
}

/// A value of `set` as the app writes it: `true` is `on`.
fn value(v: &toml::Value) -> Option<String> {
    Some(match v {
        toml::Value::String(s) => s.clone(),
        toml::Value::Boolean(b) => if *b { "on" } else { "off" }.to_string(),
        toml::Value::Integer(n) => n.to_string(),
        _ => return None,
    })
}

fn kind(word: &str, id: &str, rest: toml::Table) -> Result<Kind, Bad> {
    let read = |e: toml::de::Error| bad(format!("module {id} ({word}): {}", e.message()));
    let rest = toml::Value::Table(rest);
    Ok(match word {
        "settings" => {
            let raw: RawSettings = rest.try_into().map_err(read)?;
            let mut set = BTreeMap::new();
            for (k, v) in &raw.set {
                let v = value(v).ok_or_else(|| bad(format!("module {id}: the value of `{k}` is a word, a number, true or false")))?;
                // A name this build does not know may be one of a newer app: it is
                // said, and the rest works.
                if names::setting(k).is_some() && !names::fits(k, &v) {
                    return Err(bad(format!("module {id}: `{v}` is not a value of the setting `{k}`")));
                }
                set.insert(k.clone(), v);
            }
            Kind::Settings(set)
        }
        "remove" => Kind::Remove(rest.try_into::<RawRemove>().map_err(read)?.features),
        "keep" => Kind::Keep(rest.try_into::<RawRemove>().map_err(read)?.features),
        "manual" => Kind::Manual(rest.try_into::<RawFile>().map_err(read)?.file),
        "words" => {
            let raw: RawWords = rest.try_into().map_err(read)?;
            if !names::fits(names::LANGUAGE, &raw.language) {
                return Err(bad(format!("module {id}: `language` is a short code such as `ja` or `pt-BR`")));
            }
            Kind::Words { language: raw.language, name: raw.called, file: raw.file, font: raw.font }
        }
        "screen" => {
            let raw: RawScreen = rest.try_into().map_err(read)?;
            if !names::PLACES.iter().any(|(p, _)| *p == raw.place) {
                return Err(bad(format!("module {id}: `place` is one of {}", names::PLACES.map(|(p, _)| p).join(", "))));
            }
            if raw.parts.len() > limits::PARTS {
                return Err(bad(format!("module {id}: more than {} parts", limits::PARTS)));
            }
            raw.parts.iter().try_for_each(|p| p.check(id))?;
            Kind::Screen { place: raw.place, parts: raw.parts, program: raw.program }
        }
        "program" => Kind::Program(program(id, rest.try_into().map_err(read)?)?),
        "look" => Kind::Look(rest.try_into::<RawFolder>().map_err(read)?.folder.trim_end_matches('/').to_string()),
        "plugin" => {
            let raw: RawPlugin = rest.try_into().map_err(read)?;
            Kind::Plugin { file: raw.file, off: raw.off, on: raw.with }
        }
        other => Kind::Unknown(other.to_string()),
    })
}

fn program(id: &str, raw: RawProgram) -> Result<Program, Bad> {
    let known = |f: &str| [".wasm", ".wat", ".rhai"].iter().any(|e| f.ends_with(e));
    match &raw.file {
        Some(f) if !known(f) => return Err(bad(format!("module {id}: `file` ends in .wasm, .wat or .rhai; an ordinary program goes under `native`"))),
        None if raw.native.is_empty() => return Err(bad(format!("module {id}: a program needs `file` or `native`"))),
        _ => {}
    }
    let allow: BTreeSet<Allow> = raw.allow.iter().map(|w| Allow::parse(w)).collect();
    Ok(Program {
        file: raw.file,
        native: raw.native,
        allow: allow.into_iter().collect(),
        memory: raw.memory.unwrap_or(limits::MEMORY).clamp(1, limits::MEMORY_MOST),
        folder: raw.folder.unwrap_or(limits::FOLDER).clamp(1, limits::FOLDER_MOST),
    })
}

impl Manifest {
    /// Reads `plugin.toml`.
    ///
    /// # Errors
    /// Where it is not one, in words its maker can act on. A kind of module, a
    /// setting or a feature this build does not know is no error: the rest works
    /// ([`Manifest::unknown`]).
    pub fn parse(text: &str) -> Result<Self, Bad> {
        // What a newer format says that this build cannot read is left out of it, and
        // the rest works.
        let mut table = toml::from_str::<toml::Table>(text).map_err(|e| bad(format!("plugin.toml: {e}")))?;
        let format = table.get("format").and_then(toml::Value::as_integer).unwrap_or_default();
        let newer = format > i64::from(FORMAT);
        let raw: Raw = if newer {
            table.retain(|k, _| KEYS.contains(&k));
            toml::Value::Table(table)
                .try_into()
                .map_err(|e: toml::de::Error| bad(format!("it is written for a newer 333 (format {format}); plugin.toml: {}", e.message())))?
        } else {
            // From the text again: its errors say the line.
            toml::from_str(text).map_err(|e| bad(format!("plugin.toml: {e}")))?
        };
        if raw.format == 0 {
            return Err(bad(format!("plugin.toml: `format` is {FORMAT}")));
        }
        if !is_id(&raw.id, true) || raw.id == "333" {
            return Err(bad("plugin.toml: `id` is small letters, digits, dots and hyphens, up to 64 of them, such as `my-plugin`"));
        }
        if raw.name.is_empty() {
            return Err(bad("plugin.toml: `name` is empty"));
        }
        if raw.module.len() > limits::MODULES {
            return Err(bad(format!("plugin.toml: more than {} modules", limits::MODULES)));
        }
        let mut modules: Vec<Module> = Vec::with_capacity(raw.module.len());
        for table in raw.module {
            let m = module(table, newer)?;
            if modules.iter().any(|o| o.id == m.id) {
                return Err(bad(format!("two modules are called `{}`", m.id)));
            }
            modules.push(m);
        }
        let out = Self {
            format: raw.format,
            id: raw.id,
            name: raw.name,
            version: raw.version.unwrap_or_else(|| "1.0.0".into()),
            about: raw.about,
            maker: raw.maker,
            next: raw.next,
            updates: raw.updates,
            picture: raw.picture,
            modules,
        };
        out.check()?;
        Ok(out)
    }

    /// What holds between its modules.
    fn check(&self) -> Result<(), Bad> {
        if self.version.is_empty() || self.version.len() > 32 || !self.version.bytes().all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b)) {
            return Err(bad("plugin.toml: `version` is such as `1.0.0`"));
        }
        if !self.updates.is_empty() && site_of(&self.updates).is_none() {
            return Err(bad("plugin.toml: `updates` is such as `https://example.org/my-plugin.txt`: https, the name of a site, and a file"));
        }
        for m in &self.modules {
            for n in &m.needs {
                if !self.modules.iter().any(|o| o.id == *n && o.id != m.id) {
                    return Err(bad(format!("module {}: it needs `{n}`, and there is no other module of that name", m.id)));
                }
            }
            if let Kind::Screen { program: Some(p), .. } = &m.what
                && !self.modules.iter().any(|o| o.id == *p && matches!(o.what, Kind::Program(_)))
            {
                return Err(bad(format!("module {}: `program = \"{p}\"` is no program module of this plugin", m.id)));
            }
        }
        if let Some(f) = self.files().into_iter().find(|f| !is_inside(f)) {
            return Err(bad(format!("`{f}` is not the name of a file inside the plugin (letters, digits, `/`, `-`, `_` and `.`)")));
        }
        Ok(())
    }

    /// The files of its picture.
    #[must_use]
    pub fn pictures(&self) -> BTreeSet<String> {
        match &self.picture {
            Text::One(s) if s.is_empty() => BTreeSet::new(),
            Text::One(s) => BTreeSet::from([s.clone()]),
            Text::Each(m) => m.values().cloned().collect(),
        }
    }

    /// Every file of the plugin it names.
    #[must_use]
    pub fn files(&self) -> BTreeSet<String> {
        let mut out = self.pictures();
        let mut put = |t: &Text| match t {
            Text::One(s) => {
                out.insert(s.clone());
            }
            Text::Each(m) => out.extend(m.values().cloned()),
        };
        for m in &self.modules {
            match &m.what {
                Kind::Manual(t) => put(t),
                Kind::Words { file, font, .. } => std::iter::once(file).chain(font).for_each(|f| put(&Text::One(f.clone()))),
                Kind::Look(folder) => put(&Text::One(format!("{folder}/{LOOK}"))),
                Kind::Plugin { file, .. } => put(&Text::One(file.clone())),
                Kind::Program(p) => p.file.iter().chain(p.native.values()).for_each(|f| put(&Text::One(f.clone()))),
                Kind::Screen { parts, .. } => parts.iter().filter_map(Part::file).for_each(|f| put(&Text::One(f.to_string()))),
                Kind::Settings(_) | Kind::Remove(_) | Kind::Keep(_) | Kind::Unknown(_) => {}
            }
        }
        out
    }

    /// The module called `id`.
    #[must_use]
    pub fn module(&self, id: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.id == id)
    }

    /// What it asks for that this build does not know, by the module that asks:
    /// that much of it does nothing here.
    #[must_use]
    pub fn unknown(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for m in &self.modules {
            let mut put = |what: String| out.push((m.id.clone(), what));
            match &m.what {
                Kind::Unknown(k) => put(format!("kind {k}")),
                Kind::Settings(set) => set.keys().filter(|k| names::setting(k).is_none()).for_each(|k| put(format!("setting {k}"))),
                Kind::Remove(f) | Kind::Keep(f) => f.iter().filter(|f| names::feature_of(f).is_none()).for_each(|f| put(format!("feature {f}"))),
                Kind::Program(p) => p.allow.iter().for_each(|a| {
                    if let Allow::Unknown(w) = a {
                        put(format!("allow {w}"));
                    }
                }),
                _ => {}
            }
        }
        out
    }
}

fn module(mut table: toml::Table, newer: bool) -> Result<Module, Bad> {
    let head: Head = toml::Value::Table(table.clone()).try_into().map_err(|e: toml::de::Error| bad(format!("a [[module]]: {}", e.message())))?;
    COMMON.iter().for_each(|k| drop(table.remove(*k)));
    if !is_id(&head.id, false) {
        return Err(bad(format!("module `{}`: an `id` is small letters, digits and hyphens", head.id)));
    }
    let what = match kind(&head.kind, &head.id, table) {
        Err(_) if newer => Kind::Unknown(head.kind),
        read => read?,
    };
    let name = if head.name.is_empty() { Text::One(head.id.clone()) } else { head.name };
    Ok(Module { id: head.id, name, about: head.about, group: head.group, on: head.on, needs: head.needs, what })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    const SMALL: &str = r#"
format = 1
id = "quiet"
name = { en = "Quiet", ko = "조용히" }
version = "1.2.0"

[[module]]
id = "defaults"
kind = "settings"
set = { connection = "tor", neighbours = 4, nearby = false, later = "x" }

[[module]]
id = "less"
kind = "remove"
features = ["archive", "teleport"]

[[module]]
id = "how"
kind = "manual"
file = { en = "en.md", ko = "ko.md" }
needs = ["defaults"]

[[module]]
id = "future"
kind = "hologram"
beam = 3
"#;

    #[test]
    fn a_plugin_reads_and_says_what_this_build_does_not_know() {
        let m = Manifest::parse(SMALL).unwrap();
        assert_eq!((m.name.get("ko"), m.name.get("ja"), m.modules.len()), ("조용히", "Quiet", 4));
        let Kind::Settings(set) = &m.modules.first().unwrap().what else { panic!("settings") };
        assert_eq!((set.get("nearby").unwrap().as_str(), set.get("neighbours").unwrap().as_str()), ("off", "4"));
        let unknown: Vec<String> = m.unknown().into_iter().map(|(id, w)| format!("{id}: {w}")).collect();
        assert_eq!(unknown, ["defaults: setting later", "less: feature teleport", "future: kind hologram"]);
        assert_eq!(m.files().into_iter().collect::<Vec<_>>(), ["en.md", "ko.md"]);
    }

    #[test]
    fn what_a_maker_got_wrong_is_said_by_its_module() {
        let with = |module: &str| Manifest::parse(&format!("format = 1\nid = \"a\"\nname = \"A\"\n{module}")).unwrap_err().0;
        assert!(with("[[module]]\nid = \"d\"\nkind = \"settings\"\nset = { connection = \"wifi\" }").contains("module d: `wifi`"));
        assert!(with("[[module]]\nid = \"d\"\nkind = \"manual\"\nfile = \"../../etc/passwd\"").contains("not the name of a file inside"));
        assert!(with("[[module]]\nid = \"d\"\nkind = \"program\"\nfile = \"a.exe\"").contains(".wasm"));
        assert!(with("[[module]]\nid = \"d\"\nkind = \"remove\"\nfeatures = []\nneeds = [\"e\"]").contains("needs `e`"));
        assert!(with("[[module]]\nid = \"d\"\nkind = \"settings\"\nset = {}\ncolour = 1").contains("colour"));
        assert!(
            with("[[module]]\nid = \"d\"\nkind = \"remove\"\nfeatures = []\n[[module]]\nid = \"d\"\nkind = \"remove\"\nfeatures = []").contains("two modules")
        );
        let newer = "format = 2\nid = \"a\"\nname = \"A\"\nshape = 1\n[[module]]\nid = \"s\"\nkind = \"settings\"\nset = { theme = \"dark\" }\nwhen = \"night\"\n[[module]]\nid = \"r\"\nkind = \"remove\"\nfeatures = [\"share\"]";
        let m = Manifest::parse(newer).unwrap();
        assert_eq!((m.unknown(), m.modules.len()), (vec![("s".to_string(), "kind settings".to_string())], 2));
        assert!(Manifest::parse(&newer.replace("format = 2", "format = 1")).is_err());
        assert!(Manifest::parse("format = 2\nid = 7").unwrap_err().0.contains("newer 333"));
    }

    #[test]
    fn a_name_of_a_file_never_leaves_the_plugin() {
        for ok in ["a.md", "manual/en/a.md", "그림/첫 화면.png"] {
            assert!(is_inside(ok), "{ok}");
        }
        for no in ["", "/etc/passwd", "../a", "a/../b", "a//b", "C:/x", "a\\b", ".ssh/x", "a/.b", "nul", "aux.txt", "com1", "a.", "a\nb"] {
            assert!(!is_inside(no), "{no:?}");
        }
    }

    #[test]
    fn an_address_for_updates_is_a_file_of_a_site() {
        assert_eq!(site_of("https://example.org/a/b.txt"), Some("example.org"));
        for no in [
            "http://example.org/a.txt",
            "https://example.org/",
            "https://example.org",
            "https://10.0.0.1/a.txt",
            "https://a.org:8443/a.txt",
            "https://u@a.org/a",
            "https://a.org/a?id=1",
            "https://router.lan/a.txt",
            "",
        ] {
            assert_eq!(site_of(no), None, "{no}");
        }
        assert!(Manifest::parse("format = 1\nid = \"a\"\nname = \"A\"\nupdates = \"https://a.org/a.txt\"").is_ok());
        assert!(Manifest::parse("format = 1\nid = \"a\"\nname = \"A\"\nupdates = \"a.org\"").is_err_and(|e| e.0.contains("updates")));
    }

    #[test]
    fn a_site_is_not_this_home() {
        assert_eq!(Allow::parse("internet:API.example.org"), Allow::Site("api.example.org".into()));
        assert_eq!(Allow::parse("near:127.0.0.1:11434"), Allow::Near("127.0.0.1:11434".into()));
        for no in [
            "internet:localhost",
            "internet:192.168.0.1",
            "internet:router.local",
            "internet:a b.c",
            "near:8.8.8.8:53",
            "near:example.org:80",
            "files",
            "internet:",
        ] {
            assert!(matches!(Allow::parse(no), Allow::Unknown(_)), "{no}");
        }
        for (ip, public) in [
            ("8.8.8.8", true),
            ("10.0.0.1", false),
            ("100.64.0.1", false),
            ("169.254.169.254", false),
            ("127.0.0.1", false),
            ("2606:4700::1111", true),
            ("::1", false),
            ("fd00::1", false),
            ("fe80::1", false),
            ("::ffff:127.0.0.1", false),
            ("64:ff9b::7f00:1", false),
            ("2002:7f00:1::", false),
        ] {
            assert_eq!(is_public(ip.parse().unwrap()), public, "{ip}");
        }
    }
}
