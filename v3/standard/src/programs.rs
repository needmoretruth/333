//! The programs of the plugins that are on, each a process of its own: shut in by
//! `333-plugin run`, or an ordinary one its user said yes to. The window and a
//! program say one JSON object a line to each other (`n333_plugin::talk`).

use crate::link::Order;
use crate::plugins::program;
use n333_plugin::limits;
use n333_plugin::manifest::Allow;
use n333_plugin::names;
use n333_plugin::parts::Part;
use n333_plugin::store::{Plan, Runs, is_native, system};
use n333_plugin::talk::{self, Circuit, Hear, Item, Say};
use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What a program may leave unread before it is told no more.
const UNREAD: usize = 4096;
/// Lines of what a program says to its maker that are kept.
const LOGGED: usize = 200;

/// What a program shows now.
#[derive(Clone, Debug, Default)]
struct Shown {
    /// By the screen's module, or `` for all of them.
    parts: BTreeMap<String, Arc<Vec<Part>>>,
    drawings: BTreeMap<String, Arc<Vec<Item>>>,
    log: VecDeque<String>,
    /// Why it ended.
    ended: Option<String>,
}

struct Running {
    runs: Runs,
    /// The version of the plugin's files it was started from.
    rev: u64,
    child: Option<Child>,
    to: SyncSender<String>,
    shown: Arc<Mutex<Shown>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

type Table = BTreeMap<String, Running>;

/// Every program that runs, shared by the link, which starts and ends them, and
/// the window, which draws what they show.
#[derive(Clone)]
pub struct Programs {
    running: Arc<Mutex<Table>>,
    orders: Sender<Order>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    dark: Arc<AtomicBool>,
    circuits: Arc<Mutex<Vec<Circuit>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Programs {
    /// None yet. What a program asks of the app goes into `orders`.
    pub fn new(orders: Sender<Order>, repaint: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { running: Arc::default(), orders, repaint, dark: Arc::default(), circuits: Arc::default() }
    }

    /// Says whether the window is drawn dark now, which only the window knows.
    pub fn drawn_dark(&self, dark: bool) {
        self.dark.store(dark, Ordering::Relaxed);
    }

    /// Whether it is.
    #[must_use]
    pub fn is_dark(&self) -> bool {
        self.dark.load(Ordering::Relaxed)
    }

    /// What the program at `path` shows on the screen module `screen`.
    #[must_use]
    pub fn parts(&self, path: &str, screen: &str) -> Option<Arc<Vec<Part>>> {
        let t = lock(&self.running);
        let s = lock(&t.get(path)?.shown);
        s.parts.get(screen).or_else(|| s.parts.get("")).cloned()
    }

    /// What it drew on its drawing `id`.
    #[must_use]
    pub fn drawing(&self, path: &str, id: &str) -> Option<Arc<Vec<Item>>> {
        lock(&lock(&self.running).get(path)?.shown).drawings.get(id).cloned()
    }

    /// Why it ended, if it did.
    #[must_use]
    pub fn ended(&self, path: &str) -> Option<String> {
        lock(&lock(&self.running).get(path)?.shown).ended.clone()
    }

    /// What it said to its maker, the last first.
    #[must_use]
    pub fn log(&self, path: &str) -> Vec<String> {
        lock(&self.running).get(path).map(|r| lock(&r.shown).log.iter().rev().cloned().collect()).unwrap_or_default()
    }

    /// Tells the program at `path` something.
    pub fn tell(&self, path: &str, what: &Hear) {
        if let (Some(r), Ok(line)) = (lock(&self.running).get(path), talk::line(what)) {
            // One that reads nothing is not waited for.
            let _ = r.to.try_send(line);
        }
    }

    /// Runs the programs of `plan` and no others. `revs`: which version of its
    /// files each plugin has.
    pub(crate) fn follow(&self, nano: &Path, home: &Path, plan: &Plan, revs: &BTreeMap<String, u64>, facts: &BTreeMap<String, String>) {
        let rev = |path: &str| path.split('/').next().and_then(|id| revs.get(id)).copied().unwrap_or(0);
        let mut t = lock(&self.running);
        let wanted: Vec<&Runs> = plan.programs.iter().take(limits::PROGRAMS).collect();
        t.retain(|path, r| wanted.iter().any(|w| w.path == *path && **w == r.runs) && r.rev == rev(path));
        // One that ended by itself is not left behind as a dead process.
        for r in t.values_mut() {
            if r.child.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None))) {
                r.child = None;
            }
        }
        for w in wanted {
            if !t.contains_key(&w.path) {
                let r = self.start(nano, home, w, rev(&w.path), facts);
                t.insert(w.path.clone(), r);
            }
        }
    }

    /// Ends the program at `path`, so that [`Self::follow`] starts it again.
    pub(crate) fn forget(&self, path: &str) {
        lock(&self.running).remove(path);
    }

    /// Ends them all: the window closes.
    pub fn end(&self) {
        lock(&self.running).clear();
    }

    /// Tells the programs that may know them what the app shows now.
    pub(crate) fn facts(&self, facts: &BTreeMap<String, String>) {
        let Ok(line) = talk::line(&Hear::Facts { facts: facts.clone() }) else { return };
        for r in lock(&self.running).values().filter(|r| r.runs.program.allow.contains(&Allow::Facts)) {
            let _ = r.to.try_send(line.clone());
        }
    }

    /// Tells the programs that may know them the Tor circuits there are now.
    pub(crate) fn circuits(&self, now: Vec<Circuit>) {
        if *lock(&self.circuits) == now {
            return;
        }
        (*lock(&self.circuits)).clone_from(&now);
        let Ok(line) = talk::line(&Hear::Circuits { circuits: now }) else { return };
        for r in lock(&self.running).values().filter(|r| r.runs.program.allow.contains(&Allow::Circuits)) {
            let _ = r.to.try_send(line.clone());
        }
    }

    /// Whether any program looks at them.
    pub(crate) fn see_circuits(&self) -> bool {
        lock(&self.running).values().any(|r| r.runs.program.allow.contains(&Allow::Circuits))
    }

    fn start(&self, nano: &Path, home: &Path, runs: &Runs, rev: u64, facts: &BTreeMap<String, String>) -> Running {
        let shown: Arc<Mutex<Shown>> = Arc::default();
        let (to, rx) = sync_channel::<String>(UNREAD);
        let mut r = Running { runs: runs.clone(), rev, child: None, to, shown: Arc::clone(&shown) };
        let mut child = match command(nano, home, runs).and_then(|mut c| {
            c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            n333_modkit::os::no_window(&mut c).spawn().map_err(|e| format!("{}: {e}", c.get_program().display()))
        }) {
            Ok(c) => c,
            Err(e) => {
                lock(&shown).ended = Some(e);
                return r;
            }
        };
        if let Some(mut pipe) = child.stdin.take() {
            std::thread::spawn(move || {
                while let Ok(line) = rx.recv() {
                    if pipe.write_all(line.as_bytes()).and_then(|()| pipe.flush()).is_err() {
                        return;
                    }
                }
            });
        }
        let known = if runs.program.allow.contains(&Allow::Facts) { facts.clone() } else { BTreeMap::new() };
        if let Ok(line) = talk::line(&Hear::Start { facts: known }) {
            let _ = r.to.try_send(line);
        }
        if runs.program.allow.contains(&Allow::Circuits)
            && let Ok(line) = talk::line(&Hear::Circuits { circuits: lock(&self.circuits).clone() })
        {
            let _ = r.to.try_send(line);
        }
        if let (Some(out), Some(err)) = (child.stdout.take(), child.stderr.take()) {
            let hears = Hears {
                shown,
                allow: runs.program.allow.clone(),
                orders: self.orders.clone(),
                repaint: Arc::clone(&self.repaint),
                name: runs.name.clone(),
                path: runs.path.clone(),
            };
            std::thread::spawn(move || hears.listen(out, err));
        }
        r.child = Some(child);
        r
    }
}

/// How the program of `r` is run.
fn command(nano: &Path, home: &Path, r: &Runs) -> Result<Command, String> {
    let p = &r.program;
    if is_native(p) {
        let file = p.native.get(&system()).map(|f| r.dir.join(f)).ok_or("it has no program for this system")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700));
        }
        std::fs::create_dir_all(&r.data).map_err(|e| e.to_string())?;
        let mut c = Command::new(file);
        c.current_dir(&r.data).env("N333_PLUGIN", &r.dir);
        return Ok(c);
    }
    let file = p.file.as_ref().ok_or("it has no program for this system")?;
    let mut c = Command::new(program(nano));
    c.arg("run").arg("--home").arg(home).arg("--dir").arg(&r.dir).arg("--data").arg(&r.data).arg("--file").arg(file);
    c.args(["--memory", &p.memory.to_string(), "--folder", &p.folder.to_string()]);
    for a in &p.allow {
        c.args(["--allow", &a.word()]);
    }
    // What is in the environment of the window is not the program's to know.
    c.env_clear();
    for keep in ["SystemRoot", "TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(keep) {
            c.env(keep, v);
        }
    }
    Ok(c)
}

/// What listens to one program.
struct Hears {
    shown: Arc<Mutex<Shown>>,
    allow: Vec<Allow>,
    orders: Sender<Order>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    name: n333_plugin::manifest::Text,
    path: String,
}

impl Hears {
    fn listen(self, out: impl Read, err: impl Read + Send + 'static) {
        let words = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = err.take(1 << 20).read_to_end(&mut b);
            String::from_utf8_lossy(&b).trim().to_string()
        });
        let mut out = BufReader::new(out);
        loop {
            let mut line = Vec::new();
            let most = u64::try_from(limits::MESSAGE).unwrap_or(u64::MAX) + 1;
            match (&mut out).take(most).read_until(b'\n', &mut line) {
                Ok(n) if n > 0 && line.ends_with(b"\n") => match talk::read(&String::from_utf8_lossy(&line)) {
                    Ok(say) => self.take(say),
                    Err(e) => self.log(format!("not understood: {e}")),
                },
                _ => break,
            }
            (self.repaint)();
        }
        drop(out);
        let last = words.join().unwrap_or_default();
        lock(&self.shown).ended = Some(last);
        (self.repaint)();
    }

    fn log(&self, line: String) {
        let mut s = lock(&self.shown);
        s.log.push_back(line);
        if s.log.len() > LOGGED {
            s.log.pop_front();
        }
    }

    fn take(&self, say: Say) {
        match say {
            Say::Show { screen, parts } => {
                if parts.len() > limits::PARTS {
                    return self.log(format!("more than {} parts", limits::PARTS));
                }
                if let Some(e) = parts.iter().find_map(|p| p.check(&screen).err()) {
                    return self.log(e.0);
                }
                lock(&self.shown).parts.insert(screen, Arc::new(parts));
            }
            Say::Draw { id, items } => {
                if items.len() > limits::DRAWN {
                    return self.log(format!("more than {} pieces in one drawing", limits::DRAWN));
                }
                lock(&self.shown).drawings.insert(id, Arc::new(items));
            }
            Say::Set { name, value } if self.allow.contains(&Allow::Settings) => {
                let asked = names::setting(&name).is_some_and(|s| s.asks == Some(value.as_str()));
                if !names::fits(&name, &value) || asked {
                    return self.log(format!("`{name}` cannot be set to `{value}` by a program"));
                }
                let _ = self.orders.send(Order::Said(self.path.clone(), name, value));
            }
            Say::Notice { title, text } if self.allow.contains(&Allow::Notice) => {
                let _ = self.orders.send(Order::Notice(self.name.clone(), title.chars().take(200).collect(), text.chars().take(1000).collect()));
            }
            Say::NewCircuits if self.allow.contains(&Allow::Circuits) => {
                let _ = self.orders.send(Order::NewCircuits);
            }
            Say::Log { text } => self.log(text.chars().take(2000).collect()),
            other => self.log(format!("it may not: {}", talk::line(&other).unwrap_or_default().trim().chars().take(200).collect::<String>())),
        }
    }
}
