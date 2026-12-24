//! Runs one program of a plugin, shut in: it hears and says one JSON object a line
//! (`n333_plugin::talk`) through this process, which does for it what its user
//! allowed (the internet the way the node goes, its own folder) and hands the rest
//! to the window. The program itself reaches nothing: neither engine gives it a
//! file, a connection, a clock it was not told of or another program.

use crate::net;
use n333_plugin::manifest::Allow;
use n333_plugin::talk::{self, Hear, Say};
use n333_plugin::{limits, manifest};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// The longest a program may take over one event before it is ended.
const LONGEST: Duration = Duration::from_secs(5);
/// Lines a program may say in answer to one event.
const LINES: usize = 1000;
/// What it asks the internet for at once.
pub(crate) const ASKED: usize = 6;

/// What a program said and has not been carried out yet.
#[derive(Clone, Debug, Default)]
pub(crate) struct Said {
    lines: Rc<RefCell<Vec<String>>>,
}

impl Said {
    /// Takes one line of the program.
    pub(crate) fn put(&self, line: String) -> Result<(), String> {
        let mut l = self.lines.borrow_mut();
        if l.len() >= LINES {
            return Err(format!("more than {LINES} lines in answer to one event"));
        }
        if line.len() > limits::MESSAGE {
            return Err(format!("a line of more than {} MB", limits::MESSAGE >> 20));
        }
        l.push(line);
        Ok(())
    }

    pub(crate) fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.lines.borrow_mut())
    }
}

/// A program shut in.
pub(crate) trait Guest {
    /// Gives it one event, as JSON.
    fn hear(&mut self, event: &str) -> Result<(), String>;
}

/// Loads the program `file` of the plugin in `dir`, with at most `memory` MB.
pub(crate) fn load(dir: &Path, file: &str, memory: u32, said: Said) -> Result<Box<dyn Guest>, String> {
    let path = dir.join(file);
    if file.ends_with(".rhai") {
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        return Ok(Box::new(crate::script::Script::new(&text, said)?));
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    Ok(Box::new(crate::wasm::Wasm::new(&bytes, memory, said)?))
}

/// Whether the program `file` can run at all.
pub(crate) fn check(dir: &Path, file: &str, memory: u32) -> Result<(), String> {
    load(dir, file, memory, Said::default()).map(drop)
}

/// Asks the system to give this process no more than `mb` of memory beside what it
/// starts with: the last wall, past the limits of the engines.
pub(crate) fn hold_memory(mb: u64) {
    #[cfg(unix)]
    {
        use rustix::process::{Resource, Rlimit, setrlimit};
        let most = Some((mb + 384) << 20);
        let _ = setrlimit(Resource::Data, Rlimit { current: most, maximum: most });
        let _ = setrlimit(Resource::Core, Rlimit { current: Some(0), maximum: Some(0) });
    }
    #[cfg(not(unix))]
    let _ = mb;
}

/// What the window says of the program it wants run.
#[derive(Debug, Default)]
struct Asked {
    home: PathBuf,
    dir: PathBuf,
    data: PathBuf,
    file: String,
    memory: u32,
    folder: u32,
    allow: BTreeSet<Allow>,
}

fn asked(words: &[&str]) -> Option<Asked> {
    let mut a = Asked { memory: limits::MEMORY, folder: limits::FOLDER, ..Asked::default() };
    let mut it = words.iter();
    while let Some(w) = it.next() {
        let v = *it.next()?;
        match *w {
            "--home" => a.home = v.into(),
            "--dir" => a.dir = v.into(),
            "--data" => a.data = v.into(),
            "--file" => a.file = v.into(),
            "--memory" => a.memory = v.parse().ok()?,
            "--folder" => a.folder = v.parse().ok()?,
            "--allow" => drop(a.allow.insert(Allow::parse(v))),
            _ => return None,
        }
    }
    manifest::is_inside(&a.file).then_some(a)
}

/// Something that happened for the program.
pub(crate) enum Event {
    /// The window said this line.
    Line(String),
    /// The internet answered, or not.
    Net(Hear),
    /// The window is gone.
    End,
}

/// The program as it runs.
struct Host {
    asked: Asked,
    said: Said,
    guest: Box<dyn Guest>,
    events: Sender<Event>,
    /// How often it hears `tick`, and when next.
    tick: Option<(Duration, Instant)>,
    /// Requests that have not come back.
    waiting: usize,
    /// When it began the event it is at, in milliseconds since `start`, 0 for none.
    busy: Arc<AtomicU64>,
    start: Instant,
}

/// `333-plugin run`.
pub(crate) fn run(words: &[&str]) -> ExitCode {
    let Some(asked) = asked(words) else {
        n333_modkit::errln!("333-plugin run: bad arguments");
        return ExitCode::from(2);
    };
    hold_memory(u64::from(asked.memory));
    let said = Said::default();
    let guest = match load(&asked.dir, &asked.file, asked.memory, said.clone()) {
        Ok(g) => g,
        Err(e) => return end(&format!("{}: {e}", asked.file)),
    };
    let (events, rx) = channel();
    let lines = events.clone();
    std::thread::spawn(move || read_window(&lines));
    let mut h = Host { asked, said, guest, events, tick: None, waiting: 0, busy: Arc::default(), start: Instant::now() };
    watch(h.busy.clone(), h.start);
    match h.go(&rx) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => end(&e),
    }
}

/// Says why the program ended, on the error output, where the window reads it.
fn end(why: &str) -> ExitCode {
    n333_modkit::errln!("{}", why.trim());
    ExitCode::FAILURE
}

fn read_window(to: &Sender<Event>) {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if to.send(Event::Line(line)).is_err() {
            return;
        }
    }
    let _ = to.send(Event::End);
}

/// Ends this process when the program is at one event for too long: the engines
/// count its work, and this counts the time whatever they do.
fn watch(busy: Arc<AtomicU64>, start: Instant) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let since = busy.load(Ordering::Relaxed);
            let now = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            if since > 0 && now.saturating_sub(since) > u64::try_from(LONGEST.as_millis()).unwrap_or(u64::MAX) {
                n333_modkit::errln!("it took more than {} s over one event", LONGEST.as_secs());
                std::process::exit(3);
            }
        }
    });
}

impl Host {
    fn go(&mut self, rx: &Receiver<Event>) -> Result<(), String> {
        loop {
            let until = self.tick.map(|(_, at)| at.saturating_duration_since(Instant::now()));
            let got = match until {
                Some(d) => rx.recv_timeout(d),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match got {
                Ok(Event::Line(l)) => self.give(&l)?,
                Ok(Event::Net(h)) => {
                    self.waiting = self.waiting.saturating_sub(1);
                    self.tell(&h)?;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if let Some((every, at)) = &mut self.tick {
                        *at = Instant::now() + *every;
                    }
                    self.tell(&Hear::Tick { now: now() })?;
                }
                Ok(Event::End) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }

    fn tell(&mut self, what: &Hear) -> Result<(), String> {
        let line = talk::line(what)?;
        self.give(line.trim_end())
    }

    /// Gives the program one event, then does what it said.
    fn give(&mut self, line: &str) -> Result<(), String> {
        let from = Instant::now();
        self.busy.store(u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX).max(1), Ordering::Relaxed);
        let done = self.guest.hear(line);
        self.busy.store(0, Ordering::Relaxed);
        let took = from.elapsed();
        for l in self.said.take() {
            self.carry_out(&l)?;
        }
        done?;
        // Never more than half of one core, however often it asks to be told the time.
        if took > Duration::from_millis(4) {
            std::thread::sleep(took);
        }
        Ok(())
    }

    fn refuse(&mut self, what: &str, why: impl Into<String>) {
        let _ = self.events.send(Event::Line(talk::line(&Hear::Refused { what: what.into(), why: why.into() }).unwrap_or_default().trim_end().to_string()));
    }

    fn carry_out(&mut self, line: &str) -> Result<(), String> {
        let say: Say = match talk::read(line) {
            Ok(s) => s,
            Err(e) => {
                let short: String = line.chars().take(200).collect();
                return to_window(&Say::Log { text: format!("not understood: {e}: {short}") });
            }
        };
        match say {
            Say::Tick { every } => {
                let every = Duration::from_millis(u64::from(every.max(16)));
                self.tick = (!matches!(say, Say::Tick { every: 0 })).then(|| (every, Instant::now() + every));
            }
            Say::Fetch { id, url, body, kind, headers } => {
                if self.waiting >= ASKED {
                    let _ = self.events.send(Event::Net(Hear::Fetched { id, status: 0, text: String::new(), error: "too many at once".into() }));
                    self.waiting += 1;
                    return Ok(());
                }
                self.waiting += 1;
                let ask = net::Ask { id, url, body, kind, headers, home: self.asked.home.clone(), allow: self.asked.allow.clone() };
                let to = self.events.clone();
                std::thread::spawn(move || drop(to.send(Event::Net(net::fetch(ask)))));
            }
            Say::Read { name } => {
                let text = self.file(&name).and_then(|p| std::fs::read_to_string(p).ok());
                let _ = self.events.send(Event::Line(talk::line(&Hear::File { name, text })?.trim_end().to_string()));
            }
            Say::Write { name, text } => {
                if let Err(e) = self.keep(&name, &text) {
                    self.refuse("write", e);
                }
            }
            other => match allowed(&other, &self.asked.allow) {
                Ok(()) => to_window(&other)?,
                Err(why) => self.refuse(why.0, why.1),
            },
        }
        Ok(())
    }

    /// The file `name` of the program's folder: a plain name, so nothing outside it.
    fn file(&self, name: &str) -> Option<PathBuf> {
        (manifest::is_inside(name) && !name.contains('/')).then(|| self.asked.data.join(name))
    }

    fn keep(&self, name: &str, text: &str) -> Result<(), String> {
        let to = self.file(name).ok_or_else(|| format!("`{name}` is not a plain file name"))?;
        std::fs::create_dir_all(&self.asked.data).map_err(|e| e.to_string())?;
        let mut held = 0;
        for e in std::fs::read_dir(&self.asked.data).map_err(|e| e.to_string())?.flatten() {
            if e.path() != to {
                held += e.metadata().map_or(0, |m| m.len());
            }
        }
        let size = u64::try_from(text.len()).unwrap_or(u64::MAX);
        if held.saturating_add(size) > u64::from(self.asked.folder) << 20 {
            return Err(format!("its folder holds at most {} MB", self.asked.folder));
        }
        n333_modkit::installed::replace(&to, text.as_bytes()).map_err(|e| e.to_string())
    }
}

/// Whether what a program says to the window is within what its user allowed.
pub(crate) fn allowed(say: &Say, allow: &BTreeSet<Allow>) -> Result<(), (&'static str, &'static str)> {
    match say {
        Say::Set { .. } if !allow.contains(&Allow::Settings) => Err(("set", "`settings` is not in its `allow`")),
        Say::Notice { .. } if !allow.contains(&Allow::Notice) => Err(("notice", "`notice` is not in its `allow`")),
        Say::NewCircuits if !allow.contains(&Allow::Circuits) => Err(("new-circuits", "`circuits` is not in its `allow`")),
        _ => Ok(()),
    }
}

fn to_window(say: &Say) -> Result<(), String> {
    let line = talk::line(say)?;
    let mut out = std::io::stdout().lock();
    out.write_all(line.as_bytes()).and_then(|()| out.flush()).map_err(|_| "the window is gone".to_string())
}

/// Seconds since 1970.
pub(crate) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
