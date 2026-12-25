//! The link's side of the plugins: opens and keeps their files, gives every
//! setting the value it should have (`n333_plugin::layers`), and runs their
//! programs. A change that needs the node to start again makes it do so once, and
//! a node that goes to Tor is stopped before anything is changed, so nothing
//! leaves this computer directly in between.

use super::{Node, Order, Snapshot, Worker};
use crate::away::Going;
use crate::carried;
use crate::catalog::Lang;
use crate::entry::Pick;
use crate::plugins::{self, Answers, Ask, Doing, Found, Gallery, Save, Trouble, View};
use crate::prefs::Prefs;
use crate::programs::Programs;
use crate::ui::theme::Theme;
use n333_modkit::installed::Registry;
use n333_modkit::{Way, circuits};
use n333_plugin::install;
use n333_plugin::layers::{Record, Values, Want};
use n333_plugin::names::{self, CONNECTION, KILL_SWITCH, LANGUAGE, THEME};
use n333_plugin::store::{self, Bundle, Entry, List, Opened, Plan, Store, TAG_AFFILIATION, TAG_MESSAGE, Unit};
use n333_plugin::talk::Circuit;
use n333_plugin::updates::Looked;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// The file that says a window opened with plugins and has not been seen to live.
const OPENING: &str = "opening";
/// How long a window lives before its plugins are taken as harmless to it.
const LIVES: Duration = Duration::from_secs(8);
/// How often in a row a window may end before that.
const DEATHS: u32 = 2;

/// What the worker keeps of the plugins.
pub(super) struct Plugged {
    store: Store,
    programs: Option<Programs>,
    /// The list's file as last read.
    seen: Option<(SystemTime, u64)>,
    /// What the last look for newer versions wrote, as last read.
    looked: Option<(SystemTime, u64)>,
    /// The folder of each plugin's files as last read.
    opens: BTreeMap<String, Option<SystemTime>>,
    plan: Plan,
    rev: u64,
    /// The version of each plugin's files.
    revs: BTreeMap<String, u64>,
    record: Record,
    /// Values that could not be given: not tried again until the list changes.
    failed: BTreeSet<(String, String)>,
    /// What the folders that are worked in looked like.
    making: BTreeMap<String, u64>,
    facts: BTreeMap<String, String>,
    /// When the window opened, until it has lived long enough.
    opened: Option<Instant>,
}

/// The window `home` belongs to was closed by its user, however soon: that says nothing
/// of its plugins.
pub(crate) fn closed(home: &Path) {
    let _ = std::fs::remove_file(Store::of(home).dir.join(OPENING));
}

impl Plugged {
    pub(super) fn new(home: &Path, programs: Option<Programs>) -> Self {
        let store = Store::of(home);
        let record = store.record();
        Self {
            store,
            programs,
            seen: None,
            looked: None,
            opens: BTreeMap::new(),
            plan: Plan::default(),
            rev: 0,
            revs: BTreeMap::new(),
            record,
            failed: BTreeSet::new(),
            making: BTreeMap::new(),
            facts: BTreeMap::new(),
            opened: None,
        }
    }

    /// Ends the programs of the plugins; the handle on them.
    pub(super) fn end(&self) -> Option<Programs> {
        self.programs.as_ref().inspect(|p| p.end()).cloned()
    }

    /// What the plugins that are on want of the setting `name`.
    pub(super) fn wants(&self, name: &str) -> Option<String> {
        self.plan.wants.iter().find(|w| w.name == name).map(|w| w.value.clone())
    }

    /// Whether its user changed `name` by hand while a plugin wanted it its way.
    pub(super) fn by_hand(&self, name: &str) -> bool {
        self.record.hand.contains(name)
    }

    /// Takes the setting `name` as one no plugin gave yet; what was there before it did.
    pub(super) fn let_go(&mut self, name: &str) -> Option<String> {
        self.record.hand.remove(name);
        self.record.held.remove(name).map(|h| h.before)
    }
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

/// A number that changes when a file under `dir` does.
fn look_of(dir: &Path) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let (mut h, mut open, mut left) = (DefaultHasher::new(), vec![dir.to_path_buf()], n333_plugin::limits::FILES);
    while let Some(d) = open.pop() {
        let mut all: Vec<_> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).collect();
        all.sort();
        for p in all.into_iter().filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))) {
            left = left.saturating_sub(1);
            if left == 0 {
                return h.finish();
            }
            if p.is_dir() {
                open.push(p);
            } else {
                (&p, stamp(&p)).hash(&mut h);
            }
        }
    }
    h.finish()
}

fn trouble(key: &'static str, about: impl Into<String>) -> Trouble {
    Trouble { key, about: about.into() }
}

const fn on(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

/// The names of the node's own values among the settings a plugin gives ([`Worker::edited`]).
const VALUES: [&str; 11] = ["encrypt", "neighbours", "watch", "history", "nearby", "mainline-dht", "default-sources", "serve", "push", "relay", "lookups"];

impl Worker {
    fn plugins<R>(&self, f: impl FnOnce(&mut View) -> R) -> R {
        self.with(|s| f(&mut s.plugins))
    }

    /// As the window opens: a window that ended twice in a row before it had lived
    /// a few seconds opens with every plugin off, and says so.
    pub(super) fn plugins_open(&mut self) {
        let (carried, mine) = (carried::all(&self.nano), self.plugged.store.signer());
        self.plugins(|v| (v.looked, v.carried, v.mine) = (carried::with(Looked::default(), &carried).into(), carried.into(), mine));
        let path = self.plugged.store.dir.join(OPENING);
        let list = self.plugged.store.list();
        if list.plugins.iter().any(|p| p.on) {
            let died: u32 = std::fs::read_to_string(&path).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
            if died >= DEATHS {
                let mut l = list;
                l.plugins.iter_mut().for_each(|p| p.on = false);
                let _ = self.plugged.store.save_list(&l);
                let _ = std::fs::remove_file(&path);
                self.plugins(|v| v.trouble = Some(trouble("plugins.bad.window", "")));
            } else {
                let _ = std::fs::write(&path, format!("{}\n", died + 1));
                self.plugged.opened = Some(Instant::now());
            }
        }
        self.plug();
    }

    /// Puts the plugins, the settings and the programs in step.
    pub(super) fn plug(&mut self) {
        if self.plugged.opened.is_some_and(|t| t.elapsed() > LIVES) {
            self.plugged.opened = None;
            let _ = std::fs::remove_file(self.plugged.store.dir.join(OPENING));
        }
        self.look_at_made();
        let at = stamp(&self.plugged.store.dir.join("list.toml"));
        if at != self.plugged.seen || self.plugged.rev == 0 {
            self.plugged.seen = at;
            self.replan();
        }
        let at = stamp(&self.plugged.store.dir.join("updates.toml"));
        if at != self.plugged.looked {
            self.plugged.looked = at;
            let looked = Looked::load(&self.plugged.store);
            self.plugins(|v| v.looked = carried::with(looked, &v.carried).into());
        }
        // Settings that cannot be read now say nothing of what their user chose.
        if self.peek(|s| s.has_identity) && self.home.settings().is_ok() {
            self.settle();
        }
        let values = self.values();
        if self.peek(|s| *s.plugins.values != values) {
            self.plugins(|v| v.values = values.into());
        }
        let mut facts = facts(&self.peek(Clone::clone), &Prefs::load(&Prefs::path(&self.home.dir)));
        let dark = self.plugged.programs.as_ref().is_some_and(Programs::is_dark);
        facts.insert("theme".into(), if dark { "dark" } else { "light" }.into());
        if let Some(p) = &self.plugged.programs {
            p.follow(&self.nano, &self.home.dir, &self.plugged.plan, &self.plugged.revs, &facts);
            if facts != self.plugged.facts {
                p.facts(&facts);
            }
            // The module writes them; what it left when it ended says nothing of now.
            let ready = self.peek(|s| s.status.as_ref().and_then(|s| s.transport.clone())).filter(|(_, ready)| *ready);
            let dir = ready.filter(|_| p.see_circuits()).map(|(name, _)| Registry::of_home(&self.home.dir).data(&name));
            let of = |c: circuits::Circuit| Circuit { onion: c.onion, hops: c.hops, open: c.open };
            p.circuits(dir.map(|d| circuits::read(&d).into_iter().map(of).collect()).unwrap_or_default());
        }
        if facts != self.plugged.facts {
            self.plugged.facts.clone_from(&facts);
            self.plugins(|v| v.facts = facts.into());
        }
    }

    /// Reads the plugins again.
    fn replan(&mut self) {
        self.plugged.rev += 1;
        self.plugged.failed.clear();
        self.plugged.plan = Plan::read(&self.plugged.store);
        self.follow_files();
        plugins::show_words(&self.plugged.plan);
        let (plan, rev, record) = (self.plugged.plan.clone(), self.plugged.rev, self.plugged.record.clone());
        self.plugins(|v| (v.plan, v.rev, v.record) = (plan.into(), rev, record.into()));
    }

    /// Has the programs start again of a plugin whose files are others now: this window
    /// put them there, or a command of the nano did.
    fn follow_files(&mut self) {
        for p in &self.plugged.plan.plugins {
            let id = &p.entry.id;
            let at = std::fs::metadata(self.plugged.store.open(id)).and_then(|m| m.created().or_else(|_| m.modified())).ok();
            if self.plugged.opens.insert(id.clone(), at).is_some_and(|was| was != at) {
                *self.plugged.revs.entry(id.clone()).or_default() += 1;
            }
        }
    }

    /// Gives every setting the value it should have now.
    pub(super) fn settle(&mut self) {
        let before = self.plugged.record.clone();
        let programs: BTreeSet<&str> = self.plugged.plan.programs.iter().map(|r| r.path.as_str()).collect();
        self.plugged.record.said.retain(|path, _| programs.contains(path.as_str()));
        let mut wants = self.plugged.plan.wants_with(&self.plugged.record.said);
        if wants.is_empty() && self.plugged.record.held.is_empty() && self.plugged.record.hand.is_empty() {
            self.keep_record(&before);
            return;
        }
        wants.retain(|w| !self.plugged.failed.contains(&(w.name.clone(), w.value.clone())));
        self.get_missing(&wants);
        let now = self.values();
        let changes = self.plugged.record.settle(&now, &wants);
        if !changes.is_empty() {
            // Said before it is done: cut short here, what is not done yet is seen as
            // the user's own and stays as it was.
            let _ = self.plugged.store.save_record(&self.plugged.record);
            for (name, value) in self.carry(&changes) {
                self.plugged.record.held.remove(&name);
                self.plugged.failed.insert((name, value));
            }
            self.refresh();
        }
        self.keep_record(&before);
    }

    /// Gets each official module `wants` turns on that this computer does not have, from the release, switched off
    /// as every module arrives: `settle` then turns it on like one that was here. The record says nothing of a
    /// module before it is here, so getting it, cut short or failed, is tried again by the next window.
    fn get_missing(&mut self, wants: &[Want]) {
        let (named, installed) = self.peek(|s| (s.has_identity, s.installed.clone()));
        let mut got = false;
        for m in names::modules().filter(|m| named && !installed.iter().any(|(n, _)| n == m)) {
            let name = format!("module.{m}");
            let Some(w) = wants.iter().find(|w| w.name == name).filter(|w| w.value == "on") else { continue };
            let _ = Registry::of_home(&self.home.dir).set_off(m, true);
            self.ordered(&["module", "add", m]);
            if self.peek(|s| s.problem.is_some()) {
                self.plugged.failed.insert((name, w.value.clone()));
            } else {
                super::note(&self.home.dir, "standard-seen", m);
                got = true;
            }
        }
        if got {
            self.refresh();
        }
    }

    /// Saves the record and shows it, when it is not `before` any more.
    fn keep_record(&self, before: &Record) {
        if self.plugged.record != *before {
            let _ = self.plugged.store.save_record(&self.plugged.record);
            let record = self.plugged.record.clone();
            self.plugins(|v| v.record = record.into());
        }
    }

    /// A program gave a setting a value: its own, until it goes.
    pub(super) fn plugin_said(&mut self, path: &str, name: String, value: String) {
        if self.plugged.plan.programs.iter().any(|r| r.path == path) {
            let before = self.plugged.record.clone();
            self.plugged.record.said.entry(path.to_string()).or_default().insert(name, value);
            self.keep_record(&before);
        }
    }

    /// Asks the Tor module for new circuits.
    pub(super) fn new_circuits(&self) {
        if let Some((name, _)) = self.peek(|s| s.status.as_ref().and_then(|s| s.transport.clone())) {
            let _ = circuits::renew(&Registry::of_home(&self.home.dir).data(&name));
        }
    }

    /// What every setting is now, by the names plugins use.
    fn values(&self) -> Values {
        let prefs = Prefs::load(&Prefs::path(&self.home.dir));
        let (s, way, installed, off) = self.peek(|s| (s.settings.clone(), s.way.clone(), s.installed.clone(), s.off.clone()));
        let mut v = Values::new();
        let mut put = |k: &str, x: String| drop(v.insert(k.to_string(), x));
        put(LANGUAGE, prefs.lang.code().into());
        put(THEME, prefs.theme.word().into());
        put("expert", on(prefs.expert).into());
        put("prayers", if prefs.mine { "mine" } else { "all" }.into());
        if let Some(w) = way {
            put(CONNECTION, way_word(&w.way).into());
            put(KILL_SWITCH, on(w.kill_switch).into());
        }
        put("encrypt", s.encrypt.word().into());
        put("neighbours", s.neighbours.to_string());
        put("watch", s.watch.to_string());
        put("history", s.history.to_string());
        for (k, x) in [
            ("nearby", s.nearby),
            ("mainline-dht", s.mainline_dht),
            ("default-sources", s.default_sources),
            ("serve", s.serve),
            ("push", s.push),
            ("relay", s.relay),
            ("lookups", s.lookups),
        ] {
            put(k, on(x).into());
        }
        for (name, _) in &installed {
            put(&format!("module.{name}"), on(!off.contains(name)).into());
        }
        if installed.iter().any(|(n, _)| n == "archive") {
            let mode = s.modules.iter().find(|(k, _)| k == "mod.archive.mode").map_or("half", |(_, v)| v.as_str());
            put("module.archive.mode", mode.into());
        }
        put(TAG_AFFILIATION, s.affiliation.clone());
        put(TAG_MESSAGE, s.message);
        v
    }

    /// Gives the settings these values; those that could not be given.
    fn carry(&mut self, changes: &[(String, String)]) -> Vec<(String, String)> {
        let mut failed = Vec::new();
        self.carry_window(changes);
        let running = self.peek(|s| matches!(s.node, Node::Running | Node::Starting));
        let (before, edited) = (self.home.settings().ok(), self.edited(changes));
        let moves = changes.iter().any(|(n, _)| n == CONNECTION);
        // Stopped first: a node that is to go another way sends nothing on the way.
        let stopped = running && (edited.is_some() || moves);
        if stopped {
            self.stop();
        }
        if let Some(settings) = &edited
            && let Err(e) = self.home.save_settings(settings)
        {
            self.with(|s| s.problem = Some(e.to_string()));
        }
        for (name, value) in changes {
            self.with(|s| s.problem = None);
            match (name.as_str(), value.as_str()) {
                (CONNECTION, "tor") => self.tor_on(&[]),
                (CONNECTION, "direct") => self.go(&Pick::Direct),
                (KILL_SWITCH, "on") => self.ordered(&["kill-switch", "on"]),
                (KILL_SWITCH, "off") => self.ordered(&["kill-switch", "off", "yes"]),
                ("module.archive.mode", mode) => drop(self.set("archive", "mode", &[mode.to_string()])),
                (TAG_AFFILIATION, v) => self.ordered(&["affiliation", if v.is_empty() { "none" } else { v }]),
                (TAG_MESSAGE, v) => self.ordered(&["message", if v.is_empty() { "none" } else { v }]),
                (n, v) => {
                    if let Some(module) = n.strip_prefix("module.") {
                        self.switch(module, v == "on");
                    }
                }
            }
            if self.peek(|s| s.problem.is_some()) {
                failed.push((name.clone(), value.clone()));
            }
        }
        let why = self.peek(|s| s.problem.clone());
        if stopped {
            self.start();
            // Values the node does not run with are taken back, as the user's own are.
            if let Some(before) = before.filter(|_| edited.is_some())
                && let Err(words) = self.came_up()
            {
                self.give_back(&before);
                failed.extend(changes.iter().filter(|(n, _)| VALUES.contains(&n.as_str())).cloned());
                self.with(|s| s.problem = Some(words));
            }
            self.with(|s| s.problem = s.problem.take().or(why));
        }
        failed
    }

    /// Those of `changes` that are the window's own choices, written where it keeps them.
    fn carry_window(&self, changes: &[(String, String)]) {
        let path = Prefs::path(&self.home.dir);
        let before = Prefs::load(&path);
        let mut p = before.clone();
        for (name, value) in changes {
            match name.as_str() {
                LANGUAGE => p.lang = Lang::of_code(value).unwrap_or(p.lang),
                THEME => p.theme = Theme::of_word(value).unwrap_or(p.theme),
                "expert" => p.expert = value == "on",
                "prayers" => p.mine = value == "mine",
                _ => {}
            }
        }
        if p != before && p.save(&path).is_ok() {
            self.plugins(|v| v.window += 1);
        }
    }

    /// The node's settings with `changes` ([`VALUES`]), when any of them is there.
    fn edited(&self, changes: &[(String, String)]) -> Option<n333_run_std::Settings> {
        let before = self.home.settings().ok()?;
        let mut s = before.clone();
        for (name, value) in changes {
            let yes = value == "on";
            match name.as_str() {
                "encrypt" => s.encrypt = n333_run_std::Encrypt::parse(value).unwrap_or(s.encrypt),
                "neighbours" => s.neighbours = value.parse().unwrap_or(s.neighbours),
                "watch" => s.watch = value.parse().unwrap_or(s.watch),
                "history" => s.history = value.parse().unwrap_or(s.history),
                "nearby" => s.nearby = yes,
                "mainline-dht" => s.mainline_dht = yes,
                "default-sources" => s.default_sources = yes,
                "serve" => s.serve = yes,
                "push" => s.push = yes,
                "relay" => s.relay = yes,
                "lookups" => s.lookups = yes,
                _ => {}
            }
        }
        (s != before).then_some(s)
    }

    /// Reads a plugin again whose folder changed since the last look.
    fn look_at_made(&mut self) {
        let made: Vec<(String, PathBuf)> = self.plugged.plan.plugins.iter().filter_map(|p| Some((p.entry.id.clone(), p.entry.making.clone()?))).collect();
        for (id, dir) in made {
            let look = look_of(&dir);
            if self.plugged.making.insert(id.clone(), look).is_none_or(|l| l == look) {
                continue;
            }
            let to = self.plugged.store.staging();
            match plugins::open(&self.nano, &dir, &to) {
                Ok(_) if Opened::read(&to).is_ok_and(|o| o.manifest.id == id) => {
                    let _ = self.put_open(&id, &to);
                    self.replan();
                    self.plugins(|v| v.trouble = None);
                }
                Ok(_) => self.plugins(|v| v.trouble = Some(trouble("plugins.bad.other_id", id.clone()))),
                Err(e) => self.plugins(|v| v.trouble = Some(trouble("plugins.bad.made", e))),
            }
            let _ = std::fs::remove_dir_all(to);
        }
    }

    /// Lets go of the programs of `id`, whose files are about to be others: Windows does
    /// not move a folder in use.
    fn free(&self, id: &str) {
        if let Some(p) = &self.plugged.programs {
            self.plugged.plan.programs.iter().filter(|r| r.path.starts_with(&format!("{id}/"))).for_each(|r| p.forget(&r.path));
        }
    }

    /// Puts the opened files `from` in the place of those of `id`.
    fn put_open(&self, id: &str, from: &Path) -> std::io::Result<()> {
        self.free(id);
        install::put_open(&self.plugged.store, id, from)
    }

    fn edit(&mut self, f: impl FnOnce(&mut List)) {
        let held = self.plugged.store.hold();
        let mut l = self.plugged.store.list();
        f(&mut l);
        if let Err(e) = self.plugged.store.save_list(&l) {
            self.plugins(|v| v.trouble = Some(trouble("plugins.bad.disk", e.to_string())));
        }
        drop(held);
        self.replan();
    }

    fn entry(&mut self, id: &str, f: impl FnOnce(&mut Entry)) {
        self.edit(|l| l.plugins.iter_mut().filter(|p| p.id == id).take(1).for_each(f_once(f)));
    }

    /// Carries out what the user asked for.
    #[allow(clippy::too_many_lines, reason = "one arm for each thing that can be asked")]
    pub(super) fn plugin(&mut self, ask: Ask) {
        match ask {
            Ask::Look(path) => {
                self.forget_found();
                self.plugins(|v| (v.doing, v.trouble) = (Some(Doing::Look), None));
                self.look_into(&path, None);
            }
            Ask::Make(dir) => {
                self.forget_found();
                self.plugins(|v| (v.doing, v.trouble) = (Some(Doing::Look), None));
                self.look_into(&dir, Some(dir.clone()));
            }
            Ask::Leave => {
                self.forget_found();
                self.plugins(|v| (v.trouble, v.saved) = (None, None));
            }
            Ask::Put(answers) => self.put(&answers),
            Ask::On(id, on, yes, name) => {
                let going = Going::of(&self.home.dir);
                self.entry(&id, |e| {
                    e.on = on;
                    e.yes.extend(yes);
                });
                self.settle_as(&name, &going);
            }
            Ask::Module(id, path, on, yes, name) => {
                let going = Going::of(&self.home.dir);
                self.entry(&id, |e| {
                    e.switched.insert(path, on);
                    e.yes.extend(yes);
                });
                self.settle_as(&name, &going);
            }
            Ask::Remove(id) => self.remove(&id),
            Ask::Top(id) => self.edit(|l| {
                if let Some(at) = l.plugins.iter().position(|p| p.id == id) {
                    let p = l.plugins.remove(at);
                    l.plugins.insert(0, p);
                }
            }),
            Ask::Feature(name, there) => self.edit(|l| {
                if names::feature_of(&name).is_none() {
                } else if there {
                    // The user's word wins over a plugin that takes it away.
                    l.away.remove(&name);
                    l.kept.insert(name);
                } else {
                    l.kept.remove(&name);
                    l.away.insert(name);
                }
            }),
            Ask::Choose(name, value) => {
                // Given as if by hand, which is what it is.
                self.carry(&[(name.clone(), value)]);
                let before = self.plugged.record.clone();
                if self.plugged.record.held.remove(&name).is_some() {
                    self.plugged.record.hand.insert(name);
                }
                self.keep_record(&before);
                self.refresh();
            }
            Ask::GiveBack(name) => {
                let before = self.plugged.record.clone();
                self.plugged.record.give_back(&name);
                self.keep_record(&before);
            }
            Ask::Save(save) => self.save(&save),
            Ask::Gallery => self.gallery(),
            Ask::Get(id) => self.get(&id),
            Ask::Update(id) => self.update_one(&id),
            Ask::Back(id) => self.go_back(&id),
            Ask::Restore(id) => self.restore(&id),
            Ask::Export(id, dir) => self.export(&id, &dir),
            Ask::Later => {
                let news = self.peek(|s| s.plugins.news());
                self.edit(|l| {
                    for n in news {
                        l.plugins.iter_mut().filter(|p| p.id == n.id).for_each(|p| p.later = Some(n.version.clone()));
                    }
                });
            }
            Ask::Sample(dir) => self.sample(&dir),
            Ask::Again(path) => {
                if let Some(p) = &self.plugged.programs {
                    p.forget(&path);
                }
            }
        }
    }

    fn forget_found(&self) {
        if let Some(f) = self.plugins(|v| v.found.take()) {
            f.forget();
        }
    }

    /// Looks into `path` on a thread of its own: what it finds goes to the window.
    fn look_into(&self, path: &Path, making: Option<PathBuf>) {
        let (nano, store, shared, path) = (self.nano.clone(), self.plugged.store.clone(), self.shared.clone(), path.to_path_buf());
        std::thread::spawn(move || {
            let done = install::look_into(&nano, &store, &path, making);
            let mut s = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            s.plugins.doing = None;
            match done {
                Ok(f) => s.plugins.found = Some(f.into()),
                Err(e) => s.plugins.trouble = Some(wrong(e)),
            }
        });
    }

    /// Installs what was looked into.
    fn put(&mut self, answers: &Answers) {
        let Some(f) = self.plugins(|v| v.found.take()).filter(|f| f.refused.is_none()) else { return };
        self.change(&f.opened.manifest.id, &answers.name, |store| install::put(store, &f, &answers.switched, &answers.yes));
    }

    /// Goes back to the version of `id` its last update replaced.
    fn go_back(&mut self, id: &str) {
        self.forget_found();
        match install::look_back(&self.nano, &self.plugged.store, id) {
            Ok(f) => self.change(id, &crate::plugins::Name::Keep, |store| install::back(store, &f)),
            Err(e) => self.plugins(|v| v.trouble = Some(wrong(e))),
        }
    }

    /// Puts in the plugin `id` the app carries again, switched off as it came.
    fn restore(&mut self, id: &str) {
        let Some(c) = self.peek(|s| s.plugins.carried.iter().find(|c| c.id == id).cloned()) else { return };
        match carried::open(&self.nano, &self.plugged.store, &c) {
            Ok(f) if f.old.is_none() => self.change(id, &crate::plugins::Name::Keep, |store| install::put_off(store, &f)),
            Ok(f) => f.forget(),
            Err(e) => self.plugins(|v| v.trouble = Some(wrong(e))),
        }
    }

    /// Copies the file of the plugin `id` as its maker signed it into `dir`; one that is
    /// being made has none yet and is packed as it is now.
    fn export(&self, id: &str, dir: &Path) {
        let Some(p) = self.plugged.plan.plugins.iter().find(|p| p.entry.id == id) else { return };
        let version = p.opened.as_ref().map(|o| format!("-{}", o.manifest.version)).unwrap_or_default();
        let to = free_name(dir, &format!("{id}{version}"));
        let done = match &p.entry.making {
            Some(from) => plugins::tool(&self.nano, &["pack".as_ref(), from.as_os_str(), to.as_os_str()]).map(drop),
            None => std::fs::copy(self.plugged.store.file(id), &to).map(drop).map_err(|e| e.to_string()),
        };
        self.plugins(|v| match done {
            Ok(()) => (v.trouble, v.saved) = (None, Some(to)),
            Err(e) => v.trouble = Some(trouble("plugins.bad.save", e)),
        });
    }

    /// Has `put` change the files of the plugin `id`, then gives the settings what the
    /// plugins want now; `name` is the one the node goes on under when that is Tor.
    fn change(&mut self, id: &str, name: &crate::plugins::Name, put: impl FnOnce(&Store) -> std::io::Result<()>) {
        self.plugins(|v| (v.doing, v.trouble) = (Some(Doing::Put), None));
        let going = Going::of(&self.home.dir);
        self.free(id);
        let done = put(&self.plugged.store);
        self.replan();
        if let Err(e) = done {
            self.plugins(|v| (v.doing, v.trouble) = (None, Some(trouble("plugins.bad.disk", e.to_string()))));
            return;
        }
        self.settle_as(name, &going);
        self.plugins(|v| v.doing = None);
    }

    fn remove(&mut self, id: &str) {
        self.edit(|l| l.plugins.retain(|p| p.id != id));
        if let Some(p) = &self.plugged.programs {
            p.follow(&self.nano, &self.home.dir, &self.plugged.plan, &self.plugged.revs, &self.plugged.facts);
        }
        let s = &self.plugged.store;
        let _ = std::fs::remove_dir_all(s.open(id));
        let _ = std::fs::remove_dir_all(s.data(id));
        let _ = std::fs::remove_file(s.file(id));
        let _ = std::fs::remove_file(s.before(id));
        self.plugged.making.remove(id);
    }

    /// Saves the plugins that are on as one, signed with this home's own maker's key.
    fn save(&mut self, save: &Save) {
        self.plugins(|v| (v.doing, v.trouble, v.saved) = (Some(Doing::Save), None, None));
        let done = self.save_to(save);
        let mine = self.plugged.store.signer();
        self.plugins(|v| {
            v.doing = None;
            v.mine = mine;
            match done {
                Ok(p) => v.saved = Some(p),
                Err(e) => v.trouble = Some(trouble("plugins.bad.save", e)),
            }
        });
    }

    fn save_to(&self, save: &Save) -> Result<PathBuf, String> {
        let bad = |e: std::io::Error| e.to_string();
        let own = if save.own { self.own_values() } else { Values::new() };
        let id = id_of(&save.name);
        let b = Bundle { id: id.clone(), name: save.name.trim().into(), version: version_now(), about: save.about.trim().into(), own };
        let (text, files) = store::bundle(&self.plugged.plan, &b).map_err(|e| e.0)?;
        let dir = self.plugged.store.staging();
        std::fs::create_dir_all(dir.join("plugins")).map_err(bad)?;
        let made = (|| {
            std::fs::write(dir.join(n333_plugin::MANIFEST), text).map_err(bad)?;
            for (id, file) in &files {
                let to = dir.join(file);
                // One that is being made has no file yet: it is packed as it is now.
                match self.plugged.plan.plugins.iter().find(|p| p.entry.id == *id).and_then(|p| p.entry.making.clone()) {
                    Some(from) => drop(plugins::tool(&self.nano, &[OsStr::new("pack"), from.as_os_str(), to.as_os_str()])?),
                    None => drop(std::fs::copy(self.plugged.store.file(id), to).map_err(bad)?),
                }
            }
            let key = self.plugged.store.dir.join("key");
            if !key.is_file() {
                plugins::tool(&self.nano, &["key".as_ref(), key.as_os_str()])?;
            }
            let to = free_name(&save.to, &file_of(&save.name).unwrap_or(id));
            plugins::tool(&self.nano, &["pack".as_ref(), dir.as_os_str(), to.as_os_str(), key.as_os_str()])?;
            Ok(to)
        })();
        let _ = std::fs::remove_dir_all(dir);
        made
    }

    /// The settings the user changed by hand, without what tells who or where they
    /// are.
    fn own_values(&self) -> Values {
        let held = &self.plugged.record.held;
        let own = |n: &str, v: &str| names::setting(n).is_some_and(|s| !s.default.is_empty() && s.default != v && names::fits(n, v));
        self.values().into_iter().filter(|(n, v)| n != LANGUAGE && !held.contains_key(n) && own(n, v)).collect()
    }

    /// Asks which plugins needmoretruth made, on a thread of its own.
    fn gallery(&self) {
        // A page asks at every frame until it sees that it was heard. Two runs at once
        // would take away each other's files.
        let mut asking = false;
        self.plugins(|v| asking = matches!(std::mem::replace(&mut v.gallery, Gallery::Asking), Gallery::Asking));
        if asking {
            return;
        }
        let (nano, home, shared) = (self.nano.clone(), self.home.dir.clone(), self.shared.clone());
        std::thread::spawn(move || {
            let got = crate::jobs::nano(&nano, &home, &["share", "--lines", "plugins"], &[], None, false, "standard-gallery");
            let g = match got {
                Ok(o) if o.status.success() => Gallery::Here(plugins::offers(&nano, &home, &String::from_utf8_lossy(&o.stdout))),
                Ok(o) => Gallery::Failed(from_share(&String::from_utf8_lossy(&o.stderr))),
                Err(e) => Gallery::Failed(trouble("plugins.bad.other", e.to_string())),
            };
            shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plugins.gallery = g;
        });
    }

    /// Brings the plugin `id` needmoretruth made, then looks into it; one that asks nothing is
    /// installed at once.
    fn get(&self, id: &str) {
        let ours = |f: &Found| if plugins::is_ours(f.key.as_deref()) { Ok(()) } else { Err(trouble("plugins.bad.not-ours", String::new())) };
        self.bring(id, None, &["share", "--lines", "plugin", id], from_share, ours, |f| f.questions(&BTreeMap::new()).is_empty());
    }

    /// Brings the newest version of the installed plugin `id` from its maker; one that
    /// does nothing new is put in at once, else what is new is shown first.
    fn update_one(&self, id: &str) {
        let list = self.plugged.store.list();
        let site = list.plugins.iter().find(|p| p.id == id).is_some_and(|p| !plugins::is_ours(p.key.as_deref()));
        let maker = |f: &Found| if f.refused.is_none() { Ok(()) } else { Err(trouble("plugins.bad.not-maker", String::new())) };
        // The app may carry the newest one: nothing is downloaded then.
        let here = self.peek(|s| {
            let newest = &s.plugins.looked.plugins.get(id)?.version;
            s.plugins.carried.iter().find(|c| !site && c.id == id && c.version == *newest).map(|c| c.file.clone())
        });
        self.bring(id, here, &["update", "--lines", "get", id], if site { from_site } else { from_share }, maker, Found::is_quiet);
    }

    /// Runs the nano's command `words`, which downloads the plugin `id`, and looks into
    /// what came, or into the file that is `here`: installed at once when it is `quiet`, else shown. `why` reads what the
    /// command said went wrong; `whose` says whether it is of the one it should be.
    fn bring(
        &self,
        id: &str,
        here: Option<PathBuf>,
        words: &[&str],
        why: fn(&str) -> Trouble,
        whose: impl Fn(&Found) -> Result<(), Trouble> + Send + 'static,
        quiet: impl Fn(&Found) -> bool + Send + 'static,
    ) {
        self.forget_found();
        self.plugins(|v| (v.doing, v.trouble) = (Some(Doing::Get(id.into())), None));
        let (nano, home, shared, store) = (self.nano.clone(), self.home.dir.clone(), self.shared.clone(), self.plugged.store.clone());
        let (id, orders, words) = (id.to_string(), self.orders.clone(), words.iter().map(|w| (*w).to_string()).collect::<Vec<_>>());
        std::thread::spawn(move || {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let file = here.map_or_else(|| downloaded(&nano, &home, &words, why), Ok);
            let found = file.and_then(|f| install::look_into(&nano, &store, &f, None).map_err(wrong)).and_then(|f| {
                let done = if f.opened.manifest.id == id { whose(&f) } else { Err(trouble("plugins.bad.not-maker", String::new())) };
                done.inspect_err(|_| f.forget()).map(|()| f)
            });
            let mut s = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            s.plugins.doing = None;
            match found {
                Ok(f) => {
                    let ask = !quiet(&f) || (f.old.is_none() && renames(&s, &f.units(&BTreeMap::new())));
                    s.plugins.found = Some(f.into());
                    if !ask {
                        s.plugins.doing = Some(Doing::Put);
                        let _ = orders.send(Order::Plugin(Ask::Put(Answers::default())));
                    }
                }
                Err(t) => s.plugins.trouble = Some(t),
            }
        });
    }

    /// Writes the sample and the guide, and starts to work on it.
    fn sample(&mut self, dir: &Path) {
        let to = free_folder(dir, "my-333-plugin");
        match n333_plugin::guide::write(&to, &crate::catalog::english()) {
            Ok(()) => {
                self.plugins(|v| v.saved = Some(to.clone()));
                self.plugin(Ask::Make(to));
            }
            Err(e) => self.plugins(|v| v.trouble = Some(trouble("plugins.bad.disk", e.to_string()))),
        }
    }
}

/// Runs the nano's command `words`, which downloads a plugin; where its file is.
fn downloaded(nano: &Path, home: &Path, words: &[&str], why: fn(&str) -> Trouble) -> Result<PathBuf, Trouble> {
    match crate::jobs::nano(nano, home, words, &[], None, false, &crate::jobs::stem(GET)) {
        Ok(o) if o.status.success() => {
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            said.lines().rev().find_map(|l| l.strip_prefix("got ")).map(PathBuf::from).ok_or_else(|| trouble("plugins.bad.other", said))
        }
        Ok(o) => Err(why(&String::from_utf8_lossy(&o.stderr))),
        Err(e) => Err(trouble("plugins.bad.other", e.to_string())),
    }
}

/// The job files the download writes how far it is into.
pub const GET: &str = "standard-plugin";

/// Whether these modules would take a node that connects directly to Tor, so that its
/// user is asked about its name.
#[must_use]
pub fn renames(s: &Snapshot, units: &[Unit]) -> bool {
    s.has_identity
        && s.way.as_ref().is_some_and(|w| w.way == Way::Direct)
        && !s.plugins.record.hand.contains(CONNECTION)
        && plugins::sets(units, CONNECTION).as_deref() == Some("tor")
}

fn f_once<'a>(f: impl FnOnce(&mut Entry)) -> impl FnMut(&'a mut Entry) {
    let mut f = Some(f);
    move |e| {
        if let Some(f) = f.take() {
            f(e);
        }
    }
}

/// What the module `share` said went wrong, by the sentences of the update.
fn from_share(said: &str) -> Trouble {
    said_of(said, false)
}

/// [`from_share`], for the module `update` and a plugin of another maker.
fn from_site(said: &str) -> Trouble {
    said_of(said, true)
}

fn said_of(said: &str, site: bool) -> Trouble {
    let line = said.lines().rev().find_map(|l| l.strip_prefix("trouble ")).unwrap_or_default();
    let (code, about) = line.split_once(' ').unwrap_or((line, ""));
    // An app that was built without the module says so in the nano's own words.
    let key = if said.contains("Unknown command") { "plugins.bad.module" } else { plugins::why(code, site) };
    trouble(key, if key == "plugins.bad.other" { said.trim() } else { about })
}

/// The sentence for a file that could not be opened.
fn wrong(e: install::Wrong) -> Trouble {
    match e {
        install::Wrong::Read(e) => trouble("plugins.bad.read", e),
        install::Wrong::File(e) => trouble("plugins.bad.file", e),
        install::Wrong::Disk(e) => trouble("plugins.bad.disk", e),
    }
}

const fn way_word(w: &Way) -> &'static str {
    match w {
        Way::Direct => "direct",
        Way::Tor(_) => "tor",
        Way::Vpn => "vpn",
        Way::Held(_) => "held",
    }
}

/// What the app shows of the node, by the names plugins use (`names::FACTS`).
fn facts(s: &Snapshot, p: &Prefs) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut put = |k: &str, v: String| drop(out.insert(k.to_string(), v));
    let st = s.status.as_ref();
    let n = |v: Option<u64>| v.unwrap_or(0).to_string();
    put("believers", n(st.map(|s| s.believers.unwrap_or(if s.exact { s.active } else { s.estimate }))));
    put("praying", n(st.and_then(|s| s.praying)));
    put("taken", n(st.map(|s| s.took_leaf.0)));
    put("name", st.and_then(|s| s.names.iter().find(|n| n.own)).map(|n| n.id.clone()).unwrap_or_default());
    put("round", st.map_or_else(|| s.epoch_by_clock(), |s| s.epoch).to_string());
    let (now, net) = st.map_or_else(|| (s.epoch_by_clock(), u64::from(s.settings.net)), |s| (s.epoch, s.net));
    put("next", now.saturating_add(1).saturating_mul(net).to_string());
    put("round-seconds", net.to_string());
    put("connection", s.way.as_ref().map_or("held", |w| way_word(&w.way)).into());
    let touched = st.is_some_and(|s| matches!(s.touch(), crate::status::Touch::Dialled(_) | crate::status::Touch::Reached(_)));
    put("connected", if touched { "yes" } else { "no" }.into());
    let node = match s.node {
        Node::Running => "running",
        Node::Starting | Node::Restarting | Node::Unknown => "starting",
        Node::Stopped | Node::Stopping => "stopped",
        Node::Failed(_) => "failed",
    };
    put("node", node.into());
    put("neighbours", n(st.map(|s| s.neighbours)));
    put("encrypted", n(st.map(|s| s.sealed)));
    put("version", crate::update::VERSION.into());
    put("language", p.lang.code().into());
    put("zone", crate::clock::ahead().to_string());
    put("system", std::env::consts::OS.into());
    out
}

/// An id made of a name a person wrote.
fn id_of(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        match c {
            'a'..='z' | '0'..='9' => out.push(c),
            'A'..='Z' => out.push(c.to_ascii_lowercase()),
            _ if !out.ends_with('-') && !out.is_empty() => out.push('-'),
            _ => {}
        }
    }
    let out: String = out.chars().take(48).collect();
    let out = out.trim_matches('-').to_string();
    // A name in another script keeps to a number of its own, the same each time.
    if out.is_empty() || !name.is_ascii() {
        let h = n333_plugin::mark::short_hash(name.trim().as_bytes());
        return format!("{}{}{h}", out, if out.is_empty() { "set-" } else { "-" });
    }
    out
}

/// The name of a file made of a name a person wrote: as it is, without what one of
/// the systems does not take in a file's name. None when nothing is left.
fn file_of(name: &str) -> Option<String> {
    let taken = |c: char| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c };
    let words: String = name.chars().map(taken).take(60).collect();
    let out = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let out = out.trim_matches(['.', ' ', '-']).to_string();
    // Windows has devices by these names, whatever follows the point.
    let first = out.split('.').next().unwrap_or_default().to_ascii_lowercase();
    let device = ["con", "prn", "aux", "nul"].contains(&first.as_str())
        || first.strip_prefix("com").or_else(|| first.strip_prefix("lpt")).is_some_and(|n| n.chars().count() == 1 && n != "0");
    (!out.is_empty() && !device).then_some(out)
}

/// The version of what is saved now: the day, as a person writes it.
fn version_now() -> String {
    let (y, m, d) = crate::clock::day(n333_run_std::unix_now());
    format!("{y}.{m}.{d}")
}

/// The path of a file `id` in `dir` that is not there yet.
fn free_name(dir: &Path, id: &str) -> PathBuf {
    let name = |n: u32| dir.join(if n < 2 { format!("{id}.{}", n333_plugin::ENDING) } else { format!("{id}-{n}.{}", n333_plugin::ENDING) });
    (1..).map(name).find(|p| !p.exists()).unwrap_or_else(|| name(1))
}

fn free_folder(dir: &Path, id: &str) -> PathBuf {
    let name = |n: u32| dir.join(if n < 2 { id.to_string() } else { format!("{id}-{n}") });
    (1..).map(name).find(|p| !p.exists()).unwrap_or_else(|| name(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_an_id_that_stays_the_same() {
        assert_eq!(id_of("My quiet 333!"), "my-quiet-333");
        assert_eq!(id_of("가볍게"), id_of(" 가볍게 "));
        assert_ne!(id_of("가볍게"), id_of("조용히"));
        for n in ["My quiet 333!", "가볍게", "---", "é", &"x".repeat(300)] {
            assert!(n333_plugin::manifest::is_id(&id_of(n), true), "{n}: {}", id_of(n));
        }
    }

    #[test]
    fn a_saved_file_has_the_name_its_maker_wrote() {
        let is = |n: &str| file_of(n).unwrap_or_default();
        assert_eq!((is(" 나의 333 "), is("a/b: c?"), is("../key")), ("나의 333".into(), "a b c".into(), "key".into()));
        assert_eq!((is("..."), is("CON"), is("com1.x"), is("Company")), (String::new(), String::new(), String::new(), "Company".into()));
        assert!(is(&"가".repeat(300)).len() < 200);
    }

    #[test]
    fn a_change_in_a_folder_shows() {
        let d = std::env::temp_dir().join(format!("n333-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(std::fs::create_dir_all(d.join("a")).is_ok());
        let first = look_of(&d);
        assert!(std::fs::write(d.join("a/x"), "1").is_ok());
        let second = look_of(&d);
        assert!(std::fs::write(d.join(".swp"), "1").is_ok());
        assert!(first != second && second == look_of(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// What a plugin can name, and what this window reads and writes, are the same.
    #[test]
    fn the_defaults_of_the_list_are_the_apps_own() {
        let s = n333_run_std::Settings::default();
        let of = |n: &str| names::setting(n).map(|s| s.default);
        assert_eq!(of("neighbours"), Some(s.neighbours.to_string().as_str()));
        assert_eq!(of("watch"), Some(s.watch.to_string().as_str()));
        assert_eq!(of("history"), Some(n333_engine::HISTORY_STANDARD.to_string().as_str()));
        assert_eq!(of("encrypt"), Some(s.encrypt.word()));
        for (n, v) in [("nearby", s.nearby), ("serve", s.serve), ("push", s.push), ("relay", s.relay), ("lookups", s.lookups), ("mainline-dht", s.mainline_dht)]
        {
            assert_eq!(of(n), Some(on(v)), "{n}");
        }
    }
}
