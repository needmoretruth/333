//! The node's modules: started with the node, watched, started again.
//!
//! Each installed module runs as its own process, `333-mod-<name>`, linked to the
//! node by its standard input and output (`n333_modkit::link`). Its standard
//! error goes into `modules/<name>.log`, kept within bounds (`crate::logs`). A module that ends is started again after 1 second,
//! then 2, 4, up to 60, and the wait drops back to 1 second once it has run for a
//! minute. A module that does not say Hello within 10 seconds is ended and
//! started again the same way. One that ends three times in a row before it is
//! ready is a problem in `status` until it is ready or has run for a minute. When the node stops, each module gets Stop and two
//! seconds before it is killed.

use crate::node::Input;
use n333_modkit::frame::{self, ASK, HELLO, SETUP, STATE, STOP};
use n333_modkit::{Installed, Message, Registry};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

/// How long a new module may take to say Hello.
const HELLO_WITHIN: Duration = Duration::from_secs(10);
/// The longest wait before a start again.
const MAX_BACKOFF: Duration = Duration::from_secs(60);

/// What a module's socket brought to the loop: the module, which start of it
/// (older starts' frames are dropped), and the frame or `None` when it closed.
#[derive(Debug)]
pub(crate) struct FromModule {
    pub name: String,
    pub run: u64,
    pub frame: Option<Message>,
}

/// How often in a row a module ends before it is ready until `status` says so as a
/// problem: once or twice can be a port of the last run still taken.
const ENDS: u32 = 3;

struct Slot {
    installed: Installed,
    child: Option<Child>,
    to: Option<UnboundedSender<Message>>,
    run: u64,
    hello: Option<Message>,
    state: Option<Message>,
    started: Instant,
    next_start: Instant,
    backoff: Duration,
    restarts: u32,
    /// Switched off by the user (`modules/off`): installed, never started.
    off: bool,
    /// Why its program could not be started the last time it was tried, until
    /// it starts: said in `status` as a problem, so an app does not show a module
    /// that never runs as one still starting.
    failed: Option<String>,
    /// How many times in a row it ended without having been ready: a module that
    /// ends as it starts is not one still starting.
    ended: u32,
}

impl Slot {
    fn new(installed: Installed, off: bool) -> Self {
        let now = Instant::now();
        let backoff = Duration::from_secs(1);
        Self {
            installed,
            child: None,
            to: None,
            run: 0,
            hello: None,
            state: None,
            started: now,
            next_start: now,
            backoff,
            restarts: 0,
            off,
            failed: None,
            ended: 0,
        }
    }
}

/// The modules of a running node.
pub(crate) struct Modules {
    reg: Registry,
    home: PathBuf,
    /// Settings lines each module gets in its Setup, by module.
    settings: Vec<(String, String)>,
    /// Where a transport module forwards the onion service (the node's own port).
    forward: Option<u16>,
    /// The port of the proxy (`crate::proxy`) every module that reaches outside
    /// goes through: under the VPN lock, and in a node held back because its Tor
    /// is off, where it refuses everything.
    proxy: Option<u16>,
    slots: BTreeMap<String, Slot>,
    tx: UnboundedSender<Input>,
    runs: u64,
    /// The connections the module `mail` carries letters over (`crate::carry`).
    pub carry: crate::carry::Carry,
}

impl Modules {
    /// Starts every installed module.
    pub(crate) async fn start(home: PathBuf, settings: Vec<(String, String)>, forward: Option<u16>, proxy: Option<u16>, tx: UnboundedSender<Input>) -> Self {
        let reg = Registry::of_home(&home);
        let carry = crate::carry::Carry::new(&reg.data(crate::carry::MODULE));
        let mut m = Self { reg, home, settings: settings.clone(), forward, proxy, slots: BTreeMap::new(), tx, runs: 0, carry };
        m.reload(settings).await;
        m
    }

    /// The settings lines of module `name`.
    fn settings_of<'a>(all: &'a [(String, String)], name: &str) -> Vec<&'a (String, String)> {
        let prefix = format!("mod.{name}.");
        all.iter().filter(|(k, _)| k.starts_with(&prefix)).collect()
    }

    /// Reads the installed list, the switched-off list and the settings again:
    /// starts new modules and those switched on, restarts replaced ones and those
    /// whose settings changed, stops removed ones and those switched off.
    pub(crate) async fn reload(&mut self, settings: Vec<(String, String)>) {
        let installed = self.reg.modules().unwrap_or_default();
        let off = self.reg.off().unwrap_or_default();
        let old = core::mem::replace(&mut self.settings, settings);
        let changed: Vec<String> = self.slots.keys().filter(|n| Self::settings_of(&old, n) != Self::settings_of(&self.settings, n)).cloned().collect();
        let mut gone: Vec<Slot> = Vec::new();
        self.slots.retain(|n, s| {
            let keep = installed.iter().any(|i| &i.name == n);
            if !keep {
                gone.push(core::mem::replace(s, Slot::new(s.installed.clone(), true)));
            }
            keep
        });
        let now = Instant::now();
        let mut replaced: Vec<&mut Slot> = self
            .slots
            .values_mut()
            .filter(|s| {
                let name = &s.installed.name;
                changed.contains(name) || off.contains(name) != s.off || installed.iter().any(|i| &i.name == name && i.sha256 != s.installed.sha256)
            })
            .collect();
        for s in &mut replaced {
            (s.backoff, s.next_start, s.off, s.ended) = (Duration::from_secs(1), now, off.contains(&s.installed.name), 0);
        }
        replaced.extend(gone.iter_mut());
        stop_slots(&mut replaced).await;
        for i in installed {
            match self.slots.get_mut(&i.name) {
                Some(s) if s.installed.sha256 == i.sha256 => {}
                Some(s) => {
                    (s.installed, s.backoff, s.next_start) = (i, Duration::from_secs(1), now);
                }
                None => {
                    let switched_off = off.contains(&i.name);
                    self.slots.insert(i.name.clone(), Slot::new(i, switched_off));
                }
            }
        }
        self.tick();
    }

    /// Reaps ended modules, ends silent ones, starts what is due.
    pub(crate) fn tick(&mut self) {
        let now = Instant::now();
        let names: Vec<String> = self.slots.keys().cloned().collect();
        for name in names {
            let Some(s) = self.slots.get_mut(&name).filter(|s| !s.off) else { continue };
            let ended = s.child.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None)));
            let silent = s.child.is_some() && s.hello.is_none() && now.duration_since(s.started) > HELLO_WITHIN;
            if ended || silent {
                let ready = s.state.as_ref().and_then(|m| m.get("ready")) == Some("1");
                kill_slot(s);
                s.ended += 1;
                if now.duration_since(s.started) > MAX_BACKOFF {
                    s.backoff = Duration::from_secs(1);
                    s.ended = 0;
                }
                if ready {
                    s.ended = 0;
                }
                s.next_start = now + s.backoff;
                s.backoff = (s.backoff * 2).min(MAX_BACKOFF);
                s.restarts += 1;
            }
            if s.child.is_none() && now >= s.next_start {
                self.runs += 1;
                let run = self.runs;
                let spawned = self.spawn(&name, run);
                if let Err(e) = &spawned {
                    n333_modkit::outln!("{} module {name} cannot start: {e}", crate::node::unix_now());
                }
                if let Some(s) = self.slots.get_mut(&name) {
                    s.failed = spawned.err().map(|e| format!("cannot start: {e}"));
                    if s.failed.is_some() {
                        s.next_start = now + s.backoff;
                        s.backoff = (s.backoff * 2).min(MAX_BACKOFF);
                    }
                }
            }
        }
    }

    fn spawn(&mut self, name: &str, run: u64) -> io::Result<()> {
        let data = self.reg.data(name);
        fs::create_dir_all(&data)?;
        let log_path = self.reg.log(name);
        // Also while it runs (`crate::logs`).
        let _ = crate::logs::trim(&log_path, crate::logs::MODULE_MAX);
        let log = OpenOptions::new().create(true).append(true).open(&log_path)?;
        let mut cmd = Command::new(self.reg.program(name));
        cmd.current_dir(&data).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log);
        // As for a module's own command: which node, of which app, it runs beside.
        if let Some(nano) = n333_modkit::os::this_program() {
            cmd.env(n333_modkit::NANO, nano).env(n333_modkit::NANO_VERSION, env!("CARGO_PKG_VERSION"));
        }
        let mut child = n333_modkit::os::no_window(&mut cmd).spawn()?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(io::Error::other("no pipes to the module"));
        };
        let (to, mut rx) = n333_modkit::link::attach(output, input);
        let (tx, owned) = (self.tx.clone(), name.to_string());
        tokio::spawn(async move {
            loop {
                let frame = rx.recv().await;
                let end = frame.is_none();
                if tx.send(Input::Module(FromModule { name: owned.clone(), run, frame })).is_err() || end {
                    return;
                }
            }
        });
        if let Some(s) = self.slots.get_mut(name) {
            (s.child, s.to, s.run, s.hello, s.state, s.started) = (Some(child), Some(to), run, None, None, Instant::now());
        }
        Ok(())
    }

    /// The Setup of module `name`.
    fn setup(&self, name: &str) -> Message {
        let mut m = Message::new(SETUP)
            .with("home", &self.reg.data(name).display().to_string())
            .with("node-home", &self.home.display().to_string())
            .with("node-version", env!("CARGO_PKG_VERSION"));
        if let Some(p) = self.forward.filter(|_| n333_modkit::TRANSPORTS.contains(&name)) {
            m.push("forward", &format!("{} 127.0.0.1:{p}", crate::entry::ONION_PORT));
        }
        if let Some(p) = self.proxy {
            m.push(n333_modkit::VPN_PROXY, &format!("127.0.0.1:{p}"));
        }
        let prefix = format!("mod.{name}.");
        for (k, v) in &self.settings {
            if let Some(key) = k.strip_prefix(&prefix).filter(|k| frame::valid_key(k)) {
                m.push(key, v);
            }
        }
        m
    }

    /// A frame from a module. Returns the module's new state when it sent one.
    pub(crate) fn on_frame(&mut self, f: FromModule) -> Option<(String, Message)> {
        let current = self.slots.get(&f.name).is_some_and(|s| s.run == f.run);
        if !current {
            return None;
        }
        let Some(m) = f.frame else {
            // The socket closed: the module ended or is ending; the tick reaps it.
            if let Some(s) = self.slots.get_mut(&f.name) {
                s.to = None;
            }
            return Some((f.name, Message::new(STATE)));
        };
        match m.kind {
            HELLO => {
                let setup = self.setup(&f.name);
                if let Some(s) = self.slots.get_mut(&f.name) {
                    s.hello = Some(m);
                    if let Some(to) = &s.to {
                        let _ = to.send(setup);
                        let _ = to.send(Message::new(ASK));
                    }
                }
                None
            }
            STATE => {
                if let Some(s) = self.slots.get_mut(&f.name) {
                    if m.get("ready") == Some("1") {
                        s.ended = 0;
                    }
                    s.state = Some(m.clone());
                }
                Some((f.name, m))
            }
            _ => None,
        }
    }

    /// Whether module `name` runs and says it is ready.
    pub(crate) fn ready(&self, name: &str) -> bool {
        self.slots.get(name).is_some_and(|s| !s.off && s.child.is_some() && s.state.as_ref().is_some_and(|m| m.get("ready") == Some("1")))
    }

    /// The modules' lines for the local API's `status`.
    pub(crate) fn status_lines(&self) -> String {
        let mut out = String::new();
        for (name, s) in &self.slots {
            let st = s.state.as_ref();
            let phase = match (&s.child, &s.hello) {
                _ if s.off => "off",
                (None, _) => "waiting",
                (Some(_), None) => "starting",
                (Some(_), Some(_)) => "running",
            };
            let ready = st.and_then(|m| m.get("ready")).unwrap_or("0");
            let pid = s.child.as_ref().map_or(String::new(), |c| format!(" pid={}", c.id()));
            out.push_str(&format!("module {name} version={} state={phase} ready={ready} restarts={}{pid}\n", s.installed.version, s.restarts));
            for p in s.failed.iter().map(String::as_str).chain(st.into_iter().flat_map(|m| m.all("problem"))) {
                out.push_str(&format!("module-problem {name} {p}\n"));
            }
            let stays = s.child.is_some() && s.started.elapsed() > MAX_BACKOFF;
            if s.ended >= ENDS && !s.off && !stays {
                out.push_str(&format!("module-problem {name} ended {} times in a row before it was ready: its log says why\n", s.ended));
            }
            for p in st.into_iter().flat_map(|m| m.all("notice")) {
                out.push_str(&format!("module-notice {name} {p}\n"));
            }
            // The module's other values (a Tor module's address, the board the
            // ESP32 module found), for an app that shows them in its own words.
            for (k, v) in st.into_iter().flat_map(|m| &m.lines).filter(|(k, _)| !["ready", "problem", "notice"].contains(&k.as_str())) {
                out.push_str(&format!("module-value {name} {k} {v}\n"));
            }
        }
        out
    }

    /// Stops every module: Stop, two seconds, then kill.
    pub(crate) async fn stop_all(&mut self) {
        let mut all: Vec<&mut Slot> = self.slots.values_mut().collect();
        stop_slots(&mut all).await;
    }
}

/// Ends a module's process now (kill, then reap) and forgets its socket: for a
/// module that already ended or never said Hello.
fn kill_slot(s: &mut Slot) {
    s.to = None;
    if let Some(mut c) = s.child.take() {
        if matches!(c.try_wait(), Ok(None)) {
            let _ = c.kill();
        }
        let _ = c.wait();
    }
    (s.hello, s.state) = (None, None);
}

/// Ends a module's process the polite way: Stop, up to two seconds, then kill.
async fn stop_slots(slots: &mut [&mut Slot]) {
    for s in slots.iter_mut() {
        if let Some(to) = s.to.take() {
            let _ = to.send(Message::new(STOP));
        }
    }
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until && slots.iter_mut().any(|s| s.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)))) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for s in slots.iter_mut() {
        kill_slot(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unwrap_used, reason = "a test")]
    fn a_module_that_cannot_start_says_why() {
        let home = std::env::temp_dir().join(format!("n333-run-std-failed-{}", std::process::id()));
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let key = n333_modkit::SourceKey::of_seed(&n333_crypto::Seed::from_bytes([7; 32]));
        let installed = Installed { name: "arti".into(), version: "1".into(), sha256: [0; 32], key };
        let slots = BTreeMap::from([("arti".to_string(), Slot::new(installed, false))]);
        let mut m = Modules {
            reg: Registry::of_home(&home),
            home: home.clone(),
            settings: Vec::new(),
            forward: None,
            proxy: None,
            slots,
            tx,
            runs: 0,
            carry: crate::carry::Carry::new(&home),
        };
        m.tick();
        let lines = m.status_lines();
        assert!(lines.contains("module arti version=1 state=waiting"), "{lines}");
        assert!(lines.contains("module-problem arti cannot start: "), "no program, and the status says so: {lines}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(unix)]
    #[tokio::test]
    #[allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test")]
    async fn a_module_that_ends_as_it_starts_is_not_still_starting() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("n333-run-std-ends-{}", std::process::id()));
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let key = n333_modkit::SourceKey::of_seed(&n333_crypto::Seed::from_bytes([7; 32]));
        let installed = Installed { name: "arti".into(), version: "1".into(), sha256: [0; 32], key };
        let slots = BTreeMap::from([("arti".to_string(), Slot::new(installed, false))]);
        let mut m = Modules {
            reg: Registry::of_home(&home),
            home: home.clone(),
            settings: Vec::new(),
            forward: None,
            proxy: None,
            slots,
            tx,
            runs: 0,
            carry: crate::carry::Carry::new(&home),
        };
        let program = m.reg.program("arti");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut said = Vec::new();
        while m.slots["arti"].restarts < ENDS {
            m.slots.get_mut("arti").unwrap().next_start = Instant::now();
            m.tick();
            tokio::time::sleep(Duration::from_millis(20)).await;
            said.push((m.slots["arti"].restarts, m.status_lines().contains("module-problem arti ended")));
        }
        assert!(said.iter().all(|(n, told)| *told == (*n >= ENDS)), "after the third time, and not before: {said:?}");
        let ready = FromModule { name: "arti".into(), run: m.slots["arti"].run, frame: Some(Message::new(STATE).with("ready", "1")) };
        let _ = m.on_frame(ready);
        assert!(!m.status_lines().contains("module-problem"), "it is up, and nothing is wrong");
        let _ = std::fs::remove_dir_all(&home);
    }
}
