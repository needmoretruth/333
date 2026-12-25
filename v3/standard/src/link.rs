//! The window's link to the node, on a thread of its own so the window never
//! waits: it asks the running node for its status every second over the local
//! API, reads the home's files (settings, installed and switched-off modules),
//! and carries out what the user asked through the nano's own commands: start
//! the node (`333-nano start`, which registers it with the machine's service
//! manager so it comes back after a reboot), switch a module (`333-nano module
//! on|off`), apply settings (the node reads them at start, so it restarts). It
//! also installs the modules the app arrived with (see [`bundled_dir`]).

pub mod apply;
pub mod away;
mod plugged;
mod reset;

use crate::programs::Programs;
use crate::status::Status;
use n333_modkit::kept::{self, Place};
use n333_modkit::manifest::{self, Manifest};
use n333_modkit::update::Note;
use n333_modkit::way::State;
use n333_modkit::{Registry, TRANSPORTS, Way, os};
use n333_run_std::prayers::{self, Prayer};
use n333_run_std::{Home, Settings};
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub(crate) use plugged::closed;
pub use plugged::{GET as GET_PLUGIN, renames};

/// How often the status is read.
const EVERY: Duration = Duration::from_secs(1);
/// How long a stopping node may take before the window says so.
const STOP_WITHIN: Duration = Duration::from_secs(15);
/// Whether the folder has a name to run.
fn named(home: &Home) -> bool {
    std::fs::read_dir(home.dir.join("identities")).is_ok_and(|mut d| d.next().is_some())
}

/// How long a started node may take to answer before the window says it failed
/// (a service manager starts it a moment after `333-nano start` returns).
const ANSWER_WITHIN: Duration = Duration::from_secs(20);

/// The file in the home that says its user switched the node off in the window.
const OFF: &str = "standard-off";

/// The node process as the window sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Node {
    /// Not looked at yet.
    #[default]
    Unknown,
    /// It answers on its socket.
    Running,
    /// Nothing answers and nothing is starting.
    Stopped,
    /// Started by the window, not answering yet.
    Starting,
    /// Stopped to take new settings, starting again.
    Restarting,
    /// Switched off in the window, not gone yet.
    Stopping,
    /// It did not start, or ended by itself; its last words.
    Failed(String),
}

/// Everything the window draws from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// The node process.
    pub node: Node,
    /// Its last status, while it answers.
    pub status: Option<Status>,
    /// Installed modules: name and version.
    pub installed: Vec<(String, String)>,
    /// Modules switched off.
    pub off: Vec<String>,
    /// Switches being carried out: module and the state asked for.
    pub pending: Vec<(String, bool)>,
    /// The settings file as saved.
    pub settings: Settings,
    /// The text of the contacts file the settings name.
    pub contacts: String,
    /// Whether the home holds an identity (a node can run).
    pub has_identity: bool,
    /// The last thing that went wrong, for the user.
    pub problem: Option<String>,
    /// The longer commands asked for, the last of each kind.
    pub jobs: Vec<crate::jobs::Done>,
    /// Whether the app carries the Tor module a new node can enter through.
    pub can_tor: bool,
    /// Whether it carries what signs files and works without the internet.
    pub can_offline: bool,
    /// Whether the home is one kept without the internet, whose node never runs
    /// (spec/offline.md).
    pub offline: bool,
    /// How the home's node connects, `None` while that cannot be read
    /// (`n333_modkit::way`).
    pub way: Option<State>,
    /// Where the home keeps the backup of its name, `None` when it has none
    /// (`n333_modkit::kept`).
    pub backup: Option<Place>,
    /// The file it is in.
    pub backup_file: Option<PathBuf>,
    /// The version, and newer ones ([`crate::update`]).
    pub update: crate::update::View,
    /// This node's prayers that other nodes took, oldest first
    /// (`n333_run_std::prayers`).
    pub prayers: Arc<Vec<Prayer>>,
    /// The names this home has ([`crate::away`]).
    pub names: Arc<crate::away::Names>,
    /// The plugins ([`crate::plugins`]).
    pub plugins: crate::plugins::View,
    /// What 333 took of this computer when the window last asked ([`crate::machine`]).
    pub machine: Option<Arc<crate::machine::Machine>>,
    /// Setting back and taking away ([`crate::reset`]).
    pub reset: crate::reset::View,
    /// How the node's own values were applied last ([`apply`]).
    pub applied: apply::Applied,
}

impl Snapshot {
    /// The epoch of now by this computer's clock, for a node that does not answer.
    #[must_use]
    pub fn epoch_by_clock(&self) -> u64 {
        n333_run_std::unix_now() / u64::from(self.settings.net.max(1))
    }

    /// Whether a window that showed `other` shows this too: the clocks the node
    /// counts every second are left out, so a second in which nothing happened
    /// draws nothing.
    fn shows_as(&self, other: &Self) -> bool {
        let still = |s: &Self| {
            let mut s = s.clone();
            let touch = s.status.as_ref().map(|s| std::mem::discriminant(&s.touch()));
            if let Some(s) = &mut s.status {
                (s.now, s.served, s.traffic) = (0, 0, None);
                (s.contact_age, s.reached_age) = (s.contact_age.map(|_| 0), s.reached_age.map(|_| 0));
            }
            (touch, s)
        };
        still(self) == still(other)
    }
}

/// The prayers on record, with the one of now when the node has it taken and
/// the record does not say so yet (or an older node keeps none).
fn prayers_now(kept: &Arc<Vec<Prayer>>, s: Option<&Status>) -> Arc<Vec<Prayer>> {
    let Some(s) = s.filter(|s| s.took_leaf.0 > 0 && kept.last().is_none_or(|p| p.epoch < s.epoch)) else { return kept.clone() };
    let mut all = kept.to_vec();
    all.push(Prayer { epoch: s.epoch, at: s.now, nodes: s.took_leaf.0 });
    Arc::new(all)
}

/// What the user asked for.
#[derive(Debug)]
pub enum Order {
    /// Start the node.
    Start,
    /// Stop the node and start it again (its modules with it).
    Restart,
    /// Stop the node, and leave it off after a reboot and when the window opens
    /// again, until [`Order::Start`].
    Stop,
    /// Switch a module on (`true`) or off.
    Switch(String, bool),
    /// Connect this way from now on, as the user chose after reading what others
    /// then see.
    Way(crate::entry::Pick),
    /// Tor itself through this VPN, or through none.
    TorVpn(Option<String>),
    /// Turn the kill switch of the way the node goes now on, or off as the user
    /// chose after reading what others can see then.
    KillSwitch(bool),
    /// Save the node's own values of these settings and the contacts file text, and
    /// restart the node; the ones from before when it does not run with them ([`apply`]).
    Apply(Box<Settings>, String),
    /// Give a Tor module these bridge lines and switch it on.
    Bridges(String, Vec<String>),
    /// Give module `.0` the setting `.1` with these values.
    Set(String, String, Vec<String>),
    /// Say this affiliation and message (list codes, empty for none) from now
    /// on: saved and given to the running node without a restart.
    Tag(String, String),
    /// Run a longer command on a thread of its own ([`crate::jobs`]).
    Job(crate::jobs::Job),
    /// Let go of what the job of this kind said: it holds the backup, and the
    /// user is done looking at it.
    Forget(&'static str),
    /// Make this home's identity the way the first run chose ([`crate::entry`]).
    Enter(Box<crate::entry::Entry>),
    /// Make a new name for this home: for one more node, or to go on under
    /// ([`crate::grow`]).
    Grow(crate::grow::Ask),
    /// Change the version of the app, or how that is done ([`crate::update`]).
    Update(crate::update::Ask),
    /// Measure what 333 takes of this computer, or make room ([`crate::machine`]).
    Machine(crate::machine::Ask),
    /// Set settings back, or take data or the app away ([`crate::reset`]).
    Reset(crate::reset::Ask),
    /// The user has read what the last change of version came to.
    Read,
    /// Another name of this home, or the way from before a plugin.
    Name(away::Ask),
    /// What the user asked of the plugins ([`crate::plugins`]).
    Plugin(crate::plugins::Ask),
    /// The program `.0` of a plugin gives the setting `.1` the value `.2`.
    Said(String, String, String),
    /// A program asks for new Tor circuits.
    NewCircuits,
    /// The program `.0` of a plugin shows a notice of the system: its heading and words.
    Notice(n333_plugin::manifest::Text, String, String),
}

/// The handle the window holds.
pub struct Link {
    shared: Arc<Mutex<Snapshot>>,
    orders: Sender<Order>,
    /// The programs of the plugins.
    pub programs: Programs,
    /// The letters, read from their module.
    pub letters: crate::letters::Letters,
}

impl Link {
    /// Starts the thread. `repaint` is called whenever the snapshot changed.
    #[must_use]
    pub fn start(home: PathBuf, nano: PathBuf, auto_start: bool, repaint: Box<dyn Fn() + Send + Sync>) -> Self {
        let home = Home::new(home);
        // A change of the name that was cut short with the window, not one another
        // window is making.
        if crate::second::ours() || !n333_modkit::update::window_open(&home.dir) {
            let _ = crate::away::undo(&home.dir);
        }
        // Known before the first frame: a window that is about to start its node
        // says so, and not for a blink that the node is off.
        let offline = home.offline();
        let starts = auto_start && !offline && !home.dir.join(OFF).exists() && named(&home);
        let node = if starts { Node::Starting } else { Node::default() };
        let shared = Arc::new(Mutex::new(Snapshot { node, offline, has_identity: named(&home), ..Snapshot::default() }));
        let (orders, rx) = channel();
        let log_from = std::fs::metadata(home.log()).map_or(0, |m| m.len());
        let repaint: Arc<dyn Fn() + Send + Sync> = Arc::from(repaint);
        let programs = Programs::new(orders.clone(), Arc::clone(&repaint));
        let letters = crate::letters::Letters::start(&home.dir, Arc::clone(&repaint));
        let mut worker = Worker {
            plugged: plugged::Plugged::new(&home.dir, Some(programs.clone())),
            asked: None,
            orders: orders.clone(),
            home,
            nano,
            names: Default::default(),
            started: starts.then(Instant::now),
            log_from,
            held: false,
            bundled_done: false,
            window: None,
            shared: shared.clone(),
            repaint,
            prayers: (None, Arc::default()),
            shown: Snapshot::default(),
        };
        std::thread::spawn(move || worker.run(&rx, starts));
        Self { shared, orders, programs, letters }
    }

    /// A copy of what the thread knows now.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// A way to hand it orders from elsewhere.
    #[must_use]
    pub fn orders(&self) -> Sender<Order> {
        self.orders.clone()
    }

    /// Hands the thread an order.
    pub fn send(&self, order: Order) {
        let _ = self.orders.send(order);
    }
}

/// What a window does as it opens, without one: the home and its node in step with
/// the app that is installed now ([`crate::update::settle`]).
pub(crate) fn settle(home: &Path, nano: &Path) {
    let shared = Arc::new(Mutex::new(Snapshot::default()));
    let mut w = Worker {
        plugged: plugged::Plugged::new(home, None),
        asked: None,
        orders: channel().0,
        home: Home::new(home.to_path_buf()),
        nano: nano.to_path_buf(),
        names: Default::default(),
        started: None,
        log_from: 0,
        held: false,
        bundled_done: false,
        window: None,
        shared,
        repaint: Arc::new(|| ()),
        prayers: (None, Arc::default()),
        shown: Snapshot::default(),
    };
    w.refresh();
    w.set_up();
}

/// One request to the local API: the answer without its version line, or `None`
/// when no node answers.
fn request(socket: &Path, what: &str) -> Option<String> {
    os::request(socket, what, Duration::from_secs(3))
}

/// The last two lines of a text, for a node that did not start or ended.
fn last_words(text: &str) -> String {
    let last: Vec<&str> = text.lines().rev().map(str::trim).filter(|l| !l.is_empty()).take(2).collect();
    last.into_iter().rev().collect::<Vec<_>>().join(" ")
}

/// The folder of modules the app arrived with, beside the nano it drives: a
/// signed manifest and the module programs, as a module source lays them out.
#[must_use]
pub fn bundled_dir(nano: &Path) -> Option<PathBuf> {
    arrived(nano, "modules", manifest::TEXT_NAME)
}

/// The folder `name` the app arrived with, which holds the file `list`: beside the nano
/// on Windows and in a folder that was exported, `../lib/333/` on Linux, `../Resources/`
/// in a macOS app.
pub(crate) fn arrived(nano: &Path, name: &str, list: &str) -> Option<PathBuf> {
    let dir = nano.parent().filter(|d| d.is_absolute())?;
    ["", "../lib/333", "../Resources"].iter().map(|p| dir.join(p).join(name)).find(|d| d.join(list).is_file())
}

/// One module the app arrived with, for this system.
struct Carried {
    /// Its name (`arti` for `333-mod-arti`).
    name: String,
    /// Its version, as the signed manifest lists it.
    version: String,
    /// The program file.
    file: PathBuf,
}

/// The modules of [`bundled_dir`] for this system. The manifest of a release lists
/// every system's files; the package carries this system's modules, not all of
/// them (no 333-mod-tor, which needs a tor program).
fn carried(nano: &Path) -> Vec<Carried> {
    let Some(dir) = bundled_dir(nano) else { return Vec::new() };
    let Some(m) = std::fs::read_to_string(dir.join(manifest::TEXT_NAME)).ok().and_then(|t| Manifest::parse(&t)) else { return Vec::new() };
    let here = n333_modkit::target_here();
    m.files
        .iter()
        .filter(|e| e.target == here && dir.join(e.file_name()).is_file())
        .filter_map(|e| {
            let name = e.name.strip_prefix(n333_modkit::PROGRAM_PREFIX)?;
            Some(Carried { name: name.to_string(), version: e.version.clone(), file: dir.join(e.file_name()) })
        })
        .collect()
}

/// Whether the module for files lies beside the nano, as where it was built.
fn beside(nano: &Path) -> bool {
    nano.with_file_name(os::program_name(&format!("{}{}", n333_modkit::PROGRAM_PREFIX, crate::offline::MODULE))).is_file()
}

/// Adds `name` to the list file `file` in the home unless it is there.
pub(crate) fn note(home: &Path, file: &str, name: &str) {
    let path = home.join(file);
    let mut names: Vec<String> = std::fs::read_to_string(&path).unwrap_or_default().lines().map(str::to_string).collect();
    if !names.iter().any(|n| n == name) {
        names.push(name.to_string());
        let _ = std::fs::create_dir_all(home).and_then(|()| os::make_private_dir(home));
        let _ = std::fs::write(&path, names.iter().map(|n| format!("{n}\n")).collect::<String>());
    }
}

struct Worker {
    home: Home,
    nano: PathBuf,
    /// What the names looked like when they were read ([`crate::away::stamp`]).
    names: [Option<std::time::SystemTime>; 2],
    /// When the window last started the node, until it answers.
    started: Option<Instant>,
    /// How long the log was before that ([`Worker::mark`]).
    log_from: u64,
    /// Whether the home is half emptied: nothing is done with it but to go on.
    held: bool,
    /// Whether the bundled modules were looked at since the home had an identity.
    bundled_done: bool,
    /// Held while this window is open ([`crate::update::hold_window`]).
    window: Option<std::fs::File>,
    shared: Arc<Mutex<Snapshot>>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    /// Where the window's orders come from: a thread's answer can be one.
    orders: Sender<Order>,
    /// The plugins ([`plugged`]).
    plugged: plugged::Plugged,
    /// When this window last looked for newer versions by itself (Unix seconds); `None`
    /// until it has seen whether to as it opened.
    asked: Option<u64>,
    /// The prayers' file as last read: when it was changed and what it said.
    prayers: (Option<(std::time::SystemTime, u64)>, Arc<Vec<Prayer>>),
    /// What the screen showed after the last look ([`Snapshot::shows_as`]).
    shown: Snapshot,
}

impl Worker {
    /// What a window does once, as it opens; `starts` when its node goes on with it.
    fn open(&mut self, starts: bool) {
        let has = |name: &str| carried(&self.nano).iter().any(|c| c.name == name);
        let (can_tor, can_offline) = (has(crate::entry::TOR), has(crate::offline::MODULE) || beside(&self.nano));
        // Said once, by the first window that opens after a change of version.
        let after = Note::After.read(&self.home.dir);
        Note::After.clear(&self.home.dir);
        self.with(|s| (s.can_tor, s.can_offline, s.update.after) = (can_tor, can_offline, after));
        self.refresh();
        self.names();
        self.set_up();
        // Before the node starts: it goes the way they say from its first packet.
        self.plugins_open();
        if starts && self.peek(|s| s.node != Node::Running) {
            self.start();
        }
        self.resume_search();
        self.resume_growing();
        self.look_when_due();
    }

    fn run(&mut self, rx: &Receiver<Order>, starts: bool) {
        self.open(starts);
        loop {
            match rx.recv_timeout(EVERY) {
                Ok(Order::Reset(ask)) => {
                    self.mark();
                    if self.reset(ask) {
                        return;
                    }
                    self.on_its_way();
                }
                Ok(order) if !self.held => {
                    if self.peek(|s| s.node == Node::Running) {
                        self.mark();
                    }
                    self.order(order);
                    self.on_its_way();
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.held {
                continue;
            }
            self.refresh();
            self.install_bundled();
            self.apply_defaults();
            self.forget_searches();
            self.plug();
            self.look_when_due();
            self.names();
        }
    }

    /// Carries out one order; a [`Order::Reset`] is the loop's own, which it can end.
    fn order(&mut self, order: Order) {
        match order {
            Order::Reset(_) => {}
            Order::Start => self.start(),
            Order::Restart => self.restart(),
            Order::Stop => self.off(),
            Order::Switch(name, on) => self.switch(&name, on),
            Order::Way(pick) => {
                self.moving();
                self.go(&pick);
                // The button said "connect": it does, also from a node that is off.
                if self.peek(|s| s.problem.is_none() && matches!(s.node, Node::Stopped | Node::Failed(_))) {
                    self.start();
                }
            }
            Order::TorVpn(vpn) => {
                self.moving();
                let words = vpn.as_ref().map_or(vec!["vpn", "off"], |name| vec!["vpn", name.as_str(), "yes"]);
                self.ordered(&words);
            }
            Order::KillSwitch(on) => self.ordered(if on { &["kill-switch", "on"] } else { &["kill-switch", "off", "yes"] }),
            Order::Apply(settings, contacts) => self.apply(&settings, &contacts),
            Order::Bridges(name, lines) => self.bridges(&name, &lines),
            Order::Set(name, key, values) => {
                self.set(&name, &key, &values);
            }
            Order::Tag(affiliation, message) => self.tag(&affiliation, &message),
            Order::Job(job) => self.job(job),
            Order::Forget(kind) => self.with(|s| s.jobs.retain(|j| j.kind != kind || j.running)),
            Order::Enter(entry) => self.enter(&entry),
            Order::Grow(ask) => self.grow(&ask),
            Order::Update(ask) => self.update(ask),
            Order::Machine(ask) => self.measure(ask),
            Order::Read => self.with(|s| (s.update.stage, s.update.after) = (None, None)),
            Order::Name(ask) => self.name(&ask),
            Order::Plugin(ask) => self.plugin(ask),
            Order::NewCircuits => self.new_circuits(),
            Order::Said(path, name, value) => self.plugin_said(&path, name, value),
            Order::Notice(whose, title, text) => crate::update::notice_of(&self.home.dir, &whose, &title, &text),
        }
    }

    fn forget_searches(&mut self) {
        self.forget_search();
        self.forget_growing();
    }

    fn measure(&self, ask: crate::machine::Ask) {
        crate::machine::start(ask, self.home.dir.clone(), self.nano.clone(), &self.shared, Arc::clone(&self.repaint));
    }

    /// Starts again the first run's name search a closed window stopped
    /// ([`crate::entry::SEARCH`]), while the home still has no identity.
    fn resume_search(&mut self) {
        let path = self.home.dir.join(crate::entry::SEARCH);
        let kept = std::fs::read_to_string(&path).ok().as_deref().and_then(crate::entry::Entry::from_kept);
        match kept {
            Some(entry) if !self.peek(|s| s.has_identity) => self.enter(&entry),
            _ => {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Makes a new name for this home; a search for one is kept while it runs, to be
    /// begun again should the window close ([`crate::grow::SEARCH`]).
    fn grow(&self, ask: &crate::grow::Ask) {
        let path = self.home.dir.join(crate::grow::SEARCH);
        match ask.kept(&self.peek(|s| s.names.clone()).own) {
            Some(kept) => drop(std::fs::write(path, kept)),
            None => drop(std::fs::remove_file(path)),
        }
        crate::jobs::start(self.nano.clone(), self.home.dir.clone(), ask.job(), &self.shared);
    }

    /// Begins again the search for a further name a closed window stopped.
    fn resume_growing(&self) {
        let path = self.home.dir.join(crate::grow::SEARCH);
        let Ok(kept) = std::fs::read_to_string(&path) else { return };
        let names = self.peek(|s| s.names.clone());
        match crate::grow::Ask::from_kept(&kept, &names.own) {
            Some(ask) if self.peek(|s| s.has_identity) => self.grow(&ask),
            _ => drop(std::fs::remove_file(path)),
        }
    }

    /// Lets go of a kept search for a further name once it ended with the window open.
    fn forget_growing(&self) {
        let running = self.peek(|s| s.jobs.iter().any(|j| j.running && [crate::grow::ADD, crate::grow::MOVE].contains(&j.kind.as_str())));
        if !running {
            let _ = std::fs::remove_file(self.home.dir.join(crate::grow::SEARCH));
        }
    }

    /// Lets go of the kept search once it ended with the window open: a name was
    /// made, or it failed and the user chooses again.
    fn forget_search(&self) {
        let path = self.home.dir.join(crate::entry::SEARCH);
        let running = self.peek(|s| s.jobs.iter().any(|j| j.kind == crate::entry::KIND && j.running));
        if !running && path.exists() {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Reads the snapshot, which draws nothing.
    fn peek<R>(&self, f: impl FnOnce(&Snapshot) -> R) -> R {
        f(&self.shared.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn with<R>(&self, f: impl FnOnce(&mut Snapshot) -> R) -> R {
        let r = f(&mut self.shared.lock().unwrap_or_else(PoisonError::into_inner));
        (self.repaint)();
        r
    }

    /// Runs `333-nano --home HOME <words>` without a console window ([`crate::jobs::nano`]).
    fn nano(&self, words: &[&str]) -> std::io::Result<Output> {
        crate::jobs::nano(&self.nano, &self.home.dir, words, &[], None, false, "standard")
    }

    /// The nano's answer as a problem for the user, or `None` when it did it.
    fn problem(&self, done: std::io::Result<Output>) -> Option<String> {
        match done {
            Ok(o) if o.status.success() => None,
            Ok(o) => Some(String::from_utf8_lossy(&o.stderr).trim().to_string()),
            Err(e) => Some(format!("{}: {e}", self.nano.display())),
        }
    }

    fn refresh(&mut self) {
        let mut status = request(&self.home.control(), "status").map(|t| Status::parse(&t));
        if let Some(s) = &mut status {
            s.in_order(&self.peek(|s| s.names.clone()).own);
            let removed = self.home.dir.join(crate::grow::REMOVED);
            s.without(|id| removed.join(id).exists());
        }
        let reg = Registry::of_home(&self.home.dir);
        let installed = reg.modules().unwrap_or_default().into_iter().map(|m| (m.name, m.version)).collect();
        let off = reg.off().unwrap_or_default();
        let settings = self.home.settings().unwrap_or_default();
        let way = n333_modkit::way::state(&self.home.dir).ok();
        let backup = kept::place(&self.home.dir);
        self.window = self.window.take().or_else(crate::second::held).or_else(|| crate::update::hold_window(&self.home.dir));
        let contacts = settings.contacts.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let (has_identity, offline) = (named(&self.home), self.home.offline());
        let over = self.over(status.is_some());
        let coming = self.started.is_some();
        let changed = std::fs::metadata(prayers::path(&self.home.dir)).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if changed != self.prayers.0 {
            self.prayers = (changed, Arc::new(prayers::read(&self.home.dir)));
        }
        let kept = prayers_now(&self.prayers.1, status.as_ref());
        let mut s = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        {
            s.prayers = kept;
            s.node = match (&status, &s.node, over) {
                (Some(_), ..) => Node::Running,
                (None, _, Some(words)) => Node::Failed(words),
                (None, Node::Restarting, _) => Node::Restarting,
                (None, _, None) if coming => Node::Starting,
                (None, Node::Failed(why), None) => Node::Failed(why.clone()),
                (None, _, None) => Node::Stopped,
            };
            (s.status, s.installed, s.off, s.settings, s.contacts, s.has_identity) = (status, installed, off, settings, contacts, has_identity);
            s.way = way;
            s.offline = offline;
            s.update.refresh(&self.nano, &self.home.dir);
            (s.backup, s.backup_file) = backup.map_or((None, None), |(p, at)| (Some(p), at));
        }
        let shown = s.clone();
        drop(s);
        if !shown.shows_as(&self.shown) {
            self.shown = shown;
            (self.repaint)();
        }
    }

    /// Installs each module of [`bundled_dir`] this home does not have yet, and
    /// a newer version of one it has (after the app was updated), with
    /// `333-nano module add`, which checks it against the signed manifest beside
    /// it. Once per run of the window. A module the user removed stays removed: the
    /// names installed this way are kept in `standard-bundled`. A module the
    /// design keeps off by default is switched off before it is installed, so it
    /// never runs unasked.
    fn install_bundled(&mut self) {
        let (has_identity, installed) = self.peek(|s| (s.has_identity, s.installed.clone()));
        if self.bundled_done || !has_identity {
            return;
        }
        self.bundled_done = true;
        crate::carried::put_in(&self.nano, &self.home.dir);
        let Some(dir) = bundled_dir(&self.nano) else { return };
        let done_file = self.home.dir.join("standard-bundled");
        let mut done: Vec<String> = std::fs::read_to_string(&done_file).unwrap_or_default().lines().map(str::to_string).collect();
        let reg = Registry::of_home(&self.home.dir);
        for c in carried(&self.nano) {
            let name = c.name.as_str();
            let have = installed.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
            let wanted = match have {
                None => !done.iter().any(|d| d == name),
                Some(v) => manifest::newer(&c.version, v),
            };
            if !wanted {
                continue;
            }
            if have.is_none() && !crate::modules::default_on(name) {
                let _ = reg.set_off(name, true);
            }
            let problem = self.problem(self.nano(&["module", "add", &c.file.display().to_string()]));
            if problem.is_none() && !done.iter().any(|d| d == name) {
                done.push(name.to_string());
            }
            self.with(|s| s.problem = problem.or(s.problem.take()));
        }
        let _ = std::fs::write(&done_file, done.iter().map(|n| format!("{n}\n")).collect::<String>());
        self.wire_transports(&dir);
        self.refresh();
    }

    /// Puts the home in step with this app: its modules, their defaults, and, when
    /// the app changed since it last ran here (updated or put back, by itself or by
    /// the system), the node, which goes on with the program there is now.
    fn set_up(&mut self) {
        self.install_bundled();
        self.apply_defaults();
        let Some(last) = crate::update::changed(&self.home.dir).filter(|_| self.home.dir.is_dir()) else { return };
        if last.is_some_and(|l| manifest::newer(&l, crate::update::VERSION)) {
            let installed = self.with(|s| s.installed.clone());
            for c in carried(&self.nano) {
                if installed.iter().any(|(n, v)| *n == c.name && manifest::newer(v, &c.version)) {
                    let _ = self.nano(&["module", "rollback", &c.name]);
                }
            }
        }
        if self.with(|s| s.node == Node::Running) {
            self.stop();
            self.start();
        }
        crate::update::noted(&self.home.dir);
        self.refresh();
    }

    /// Looks for newer versions, on a thread of its own, when the user has that done by
    /// itself and it is time.
    fn look_when_due(&mut self) {
        let asked = self.asked;
        let due = self.peek(|s| if s.has_identity && !s.offline { s.update.due(asked, s.plugins.looked.tried) } else { Vec::new() });
        let what = match due.as_slice() {
            [] => {
                // Opened, and nothing to ask: from here on its time counts.
                self.asked = asked.or(Some(0)).filter(|_| self.peek(|s| s.has_identity));
                return;
            }
            [one] => Some(*one),
            _ => None,
        };
        self.asked = Some(std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()));
        if let Order::Job(job) = crate::screen::update::look(what) {
            crate::jobs::start(self.nano.clone(), self.home.dir.clone(), job, &self.shared);
        }
    }

    /// What was asked of the versions: a setting of the module, or a change of version.
    fn update(&mut self, ask: crate::update::Ask) {
        use crate::update::{Ask, MODULE};
        match ask {
            Ask::By(what, on) => self.look_by_itself(what, on),
            Ask::AutoPlugins(on) => {
                self.with(|s| s.update.rule.plugins_auto = on);
                self.set(MODULE, "plugins-auto", &[if on { "yes" } else { "no" }.into()]);
            }
            ask => crate::update::start(ask, self.nano.clone(), self.home.dir.clone(), &self.shared),
        }
    }

    /// Has newer versions of `what` looked for by itself, or no longer.
    fn look_by_itself(&mut self, what: crate::update::What, on: bool) {
        use crate::update::{MODULE, What};
        let off = self.with(|s| {
            let off = !s.update.on;
            match what {
                What::App => s.update.rule.app = on,
                What::Plugins => s.update.rule.plugins = on,
            }
            off
        });
        if off && on {
            // The whole module was switched off, which meant both: the other stays off.
            let other = if what == What::App { What::Plugins } else { What::App };
            self.with(|s| match other {
                What::App => s.update.rule.app = false,
                What::Plugins => s.update.rule.plugins = false,
            });
            if !self.set(MODULE, other.word(), &["no".into()]) {
                return;
            }
        }
        if self.set(MODULE, what.word(), &[if on { "yes" } else { "no" }.into()]) && off && on {
            self.switch(MODULE, true);
        }
    }

    /// Points each module at what the app carries beside its modules, unless the
    /// user set their own: each Tor module at the bridge programs (`lyrebird` for
    /// obfs4, webtunnel and meek; `snowflake-client`), the ESP32 module at the
    /// board's firmware images (the folder `esp32`).
    fn wire_transports(&mut self, dir: &Path) {
        let Some(base) = dir.parent().map(os::resolved) else { return };
        let settings = self.home.settings().unwrap_or_default();
        let installed = Registry::of_home(&self.home.dir).modules().unwrap_or_default();
        let mut wanted: Vec<(String, &str, PathBuf)> = Vec::new();
        for m in &installed {
            if n333_modkit::TRANSPORTS.contains(&m.name.as_str()) {
                wanted.push((m.name.clone(), "lyrebird", base.join(os::program_name("lyrebird"))));
                wanted.push((m.name.clone(), "snowflake", base.join(os::program_name("snowflake-client"))));
            } else if m.name == "esp32" {
                wanted.push((m.name.clone(), "images", base.join("esp32")));
            }
        }
        for (name, key, path) in wanted {
            let set = settings.modules.iter().any(|(k, _)| *k == format!("mod.{name}.{key}"));
            if path.exists() && !set {
                let problem = self.problem(self.nano(&["module", "set", &name, key, &path.display().to_string()]));
                self.with(|s| s.problem = problem.or(s.problem.take()));
            }
        }
    }

    /// Switches off, once, each newly installed module the design keeps off by
    /// default, so a module that arrives with the app does not run unasked.
    fn apply_defaults(&mut self) {
        let seen_file = self.home.dir.join("standard-seen");
        let seen: Vec<String> = std::fs::read_to_string(&seen_file).unwrap_or_default().lines().map(str::to_string).collect();
        let (installed, off) = self.peek(|s| (s.installed.clone(), s.off.clone()));
        let new: Vec<String> = installed.into_iter().map(|(n, _)| n).filter(|n| !seen.contains(n)).collect();
        if new.is_empty() {
            return;
        }
        let settings = self.home.settings().unwrap_or_default();
        for name in &new {
            // A Tor module that is on was switched on by the user, here or on the
            // command line: off, it would take the node off the network.
            if !crate::modules::default_on(name) && !off.contains(name) && !TRANSPORTS.contains(&name.as_str()) {
                self.switch(name, false);
            }
            // A setting the module cannot start without, chosen for the user
            // (the archive's half mode: what this node is tied to, design 6.6).
            if let Some((key, value)) = crate::modules::of(name).and_then(|k| k.first_setting)
                && !settings.modules.iter().any(|(k, _)| *k == format!("mod.{name}.{key}"))
            {
                self.set(name, key, &[value.to_string()]);
            }
        }
        let all: String = seen.iter().chain(&new).map(|n| format!("{n}\n")).collect();
        let _ = std::fs::write(&seen_file, all);
        self.refresh();
    }

    /// Gives the node room for its past windows once (D-116): 333 Standard keeps
    /// [`n333_engine::HISTORY_STANDARD`] of them where the bare nano keeps none.
    /// Only when the settings file names no `history` yet, so a user's own
    /// number, 0 included, stays.
    fn keep_history(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.home.dir.join("settings")) else {
            return;
        };
        if text.lines().any(|l| l.split_whitespace().next() == Some("history")) {
            return;
        }
        if let Ok(mut s) = self.home.settings() {
            s.history = n333_engine::HISTORY_STANDARD;
            let _ = self.home.save_settings(&s);
        }
    }

    /// `333-nano start`: the node runs and is registered to start with the
    /// machine (or, with no service manager, runs until the next boot).
    fn start(&mut self) {
        // What the app carries is in place before the node first runs: the first
        // run orders the start as soon as the identity exists, and a Tor node
        // needs its bridge programs set before its module starts.
        self.refresh();
        self.install_bundled();
        self.apply_defaults();
        self.keep_history();
        if self.home.offline() {
            return;
        }
        let _ = std::fs::remove_file(self.home.dir.join(OFF));
        self.with(|s| (s.node, s.problem) = (Node::Starting, None));
        self.mark();
        let done = self.nano(&["start"]);
        match self.problem(done) {
            None => self.started = Some(Instant::now()),
            Some(why) => self.with(|s| s.node = Node::Failed(last_words(&why))),
        }
    }

    fn job(&self, job: crate::jobs::Job) {
        if crate::offline::is_ours(&job) {
            self.bring_offline();
        }
        crate::jobs::start(self.nano.clone(), self.home.dir.clone(), job, &self.shared);
    }

    /// Files are signed and looked at before there is a name too: the module for it,
    /// which the app carries, is put in the home first, off as it always arrives.
    fn bring_offline(&self) {
        use crate::offline::MODULE;
        let reg = Registry::of_home(&self.home.dir);
        if self.peek(|s| s.has_identity) || reg.modules().is_ok_and(|m| m.iter().any(|m| m.name == MODULE)) {
            return;
        }
        let Some(file) = carried(&self.nano).into_iter().find(|c| c.name == MODULE).map(|c| c.file) else { return };
        note(&self.home.dir, "standard-seen", MODULE);
        note(&self.home.dir, "standard-bundled", MODULE);
        let _ = reg.set_off(MODULE, true);
        let _ = self.nano(&["module", "add", &file.display().to_string()]);
    }

    /// Makes the identity the way the first run chose. Through Tor the module the
    /// app carries is noted as seen and installed first, so the defaults that keep
    /// every other module off never switch it off.
    fn enter(&mut self, entry: &crate::entry::Entry) {
        use crate::entry::{KIND, RESTORE, TOR};
        let tor = matches!(entry.pick, crate::entry::Pick::Tor(_));
        let file = if tor { carried(&self.nano).into_iter().find(|c| c.name == TOR).map(|c| c.file) } else { None };
        let Some(job) = crate::entry::job(entry, file.as_deref()) else {
            let said = format!("{}{TOR}: not carried", n333_modkit::PROGRAM_PREFIX);
            let kind = if entry.backup.is_some() { RESTORE } else { KIND };
            self.with(|s| s.jobs.push(crate::jobs::Done { kind: kind.into(), running: false, ok: false, said, run: 0 }));
            return;
        };
        if tor {
            note(&self.home.dir, "standard-seen", TOR);
            note(&self.home.dir, "standard-bundled", TOR);
        }
        if let Some(kept) = entry.kept().filter(|_| entry.searches()) {
            let _ = std::fs::create_dir_all(&self.home.dir).and_then(|()| os::make_private_dir(&self.home.dir));
            let _ = std::fs::write(self.home.dir.join(crate::entry::SEARCH), kept);
        }
        crate::jobs::start(self.nano.clone(), self.home.dir.clone(), job, &self.shared);
    }

    fn switch(&mut self, name: &str, on: bool) {
        self.with(|s| s.pending.push((name.to_string(), on)));
        let problem = self.problem(self.nano(&["module", if on { "on" } else { "off" }, name]));
        self.with(|s| {
            s.pending.retain(|(n, _)| n != name);
            s.problem = problem;
        });
    }

    /// Shows a running node as starting again while a command takes it another way.
    fn moving(&self) {
        self.with(|s| {
            if s.node == Node::Running {
                s.node = Node::Restarting;
            }
        });
    }

    /// Runs the nano's command `words` and shows what went wrong, if anything.
    fn ordered(&mut self, words: &[&str]) {
        let problem = self.problem(self.nano(words));
        self.with(|s| s.problem = problem);
    }

    /// Connects the node the way the user picked from now on. Whatever is cut
    /// short in between leaves it held back, not connected another way.
    fn go(&mut self, pick: &crate::entry::Pick) {
        use crate::entry::Pick;
        match pick {
            Pick::Direct => self.ordered(&["direct", "yes"]),
            // Chosen only where a name is made.
            Pick::Offline => {}
            Pick::Tor(bridges) => self.tor_on(bridges),
            Pick::Vpn(name) => {
                let reg = Registry::of_home(&self.home.dir);
                let on = reg.transport().map_err(|e| e.to_string());
                let off = on.and_then(|t| t.map_or(Ok(false), |t| reg.set_off(&t, true).map_err(|e| e.to_string())));
                match off {
                    // Tor goes off with it, not before: the node takes both at once.
                    Ok(_) => self.ordered(&["vpn", name, "yes"]),
                    Err(why) => self.with(|s| s.problem = Some(why)),
                }
            }
        }
    }

    /// Switches on the Tor module the node last went through, else the one built
    /// into the app, added from the app's own folder when it is not there; first
    /// gives it `bridges`, when there are some, so it never starts without them.
    fn tor_on(&mut self, bridges: &[String]) {
        use crate::entry::TOR;
        let (way, installed) = self.peek(|s| (s.way.clone(), s.installed.clone()));
        let last = way.and_then(|s| if let Way::Tor(t) | Way::Held(Some(t)) = s.way { Some(t) } else { None });
        let there = |n: &str| installed.iter().any(|(i, _)| i == n);
        let name = last.filter(|t| there(t)).or_else(|| TRANSPORTS.iter().rev().find(|t| there(t)).map(|t| (*t).to_string())).unwrap_or_else(|| TOR.into());
        if !there(&name) {
            let Some(c) = carried(&self.nano).into_iter().find(|c| c.name == name) else {
                self.with(|s| s.problem = Some(format!("{}{TOR}: not carried", n333_modkit::PROGRAM_PREFIX)));
                return;
            };
            let _ = Registry::of_home(&self.home.dir).set_off(&name, true);
            self.ordered(&["module", "add", &c.file.display().to_string()]);
            if self.peek(|s| s.problem.is_some()) {
                return;
            }
        }
        if bridges.is_empty() || self.set(&name, "bridge", bridges) {
            self.switch(&name, true);
        }
    }

    /// Sets the module's bridges (`333-nano module set NAME bridge LINE...`),
    /// then switches it on.
    fn bridges(&mut self, name: &str, lines: &[String]) {
        if self.set(name, "bridge", lines) {
            self.switch(name, true);
        }
    }

    /// `333-nano module set NAME KEY VALUE...`; whether it was done.
    fn set(&mut self, name: &str, key: &str, values: &[String]) -> bool {
        let mut words = vec!["module", "set", name, key];
        words.extend(values.iter().map(String::as_str));
        let problem = self.problem(self.nano(&words));
        let done = problem.is_none();
        self.with(|s| s.problem = problem);
        done
    }

    /// Sets the tag through the nano, which saves it and tells the node.
    fn tag(&mut self, affiliation: &str, message: &str) {
        let none = |c: &str| if c.is_empty() { "none".to_string() } else { c.to_string() };
        let mut problem = self.problem(self.nano(&["affiliation", &none(affiliation)]));
        if problem.is_none() {
            problem = self.problem(self.nano(&["message", &none(message)]));
        }
        self.with(|s| s.problem = problem);
    }

    /// `333-nano stop`: the node goes off and no longer starts with the machine;
    /// the file [`OFF`] keeps the window from starting it as it opens.
    fn off(&mut self) {
        self.with(|s| s.node = Node::Stopping);
        let _ = std::fs::write(self.home.dir.join(OFF), "");
        let problem = self.problem(self.nano(&["stop"]));
        let _ = os::gone(&self.home.control(), STOP_WITHIN);
        self.started = None;
        self.with(|s| (s.node, s.status, s.problem) = (Node::Stopped, None, problem));
    }

    fn restart(&mut self) {
        self.stop();
        self.start();
    }

    /// Stops the node and waits for it to be gone; the window shows it restarting
    /// meanwhile. One on its way up is waited for first: it would go on with what it
    /// has read already.
    fn stop(&mut self) {
        let coming = self.with(|s| std::mem::replace(&mut s.node, Node::Restarting)) == Node::Starting;
        let until = Instant::now() + ANSWER_WITHIN;
        while coming && Instant::now() < until && request(&self.home.control(), "status").is_none() && self.ended().is_none() {
            std::thread::sleep(Duration::from_millis(100));
        }
        if request(&self.home.control(), "stop").is_some() {
            let _ = os::gone(&self.home.control(), STOP_WITHIN);
        }
        self.started = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_words_are_the_last_two_lines() {
        assert_eq!(last_words("a\n\nb\n c \n\n"), "b c");
        assert_eq!(last_words(""), "");
    }

    #[test]
    #[allow(clippy::unwrap_used, reason = "a test")]
    fn bundled_modules_are_found_beside_the_nano_only() {
        let dir = std::env::temp_dir().join(format!("n333-standard-bundled-{}", std::process::id()));
        let lib = dir.join("lib/333/modules");
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::create_dir_all(&lib).unwrap();
        assert_eq!(bundled_dir(&dir.join("bin/333-nano")), None);
        std::fs::write(lib.join(manifest::TEXT_NAME), "").unwrap();
        assert_eq!(bundled_dir(&dir.join("bin/333-nano")), Some(dir.join("bin/../lib/333/modules")));
        assert_eq!(bundled_dir(Path::new("333-nano")), None, "a nano on the PATH has no folder of its own");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
