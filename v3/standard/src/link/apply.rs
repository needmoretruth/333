//! Applying the node's own values. The node reads them as it starts, so they are saved
//! and the node starts again; and since a value can keep it from starting (an address
//! that is not this computer's, a port another program has), it is looked at until it
//! answers. When it does not, the values from before go back, the node starts with those,
//! and what the user wrote stays in the window with the reason.
//!
//! Only the values themselves are written or taken back. How the node connects is not
//! one of them and stays as the file says, so nothing here takes a node away from Tor or
//! a VPN, whatever the window knew when the button was pressed.

use super::{ANSWER_WITHIN, Node, Worker, last_words};
use n333_run_std::Settings;
use std::time::{Duration, Instant};

/// How long a node that says nothing may take to answer before its values are held to be
/// what stops it: a slow computer with a long history is not.
const SILENT: Duration = Duration::from_secs(60);

/// How applying the values goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Applied {
    /// Nothing was applied since the window opened.
    #[default]
    Not,
    /// The node starts again with the new values.
    Going,
    /// It did not start with them: the ones from before go back.
    Back,
    /// It runs with them, since then.
    Done(Instant),
    /// It does not run with them.
    Refused(Box<Refused>),
}

impl Applied {
    /// Whether the values are being changed now.
    #[must_use]
    pub const fn going(&self) -> bool {
        matches!(self, Self::Going | Self::Back)
    }
}

/// Values the node did not start with.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    /// The settings and the lines of the address file that were tried.
    pub tried: (Settings, String),
    /// Which value it was, when that is known.
    pub fault: Option<Fault>,
    /// The node's last words.
    pub why: String,
    /// Whether the node runs with the values from before.
    pub runs: bool,
}

/// What is wrong with a value the node did not start with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The listen address is not one of this computer.
    Elsewhere,
    /// Another program listens on its port.
    Taken,
    /// Its port is one only an administrator opens.
    Low,
    /// The address file cannot be written.
    File,
}

/// The number the system gave the error in `why`: Rust writes it after the system's words.
fn code(why: &str) -> Option<i32> {
    let (_, rest) = why.rsplit_once("(os error ")?;
    rest.split_once(')')?.0.parse().ok()
}

/// The port of the listen address of `s`.
#[must_use]
pub fn port(s: &Settings) -> Option<u16> {
    s.listen.as_deref()?.rsplit_once(':')?.1.parse().ok()
}

impl Fault {
    /// The value of `s` that kept a node from starting whose last words are `why`. Linux,
    /// macOS and Windows number the same three errors each in its own way.
    #[must_use]
    pub fn of(why: &str, s: &Settings) -> Option<Self> {
        let port = port(s)?;
        match code(why)? {
            99 | 49 | 10049 => Some(Self::Elsewhere),
            98 | 48 | 10048 => Some(Self::Taken),
            13 | 10013 if port < 1024 => Some(Self::Low),
            // Windows says this too of a port one of its own parts holds.
            10013 => Some(Self::Taken),
            _ => None,
        }
    }
}

/// `file` with the values of the table taken from `values`; all else stays as `file` says.
pub(super) fn with_values(file: &Settings, values: &Settings) -> Settings {
    let v = values.clone();
    Settings {
        watch: v.watch,
        neighbours: v.neighbours,
        history: v.history,
        listen: v.listen,
        nearby: v.nearby,
        seeds: v.seeds,
        mainline_dht: v.mainline_dht,
        mainline: v.mainline,
        meets: v.meets,
        default_sources: v.default_sources,
        contacts: v.contacts,
        encrypt: v.encrypt,
        serve: v.serve,
        push: v.push,
        relay: v.relay,
        lookups: v.lookups,
        ..file.clone()
    }
}

/// The last words of a node that ended as it started, in what its log says since: the
/// nano's one sentence for it, which nothing of a running node begins with.
fn ended(log: &str) -> Option<String> {
    let last = log.lines().rev().map(str::trim).find(|l| !l.is_empty())?;
    last.contains("Could not use ").then(|| last.to_string())
}

impl Worker {
    /// Notes where the log ends, so what is read of it later is of the node to come.
    pub(super) fn mark(&mut self) {
        self.log_from = std::fs::metadata(self.home.log()).map_or(0, |m| m.len());
    }

    /// The last words of the node that was started, when it ended: a service manager
    /// tries it again and again without a word to whoever asked.
    pub(super) fn ended(&self) -> Option<String> {
        let log = std::fs::read(self.home.log()).ok()?;
        // Emptied since: all of it is new.
        let from = usize::try_from(self.log_from).ok().filter(|f| *f <= log.len()).unwrap_or(0);
        ended(&String::from_utf8_lossy(log.get(from..)?))
    }

    /// Waits until the node that was started answers; its last words when it ended.
    pub(super) fn came_up(&mut self) -> Result<(), String> {
        let until = Instant::now() + SILENT;
        loop {
            let coming = self.started.is_some();
            self.refresh();
            match self.peek(|s| s.node.clone()) {
                Node::Running => return Ok(()),
                Node::Stopped => return Err(String::new()),
                // Not a word from it yet: it may only be slow.
                Node::Failed(_) if coming && self.ended().is_none() && Instant::now() < until => self.started = Some(Instant::now()),
                Node::Failed(why) => return Err(why),
                _ => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    }

    /// Saves the values and starts the node with them; the ones from before when it does
    /// not run with those.
    pub(super) fn apply(&mut self, values: &Settings, lines: &str) {
        self.with(|s| (s.applied, s.problem) = (Applied::Going, None));
        let done = self.try_values(values, lines);
        self.with(|s| {
            s.applied = match done {
                Ok(()) => Applied::Done(Instant::now()),
                Err((fault, why, runs)) => Applied::Refused(Box::new(Refused { tried: (values.clone(), lines.to_string()), fault, why, runs })),
            }
        });
    }

    fn try_values(&mut self, values: &Settings, lines: &str) -> Result<(), (Option<Fault>, String, bool)> {
        let runs = self.peek(|s| s.node == Node::Running);
        // Settings that cannot be read are not written over: what the window shows then
        // are not the user's.
        let path = self.home.dir.join("settings");
        let before = self.home.settings().map_err(|e| (None, format!("{}: {e}", path.display()), runs))?;
        // Before the node stops: a file that cannot be written costs it nothing.
        let kept = write_lines(&before, values, lines).map_err(|why| (Some(Fault::File), why, runs))?;
        self.stop();
        let mut done = self.home.save_settings(&with_values(&before, values)).map_err(|e| e.to_string());
        if done.is_ok() {
            self.start();
            done = self.came_up();
        }
        let Err(why) = done else { return Ok(()) };
        let fault = Fault::of(&why, values);
        self.with(|s| s.applied = Applied::Back);
        if let Some((path, was)) = kept {
            let _ = was.map_or_else(|| std::fs::remove_file(&path), |was| std::fs::write(&path, was));
        }
        Err((fault, why, self.give_back(&before)))
    }

    /// Gives the settings file the values of `before` again and starts the node with
    /// them; whether it runs.
    pub(super) fn give_back(&mut self, before: &Settings) -> bool {
        let file = self.home.settings().unwrap_or_else(|_| before.clone());
        if let Err(e) = self.home.save_settings(&with_values(&file, before)) {
            self.with(|s| s.problem = Some(e.to_string()));
            return false;
        }
        self.start();
        self.came_up().is_ok()
    }

    /// After an order that may have stopped a node that ran: it is on its way up until it
    /// answers, or ended, and never "starting again" for good.
    pub(super) fn on_its_way(&mut self) {
        let coming = self.with(|s| {
            if s.node == Node::Restarting {
                s.node = Node::Starting;
            }
            matches!(s.node, Node::Running | Node::Starting)
        });
        if coming && self.started.is_none() {
            self.started = Some(Instant::now());
        }
    }

    /// Whether the start of the node is over, now that it `answers` or does not: its last
    /// words when it ended, which it says at once, or did not answer in its time.
    pub(super) fn over(&mut self, answers: bool) -> Option<String> {
        let started = self.started?;
        let words = if answers {
            None
        } else {
            let late = || last_words(&std::fs::read_to_string(self.home.log()).unwrap_or_default());
            let words = self.ended().or_else(|| (started.elapsed() >= ANSWER_WITHIN).then(late));
            Some(words?)
        };
        self.started = None;
        words
    }
}

/// A file as it was: where it is, and what it said, `None` when it was not there.
type Kept = Option<(String, Option<Vec<u8>>)>;

/// Writes `lines` to the address file `values` name, and says what was there. Another
/// file that is there already keeps its own lines, unless the user changed those in the
/// window too.
fn write_lines(before: &Settings, values: &Settings, lines: &str) -> Result<Kept, String> {
    let Some(path) = &values.contacts else { return Ok(None) };
    let read = |p: &String| std::fs::read(p).ok();
    let (was, old) = (read(path), before.contacts.as_ref().and_then(read).unwrap_or_default());
    let same = |text: &[u8]| String::from_utf8_lossy(text).lines().map(str::trim).filter(|l| !l.is_empty()).eq(lines.lines());
    if before.contacts.as_ref() != Some(path) && was.is_some() && same(&old) {
        return Ok(None);
    }
    std::fs::write(path, lines).map_err(|e| format!("{path}: {e}"))?;
    Ok(Some((path.clone(), was)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    fn listening(at: &str) -> Settings {
        Settings { listen: Some(at.into()), ..Settings::default() }
    }

    #[test]
    fn what_kept_the_node_from_starting_is_read_on_each_system() {
        let of = |n: i32, at: &str| Fault::of(&format!("Could not use /h/node: Some words of the system. (os error {n})"), &listening(at));
        for n in [99, 49, 10049] {
            assert_eq!(of(n, "8.8.8.8:3333"), Some(Fault::Elsewhere));
        }
        for n in [98, 48, 10048] {
            assert_eq!(of(n, "10.0.0.2:3333"), Some(Fault::Taken));
        }
        assert_eq!((of(13, "10.0.0.2:80"), of(10013, "10.0.0.2:80")), (Some(Fault::Low), Some(Fault::Low)));
        assert_eq!(of(13, "10.0.0.2:3333"), None, "a file it may not read is not the port's fault");
        assert_eq!(Fault::of("Could not use /h/node: gone (os error 99)", &Settings::default()), None, "without an address none is at fault");
        assert_eq!(Fault::of("thread panicked", &listening("8.8.8.8:3333")), None);
    }

    #[test]
    fn a_node_that_ended_is_known_by_its_last_line() {
        assert_eq!(
            ended("333-nano 0.333.8\nCould not use /h: Address already in use (os error 98)\n\n").as_deref(),
            Some("Could not use /h: Address already in use (os error 98)")
        );
        assert_eq!(ended("Could not use /h: x\nlistening on 10.0.0.2:3333\n"), None);
        assert_eq!(ended(""), None);
    }

    #[test]
    fn applying_values_never_changes_how_the_node_connects() {
        let locked = Settings {
            vpn: n333_run_std::vpn::Choice::parse("wg0 10.2.0.2"),
            modules: vec![("bridge".into(), "x".into())],
            message: "TRUTH".into(),
            ..Settings::default()
        };
        // The window's copy is from before the VPN was chosen.
        let values = Settings { watch: 500, ..listening("10.0.0.2:3333") };
        let s = with_values(&locked, &values);
        assert_eq!((s.watch, s.listen.as_deref()), (500, Some("10.0.0.2:3333")));
        assert_eq!((&s.vpn, &s.modules, &s.message), (&locked.vpn, &locked.modules, &locked.message));
        assert_eq!(with_values(&s, &locked), locked, "and back");
    }

    #[test]
    fn another_address_file_keeps_its_own_lines() {
        let dir = std::env::temp_dir().join(format!("n333-apply-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (one, two) = (dir.join("one").display().to_string(), dir.join("two").display().to_string());
        std::fs::write(&one, "10.0.0.1:3333\n").unwrap();
        std::fs::write(&two, "10.0.0.2:3333\n").unwrap();
        let named = |p: &String| Settings { contacts: Some(p.clone()), ..Settings::default() };
        assert_eq!(write_lines(&named(&one), &named(&two), "10.0.0.1:3333\n"), Ok(None));
        assert_eq!(std::fs::read_to_string(&two).unwrap(), "10.0.0.2:3333\n");
        let kept = write_lines(&named(&one), &named(&one), "10.0.0.9:3333\n").unwrap();
        assert_eq!(kept, Some((one.clone(), Some(b"10.0.0.1:3333\n".to_vec()))));
        assert!(write_lines(&named(&one), &named(&dir.join("no/where").display().to_string()), "").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
