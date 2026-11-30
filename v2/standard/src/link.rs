//! The window's link to the node, on a thread of its own so the window never
//! waits: it asks the running node for its status every second over the local
//! API, reads the home's files (settings, installed and switched-off modules),
//! and carries out what the user asked: start the node, switch a module (with
//! `333-nano module on|off`, the node's own manager), apply settings (the node
//! reads them at start, so it restarts).

use crate::status::Status;
use n333_modkit::Registry;
use n333_run_std::{Home, Settings};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often the status is read.
const EVERY: Duration = Duration::from_secs(1);
/// How long a stopping node may take before the window says so.
const STOP_WITHIN: Duration = Duration::from_secs(15);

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
    /// It ended by itself; its last log lines.
    Failed(String),
}

/// Everything the window draws from.
#[derive(Clone, Debug, Default)]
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
}

/// What the user asked for.
#[derive(Debug)]
pub enum Order {
    /// Start the node.
    Start,
    /// Switch a module on (`true`) or off.
    Switch(String, bool),
    /// Save these settings and contacts file text, and restart the node.
    Apply(Box<Settings>, String),
}

/// The handle the window holds.
pub struct Link {
    shared: Arc<Mutex<Snapshot>>,
    orders: Sender<Order>,
}

impl Link {
    /// Starts the thread. `repaint` is called whenever the snapshot changed.
    #[must_use]
    pub fn start(home: PathBuf, nano: PathBuf, auto_start: bool, repaint: Box<dyn Fn() + Send>) -> Self {
        let shared = Arc::new(Mutex::new(Snapshot::default()));
        let (orders, rx) = channel();
        let mut worker = Worker { home: Home::new(home), nano, child: None, shared: shared.clone(), repaint };
        std::thread::spawn(move || worker.run(&rx, auto_start));
        Self { shared, orders }
    }

    /// A copy of what the thread knows now.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Hands the thread an order.
    pub fn send(&self, order: Order) {
        let _ = self.orders.send(order);
    }
}

/// One request to the local API: the answer without its version line, or `None`
/// when no node answers.
fn request(socket: &Path, what: &str) -> Option<String> {
    let mut s = UnixStream::connect(socket).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    s.write_all(format!("{what}\n").as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    out.strip_prefix("api 1").map(|r| r.trim_start_matches('\n').to_string())
}

/// The last lines of a log, for a node that ended.
fn tail(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let last: Vec<&str> = text.lines().rev().filter(|l| !l.trim().is_empty()).take(2).collect();
    last.into_iter().rev().collect::<Vec<_>>().join(" ")
}

struct Worker {
    home: Home,
    nano: PathBuf,
    child: Option<Child>,
    shared: Arc<Mutex<Snapshot>>,
    repaint: Box<dyn Fn() + Send>,
}

impl Worker {
    fn run(&mut self, rx: &Receiver<Order>, auto_start: bool) {
        self.refresh();
        self.apply_defaults();
        if auto_start && self.with(|s| s.node == Node::Stopped && s.has_identity) {
            self.start();
        }
        loop {
            match rx.recv_timeout(EVERY) {
                Ok(Order::Start) => self.start(),
                Ok(Order::Switch(name, on)) => self.switch(&name, on),
                Ok(Order::Apply(settings, contacts)) => self.apply(&settings, &contacts),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.refresh();
            self.apply_defaults();
        }
    }

    fn with<R>(&self, f: impl FnOnce(&mut Snapshot) -> R) -> R {
        let r = f(&mut self.shared.lock().unwrap_or_else(PoisonError::into_inner));
        (self.repaint)();
        r
    }

    /// Whether the node this window started is still alive; reaps it once it ended.
    fn child_alive(&mut self) -> bool {
        match self.child.as_mut().map(Child::try_wait) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                false
            }
            None => false,
        }
    }

    fn refresh(&mut self) {
        let status = request(&self.home.control(), "status").map(|t| Status::parse(&t));
        let reg = Registry::of_home(&self.home.dir);
        let installed = reg.modules().unwrap_or_default().into_iter().map(|m| (m.name, m.version)).collect();
        let off = reg.off().unwrap_or_default();
        let settings = self.home.settings().unwrap_or_default();
        let contacts = settings.contacts.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let has_identity = std::fs::read_dir(self.home.dir.join("identities")).is_ok_and(|mut d| d.next().is_some());
        let had_child = self.child.is_some();
        let alive = self.child_alive();
        let log = self.home.log();
        self.with(|s| {
            s.node = match (&status, &s.node) {
                (Some(_), _) => Node::Running,
                (None, Node::Restarting) => Node::Restarting,
                (None, _) if alive => Node::Starting,
                (None, _) if had_child => Node::Failed(tail(&log)),
                (None, Node::Failed(why)) => Node::Failed(why.clone()),
                (None, _) => Node::Stopped,
            };
            (s.status, s.installed, s.off, s.settings, s.contacts, s.has_identity) = (status, installed, off, settings, contacts, has_identity);
        });
    }

    /// Switches off, once, each newly installed module the design keeps off by
    /// default, so a module that arrives with the app does not run unasked.
    fn apply_defaults(&mut self) {
        let seen_file = self.home.dir.join("standard-seen");
        let seen: Vec<String> = std::fs::read_to_string(&seen_file).unwrap_or_default().lines().map(str::to_string).collect();
        let (installed, off) = self.with(|s| (s.installed.clone(), s.off.clone()));
        let new: Vec<String> = installed.into_iter().map(|(n, _)| n).filter(|n| !seen.contains(n)).collect();
        if new.is_empty() {
            return;
        }
        for name in &new {
            if !crate::modules::default_on(name) && !off.contains(name) {
                self.switch(name, false);
            }
        }
        let all: String = seen.iter().chain(&new).map(|n| format!("{n}\n")).collect();
        let _ = std::fs::write(&seen_file, all);
        self.refresh();
    }

    fn start(&mut self) {
        if self.child_alive() {
            return;
        }
        let spawned = std::fs::File::create(self.home.log()).and_then(|log| {
            let err = log.try_clone()?;
            // Its own process group: a Ctrl-C meant for the window leaves the node running.
            Command::new(&self.nano).arg("--home").arg(&self.home.dir).arg("run").stdin(Stdio::null()).stdout(log).stderr(err).process_group(0).spawn()
        });
        match spawned {
            Ok(child) => {
                self.child = Some(child);
                self.with(|s| (s.node, s.problem) = (Node::Starting, None));
            }
            Err(e) => self.with(|s| s.problem = Some(format!("{}: {e}", self.nano.display()))),
        }
    }

    fn switch(&mut self, name: &str, on: bool) {
        self.with(|s| s.pending.push((name.to_string(), on)));
        let word = if on { "on" } else { "off" };
        let done = Command::new(&self.nano).arg("--home").arg(&self.home.dir).args(["module", word, name]).stdin(Stdio::null()).output();
        let problem = match done {
            Ok(o) if o.status.success() => None,
            Ok(o) => Some(String::from_utf8_lossy(&o.stderr).trim().to_string()),
            Err(e) => Some(format!("{}: {e}", self.nano.display())),
        };
        self.with(|s| {
            s.pending.retain(|(n, _)| n != name);
            s.problem = problem;
        });
    }

    /// Stops the node, saves, and starts it again.
    fn apply(&mut self, settings: &Settings, contacts: &str) {
        let was_running = self.with(|s| {
            let running = s.node == Node::Running;
            s.node = Node::Restarting;
            running
        });
        if was_running {
            let _ = request(&self.home.control(), "stop");
            let until = Instant::now() + STOP_WITHIN;
            while Instant::now() < until && (request(&self.home.control(), "status").is_some() || self.child_alive()) {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        let mut problem = self.home.save_settings(settings).err().map(|e| e.to_string());
        if let Some(path) = &settings.contacts {
            problem = problem.or_else(|| std::fs::write(path, contacts).err().map(|e| format!("{path}: {e}")));
        }
        self.with(|s| (s.node, s.problem) = (Node::Stopped, problem));
        self.start();
    }
}
