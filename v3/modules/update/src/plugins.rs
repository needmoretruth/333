//! Newer versions of the plugins of a home (`spec/plugins.md`, section 6).
//!
//! What needmoretruth made is compared here: the release's whole signed list of
//! plugins comes down, the same file for everybody, so nobody learns which ones this
//! home has. A plugin of another maker names an address of its own, asked only while
//! the plugin is on, under a name of its own so that Tor gives each a circuit of its
//! own; what comes from there counts only with the signature of the key the plugin
//! was installed with. What is brought is opened, checked and put in by
//! `n333_plugin::install`, for the window and for the nano's commands alike.

use crate::app::{AppUpdate, Asked, Trouble};
use crate::check;
use n333_fetch::release::{pinned, watched};
use n333_fetch::{Held, Request, Url, Via, exchange};
use n333_modkit::OFFICIAL_KEY;
use n333_modkit::copy::{File as Listed, List};
use n333_modkit::manifest::newer;
use n333_plugin::fresh::{self, Fresh, Wrong};
use n333_plugin::install::{self, Found};
use n333_plugin::manifest::{Allow, Kind, Manifest, is_id, is_public, site_of};
use n333_plugin::store::{Ask, Entry, Opened, Refused, Store};
use n333_plugin::updates::{Looked, One, Source, Trouble as Said, news, source};
use n333_plugin::{ENDING, limits};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The list of 333's own plugins in a release, and the folder its list names them in.
const LIST: &str = "333-plugins.txt";
const FOLDER: &str = "plugins";

/// The plugins of one home.
pub(crate) struct Plugins<'a> {
    pub app: &'a AppUpdate,
    pub nano: PathBuf,
    pub store: Store,
}

/// An installed plugin whose newer versions can be asked for.
struct Here {
    entry: Entry,
    said: Manifest,
    from: Source,
}

fn now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

fn files(e: impl std::fmt::Display) -> Trouble {
    Trouble("files", e.to_string())
}

fn listed<'l>(list: &'l List, name: &str) -> Option<&'l Listed> {
    let path = format!("{FOLDER}/{name}");
    list.files.iter().find(|f| f.path == path)
}

impl<'a> Plugins<'a> {
    pub(crate) fn of(app: &'a AppUpdate, nano: &Path) -> Self {
        Self { app, nano: nano.to_path_buf(), store: Store::of(&app.home) }
    }

    /// Those whose newer versions can be asked for: every one 333 made, for which
    /// nothing more leaves this computer, and those of others that are on.
    fn here(&self) -> Vec<Here> {
        let one = |entry: Entry| {
            let said = Opened::read(&self.store.open(&entry.id)).ok()?.manifest;
            let from = source(&entry, &said);
            let asks = matches!(from, Source::Release) || (entry.on && matches!(from, Source::Site(_)));
            asks.then_some(Here { entry, said, from })
        };
        self.store.list().plugins.into_iter().filter_map(one).collect()
    }

    /// Whether a look needs the release's list.
    pub(crate) fn need_release(&self) -> bool {
        self.here().iter().any(|h| h.from == Source::Release)
    }

    /// Asks for a newer version of each and notes what came of it. `asked`: what the
    /// sources of the release said, when they were asked.
    ///
    /// # Errors
    /// When nobody gave an answer; that is noted too.
    pub(crate) fn look(&self, via: &Result<Via, Held>, asked: Option<&Asked>) -> Result<Looked, Trouble> {
        let mut looked = Looked::load(&self.store);
        let all = self.here();
        let installed: BTreeSet<String> = self.store.list().plugins.into_iter().map(|p| p.id).collect();
        looked.plugins.retain(|id, _| installed.contains(id));
        looked.tried = now();
        let release = all.iter().any(|h| h.from == Source::Release).then(|| match (via, asked) {
            (Err(h), _) => Err(Trouble::from(h.clone())),
            (Ok(via), Some(Ok((list, base)))) => self.offered(list, base, *via),
            (_, Some(Err(t))) => Err(t.clone()),
            (_, None) => Err(Trouble("download", "no source is set".into())),
        });
        let mut answers = 0;
        let mut why = None;
        for h in &all {
            let said = match (&h.from, via) {
                (Source::Site(url), Ok(via)) => ask(url, h, *via).map(|f| Some((f.version, f.size))),
                (Source::Site(_), Err(e)) => Err(Trouble::from(e.clone())),
                _ => release.as_ref().map_or(Ok(None), |r| r.as_ref().map(|o| o.get(&h.entry.id).cloned()).map_err(Trouble::clone)),
            };
            let one = looked.plugins.entry(h.entry.id.clone()).or_default();
            match said {
                Ok(new) => {
                    answers += 1;
                    let (version, size) = new.unwrap_or_default();
                    *one = One { version, size, trouble: None, done: std::mem::take(&mut one.done) };
                }
                Err(t) => {
                    one.trouble = Some(Said { code: t.0.into(), about: t.1.clone() });
                    why = Some(t);
                }
            }
        }
        // One maker's site that is gone is said of that plugin; the look went well.
        let failed = why.filter(|_| answers == 0);
        looked.trouble = failed.as_ref().map(|t| Said { code: t.0.into(), about: t.1.clone() });
        if failed.is_none() {
            looked.checked = looked.tried;
        }
        looked.save(&self.store).map_err(files)?;
        failed.map_or(Ok(looked), Err)
    }

    /// The version and size of every plugin the release `list` carries.
    fn offered(&self, list: &List, base: &str, via: Via) -> Result<BTreeMap<String, (String, u64)>, Trouble> {
        // A release without plugins offers none.
        let Some(f) = listed(list, LIST) else { return Ok(BTreeMap::new()) };
        let dir = self.folder()?;
        self.bring(&dir, LIST, f, list, base, via)?;
        let text = std::fs::read_to_string(dir.join(LIST)).map_err(files)?;
        let one = |l: &str| {
            let (id, said) = l.split_once(' ').filter(|(id, _)| is_id(id, true))?;
            let v: serde_json::Value = serde_json::from_str(said).ok()?;
            let file = listed(list, &format!("{id}.{ENDING}"))?;
            Some((id.to_string(), (v.get("version")?.as_str()?.to_string(), file.size)))
        };
        Ok(text.lines().filter_map(one).collect())
    }

    /// The folder of what is brought here: checked where it lies, and again as it is
    /// opened.
    fn folder(&self) -> Result<PathBuf, Trouble> {
        let dir = self.store.dir.join("get");
        std::fs::create_dir_all(&dir).map_err(files)?;
        n333_modkit::os::make_private_dir(&self.store.dir).map_err(files)?;
        Ok(dir)
    }

    fn say(&self, have: u64, total: u64) {
        if self.app.lines {
            n333_modkit::outln!("at {} {total}", have.min(total));
        }
    }

    /// Brings the file `name` of the release `list` into `dir`, unless it is there.
    fn bring(&self, dir: &Path, name: &str, f: &Listed, list: &List, base: &str, via: Via) -> Result<(), Trouble> {
        // The source the list came from first, then the others.
        let mut bases = vec![pinned(base, &list.version)];
        bases.extend(self.app.bases.iter().map(|b| pinned(b.trim_end_matches('/'), &list.version)).filter(|b| *b != pinned(base, &list.version)));
        let mut errors = Vec::new();
        if check::bring(dir, name, f.size, &|b| f.matches(b), &bases, via, &mut errors) {
            return Ok(());
        }
        let why = |e: &String| if e.contains("not the file") { Trouble("changed", name.into()) } else { Trouble::download(e) };
        Err(errors.iter().map(why).reduce(Trouble::then).unwrap_or_else(|| Trouble::download("no source is set")))
    }

    fn one(&self, id: &str) -> Result<Here, Trouble> {
        let entry = self.store.list().plugins.into_iter().find(|p| p.id == id).ok_or(Trouble("none", id.into()))?;
        let said = Opened::read(&self.store.open(id)).map_err(files)?.manifest;
        let from = source(&entry, &said);
        Ok(Here { entry, said, from })
    }

    /// Brings the newest version of the plugin `id` here; its file and version.
    ///
    /// # Errors
    /// When there is nothing newer, or it could not be brought whole.
    pub(crate) fn get(&self, id: &str, via: &Result<Via, Held>) -> Result<(PathBuf, String), Trouble> {
        let h = self.one(id)?;
        if !matches!(h.from, Source::Release | Source::Site(_)) {
            return Err(Trouble("file", h.said.name.get("en").into()));
        }
        let dir = self.folder()?;
        let lock = std::fs::File::options().write(true).create(true).truncate(false).open(dir.join("lock")).map_err(files)?;
        lock.try_lock().map_err(|_| Trouble("busy", String::new()))?;
        let name = format!("{id}.{ENDING}");
        let to = dir.join(&name);
        let newest = |v: &str| Trouble("newest-plugin", format!("{} {v}", h.said.name.get("en")));
        let way = via.clone()?;
        if let Source::Site(url) = &h.from {
            let f = ask(url, &h, way)?;
            if !f.is_newer(&h.said) {
                return Err(newest(&h.said.version));
            }
            if !std::fs::read(&to).is_ok_and(|b| f.matches(&b)) {
                self.say(0, f.size);
                let bytes = read(&f.beside(url), id, way, f.size)?;
                if !f.matches(&bytes) {
                    return Err(Trouble("changed", name));
                }
                n333_modkit::installed::replace(&to, &bytes).map_err(files)?;
            }
            self.say(f.size, f.size);
            return Ok((to, f.version));
        }
        let (list, base) = self.app.ask(via)?;
        let version =
            self.offered(&list, &base, way)?.remove(id).map(|(v, _)| v).filter(|v| newer(v, &h.said.version)).ok_or_else(|| newest(&h.said.version))?;
        let f = listed(&list, &name).ok_or_else(|| newest(&h.said.version))?;
        let part = dir.join(format!("{name}.part"));
        let have = || std::fs::metadata(&part).map_or(0, |m| m.len());
        watched(have, |n| self.say(n, f.size), || self.bring(&dir, &name, f, &list, &base, way))?;
        self.say(f.size, f.size);
        Ok((to, version))
    }

    /// Opens the newest version of `id`, which [`Self::get`] brought: of its maker, and
    /// no older.
    ///
    /// # Errors
    /// Why it cannot take the place of the one here.
    pub(crate) fn open(&self, id: &str, file: &Path) -> Result<Found, Trouble> {
        let h = self.one(id)?;
        let found = install::look_into(&self.nano, &self.store, file, None);
        let _ = std::fs::remove_file(file);
        let f = found.map_err(|e| match e {
            install::Wrong::Read(e) | install::Wrong::Disk(e) => files(e),
            install::Wrong::File(e) => Trouble("changed", e),
        })?;
        let ours = h.from != Source::Release || f.key.as_deref() == OFFICIAL_KEY;
        let wrong = match f.refused {
            _ if f.opened.manifest.id != id || !ours => Some("key"),
            Some(Refused::Older) => Some("older"),
            Some(Refused::OtherMaker | Refused::Unsigned) => Some("key"),
            None => None,
        };
        match wrong {
            Some(code) => {
                f.forget();
                Err(Trouble(code, format!("{} {}", h.said.name.get("en"), h.said.version)))
            }
            None => Ok(f),
        }
    }

    /// Installs the versions the last look found, for a user who chose that, with no
    /// window open. What does something new, or runs an ordinary program, waits for them.
    pub(crate) fn by_itself(&self, via: &Result<Via, Held>) {
        let mut looked = Looked::load(&self.store);
        for n in news(&self.store, &looked) {
            let put = || {
                let (file, version) = self.get(&n.id, via)?;
                let f = self.open(&n.id, &file)?;
                if !f.is_quiet() || f.is_native() || n333_modkit::update::window_open(&self.app.home) {
                    f.forget();
                    return Err(Trouble("asks", n.id.clone()));
                }
                install::put(&self.store, &f, &BTreeMap::new(), &BTreeSet::new()).map_err(files).map(|()| version)
            };
            match put() {
                Ok(v) => looked.plugins.entry(n.id).or_default().done = v,
                Err(e) if e.0 == "asks" => {}
                Err(e) => n333_modkit::errln!("{}: {e}", n.id),
            }
        }
        let _ = looked.save(&self.store);
    }

    /// `update plugin ID [yes]`: brings it and puts it in; what is new in it is said
    /// first and needs `yes`.
    ///
    /// # Errors
    /// Why it was not.
    pub(crate) fn put(&self, id: &str, yes: bool, via: &Result<Via, Held>) -> Result<String, Trouble> {
        let (file, version) = self.get(id, via)?;
        let f = self.open(id, &file)?;
        let name = f.opened.manifest.name.get("en").to_string();
        if !f.is_quiet() && !yes {
            let new = told(&f);
            f.forget();
            return Err(Trouble("asks", format!("{name} {version} does what the version here does not:\n{new}To install it: 333-nano update plugin {id} yes")));
        }
        let words = f.questions(&BTreeMap::new()).iter().map(Ask::word).collect();
        install::put(&self.store, &f, &BTreeMap::new(), &words).map_err(files)?;
        Ok(format!("{name} is {version} now. To go back: 333-nano update back {id}"))
    }

    /// `update back ID`: goes back to the version the last update replaced.
    ///
    /// # Errors
    /// Why it cannot.
    pub(crate) fn back(&self, id: &str) -> Result<String, Trouble> {
        let h = self.one(id)?;
        if h.entry.before.is_none() {
            return Err(Trouble("no-before", h.said.name.get("en").into()));
        }
        let f = install::look_back(&self.nano, &self.store, id).map_err(|e| match e {
            install::Wrong::Read(e) | install::Wrong::Disk(e) | install::Wrong::File(e) => files(e),
        })?;
        install::back(&self.store, &f).map_err(files)?;
        Ok(format!("{} is {} again.", f.opened.manifest.name.get("en"), f.opened.manifest.version))
    }

    /// A line for each plugin: its version, a newer one, and where that comes from.
    pub(crate) fn lines(&self) -> Vec<String> {
        let looked = Looked::load(&self.store);
        let one = |e: Entry| {
            let Ok(o) = Opened::read(&self.store.open(&e.id)) else { return format!("  {}: its files cannot be read", e.id) };
            let m = o.manifest;
            let from = match source(&e, &m) {
                Source::Release => "from 333's releases".to_string(),
                Source::Site(url) => format!("from {}", site_of(&url).unwrap_or_default()),
                Source::File => "updated only with a file".into(),
                Source::Folder => "being made in a folder".into(),
            };
            let mut out = format!("  {} {}{}, {from}", e.id, m.version, if e.on { "" } else { " (off)" });
            if let Some(n) = looked.newer_than(&e.id, &m.version) {
                out += &format!("; {} is out: 333-nano update plugin {}", n.version, e.id);
            }
            if let Some(t) = looked.plugins.get(&e.id).and_then(|o| o.trouble.as_ref()) {
                out += &format!("; the last look failed: {}", Trouble::line_of(&t.code, &t.about));
            }
            if let Some(b) = e.before {
                out += &format!("; {} is kept: 333-nano update back {}", b.version, e.id);
            }
            out
        };
        self.store.list().plugins.into_iter().map(one).collect()
    }
}

/// What `f` does that the version here does not, a line each.
fn told(f: &Found) -> String {
    let mut out: BTreeSet<String> = f
        .questions(&BTreeMap::new())
        .iter()
        .map(|a| match a {
            Ask::Setting(k, v) => format!("sets {k} to {v}"),
            Ask::Native => "runs an ordinary program, which nothing shuts in".into(),
        })
        .collect();
    let more = f.more(&BTreeMap::new()).unwrap_or_default();
    for u in &more.units {
        match &u.module.what {
            Kind::Settings(s) => out.extend(s.iter().map(|(k, v)| format!("sets {k} to {v}"))),
            Kind::Remove(r) => out.extend(r.iter().map(|r| format!("takes away {r}"))),
            Kind::Program(p) => {
                let near = |a: &Allow| format!("a program may use {}", a.word());
                out.extend(p.allow.iter().map(near));
                if p.folder > 0 {
                    out.insert(format!("a program may keep {} MB", p.folder));
                }
                if p.allow.is_empty() && p.folder == 0 {
                    out.insert(format!("a program: {}", u.module.name.get("en")));
                }
            }
            k => drop(out.insert(format!("adds {}: {}", k.word(), u.module.name.get("en")))),
        }
    }
    out.extend(more.site.map(|s| format!("asks {s} for its next versions, which then sees your IP address")));
    out.into_iter().map(|l| format!("  {l}\n")).collect()
}

/// Reads `url` of a maker's site, for the plugin `id`: over https, of an address of the
/// internet at large, led on only to such ones.
fn read(url: &str, id: &str, via: Via, max: u64) -> Result<Vec<u8>, Trouble> {
    let at = Url::parse(url).filter(|_| site_of(url).is_some()).ok_or_else(|| Trouble("download", url.into()))?;
    let who = format!("333-plugin-{id}");
    let r = Request { body: None, kind: None, headers: &[], who: &who, to: Some(&is_public) };
    let may = |u: &Url| u.is_tls() && u.port() == 443 && n333_plugin::manifest::is_host(&u.host().to_ascii_lowercase());
    match exchange(&at, &r, via, max.min(limits::PACKED), &may).map_err(|e| Trouble::download(&e))? {
        (200, bytes) => Ok(bytes),
        (n, _) => Err(Trouble("download", format!("{url}: HTTP {n}"))),
    }
}

/// What the maker of `h` says at `url` is the newest version of it.
fn ask(url: &str, h: &Here, via: Via) -> Result<Fresh, Trouble> {
    let text = read(url, &h.entry.id, via, fresh::MOST)?;
    let f = Fresh::read(&text).map_err(|_| Trouble("unsigned", url.into()))?;
    f.is_of(&h.said, h.entry.key.as_deref()).map_err(|w| Trouble(if w == Wrong::Not { "unsigned" } else { "key" }, url.into()))?;
    Ok(f)
}
