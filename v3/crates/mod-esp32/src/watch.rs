//! The module as the node runs it (no command): it looks for a board on the USB
//! ports, says what it found, and carries the connections of a board that was
//! set up ([`crate::bridge`]), so a board on the cable reaches the network
//! through this computer while the module is on. A command that works on the
//! board (`333-nano esp32 flash`) takes the port from it and gives it back
//! ([`crate::claim`]), so the module stays on meanwhile and says what is done.
//!
//! What it sees goes to the node as the state value `board`, which the window
//! shows in its own words, and as an English notice for `333-nano status`. The
//! values: `looking`, `none`, `asking PORT`, `denied PORT`, `taken PORT`,
//! `silent PORT`, `new PORT BUILD PARTS`, `on PORT BUILD IDENTITY PARTS` (PARTS:
//! `?` until the board said it, else [`crate::parts::Parts::word`]), and `busy
//! WORK PERCENT` (`-` when the work has no measure). A board of ours also says what
//! memory and storage it uses, in the value `board-holds` ([`crate::parts::holds`]).

use crate::cable::{Cable, Stop, Trouble};
use crate::{bridge, claim};
use n333_modkit::link::{Link, Order};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// How often the ports are looked at, and a command's progress.
const LOOK: Duration = Duration::from_millis(250);
/// How long before a board that did not answer is asked again. It is asked
/// only, not started again: a board with other firmware keeps to its work.
const SILENT_AGAIN: Duration = Duration::from_secs(5);

/// What the module sees on the ports.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    /// It has not looked yet.
    Looking,
    /// No board.
    None,
    /// One was plugged in and is asked who it is.
    Asking(PathBuf),
    /// One it cannot speak to, and why.
    Trouble(PathBuf, Trouble),
    /// A 333 board with no identity yet (not set up).
    New(PathBuf, String, String, String),
    /// A set-up board, its connections carried by this computer.
    On(PathBuf, String, String, String, String),
    /// A command works on the board: which, and how far.
    Busy(String),
}

impl Seen {
    /// The state value `board`.
    fn value(&self) -> String {
        match self {
            Self::Looking => "looking".into(),
            Self::None | Self::Trouble(_, Trouble::Gone) => "none".into(),
            Self::Asking(p) => format!("asking {}", p.display()),
            Self::Trouble(p, Trouble::Denied) => format!("denied {}", p.display()),
            Self::Trouble(p, Trouble::Taken) => format!("taken {}", p.display()),
            Self::Trouble(p, Trouble::Silent) => format!("silent {}", p.display()),
            Self::New(p, b, has, _) => format!("new {} {b} {has}", p.display()),
            Self::On(p, b, id, has, _) => format!("on {} {b} {id} {has}", p.display()),
            Self::Busy(work) => format!("busy {work}"),
        }
    }

    /// The state value `board-holds`.
    fn holds(&self) -> &str {
        match self {
            Self::New(.., holds) | Self::On(.., holds) => holds,
            _ => "-",
        }
    }

    /// The notice `333-nano status` shows.
    fn notice(&self) -> String {
        match self {
            Self::Looking => "looking for a board".into(),
            Self::None | Self::Trouble(_, Trouble::Gone) => "no board on a USB port".into(),
            Self::Asking(p) => format!("a board at {}: asking who it is", p.display()),
            Self::Trouble(p, Trouble::Silent) => format!("the board at {} does not answer: write the firmware (333-nano esp32 flash)", p.display()),
            Self::Trouble(p, t) => t.say(p),
            Self::New(p, b, ..) => format!("the board at {} runs build {b} and has no name yet: 333-nano esp32 setup", p.display()),
            Self::On(p, b, id, ..) => format!("the board {id} at {} runs build {b}; its connections go through this computer", p.display()),
            Self::Busy(work) => format!("a command works on the board: {}", work.trim_end_matches(" -")),
        }
    }
}

/// Looks at the ports until the process ends, sending each change to `tx`.
/// `dir` is the module's folder.
fn look(tx: &watch::Sender<Seen>, dir: &Path, port: impl Fn() -> Option<PathBuf>) {
    let say = |seen: Seen| {
        let _ = tx.send_if_modified(|old| std::mem::replace(old, seen.clone()) != seen);
    };
    // The board that did not answer, and when it was asked last: it was
    // started again once, which is enough for as long as it stays plugged in.
    let mut silent: Option<(PathBuf, Instant)> = None;
    loop {
        std::thread::sleep(if *tx.borrow() == Seen::Looking { Duration::ZERO } else { LOOK });
        if let Some(work) = claim::job(dir) {
            // What it does to the board may make it answer.
            silent = None;
            say(Seen::Busy(work));
            continue;
        }
        let Some(p) = port() else {
            silent = None;
            say(Seen::None);
            continue;
        };
        let asked = silent.as_ref().filter(|(s, _)| *s == p).map(|(_, at)| at.elapsed());
        let again = asked.is_some();
        if asked.is_some_and(|t| t < SILENT_AGAIN) {
            continue;
        }
        let Some(_held) = claim::hold(dir) else { continue };
        if !again && !matches!(&*tx.borrow(), Seen::Trouble(q, _) if *q == p) {
            say(Seen::Asking(p.clone()));
        }
        match Cable::find(&p, crate::cable::FOUND, !again, &|| wanted(dir)) {
            Err(Trouble::Gone) => {}
            Err(t) => {
                silent = (t == Trouble::Silent).then(|| (p.clone(), Instant::now()));
                say(Seen::Trouble(p, t));
            }
            Ok((cable, build, None)) => {
                silent = None;
                let new = |has: String, holds: String| Seen::New(p.clone(), build.clone(), has, holds);
                say(new("?".into(), "-".into()));
                carry(cable, dir, &|has, holds| say(new(has, holds)));
            }
            Ok((mut cable, build, Some(id))) => {
                silent = None;
                if crossed(&mut cable, dir, &id) {
                    continue;
                }
                let on = |has: String, holds: String| Seen::On(p.clone(), build.clone(), id.clone(), has, holds);
                say(on("?".into(), "-".into()));
                carry(cable, dir, &|has, holds| say(on(has, holds)));
            }
        }
    }
}

/// Whether a command wants the board: the port is let go as soon as one does.
fn wanted(dir: &Path) -> Stop {
    let dir = dir.to_path_buf();
    Box::new(move || claim::job(&dir).is_some())
}

/// Puts in the crossings of board `id` when the node names a switch and it has
/// none yet; true when it did, for the board starts again under the switch and
/// is carried once it is found again.
fn crossed(cable: &mut Cable, dir: &Path, id: &str) -> bool {
    // The node runs modules in their folder in its home.
    let home = dir.parent().and_then(Path::parent);
    match home.and_then(|h| crate::cross::when_named(cable, h, id)) {
        Some(Ok(said)) => {
            n333_modkit::errln!("{} {said}", crate::setup::unix_now());
            let _ = cable.send(&n333_zero::cable::Line::Do("restart".into()));
            std::thread::sleep(Duration::from_secs(2));
            true
        }
        Some(Err(said)) => {
            n333_modkit::errln!("{} {said}", crate::setup::unix_now());
            false
        }
        None => false,
    }
}

/// Carries the board's connections until the cable fails: the board was taken
/// out, restarted or hangs, or a command wants it. Tells `say` its parts.
fn carry(cable: Cable, dir: &Path, say: &dyn Fn(String, String)) {
    let has = |status: &[(String, String)]| {
        let parts = crate::parts::Parts::said(status);
        if let Err(e) = parts.keep(dir) {
            n333_modkit::errln!("{} {e}", crate::setup::unix_now());
        }
        say(parts.word(), crate::parts::holds(status));
    };
    if let Err(e) = bridge::run(cable, Duration::ZERO, &has) {
        n333_modkit::errln!("{} the bridge ended: {e}", crate::setup::unix_now());
    }
}

/// The state lines for `seen`.
fn lines(seen: &Seen) -> [(&'static str, String); 4] {
    [("ready", "1".into()), ("board", seen.value()), ("board-holds", seen.holds().into()), ("notice", seen.notice())]
}

/// Runs as a module of the node until it says Stop.
///
/// # Errors
/// When the link to the node fails.
pub(crate) async fn run() -> io::Result<()> {
    let mut link = Link::from_stdio()?;
    let setup = link.hello("esp32", env!("CARGO_PKG_VERSION"), &["board"]).await?;
    crate::bridge::lock(setup.get(n333_modkit::VPN_PROXY).is_some());
    let (tx, mut rx) = watch::channel(Seen::Looking);
    let dir = std::env::current_dir()?;
    std::thread::spawn(move || look(&tx, &dir, n333_modkit::ports::found));
    let mut seen = rx.borrow_and_update().clone();
    loop {
        let shown = lines(&seen);
        let refs: Vec<(&str, &str)> = shown.iter().map(|(k, v)| (*k, v.as_str())).collect();
        link.state(&refs).await?;
        tokio::select! {
            order = link.order() => if matches!(order, Order::Stop) { return Ok(()) },
            changed = rx.changed() => {
                if changed.is_err() {
                    return Ok(());
                }
                seen = rx.borrow_and_update().clone();
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn each_finding_has_a_value_and_a_notice() {
        let p = PathBuf::from("/dev/ttyACM0");
        assert_eq!(Seen::None.value(), "none");
        assert_eq!(Seen::Trouble(p.clone(), Trouble::Silent).value(), "silent /dev/ttyACM0");
        assert_eq!(Seen::Trouble(p.clone(), Trouble::Denied).value(), "denied /dev/ttyACM0");
        assert_eq!(Seen::New(p.clone(), "b7".into(), "-".into(), "-".into()).value(), "new /dev/ttyACM0 b7 -");
        assert_eq!(Seen::Busy("flash 40".into()).value(), "busy flash 40");
        let on = Seen::On(p, "b7".into(), "333id".into(), "screen,ko".into(), "free=9".into());
        assert_eq!(on.value(), "on /dev/ttyACM0 b7 333id screen,ko");
        assert_eq!((on.holds(), Seen::None.holds()), ("free=9", "-"));
        assert!(on.notice().contains("through this computer"));
    }

    /// The next thing it says.
    fn next(rt: &tokio::runtime::Runtime, rx: &mut watch::Receiver<Seen>) -> Seen {
        rt.block_on(async { rx.changed().await.unwrap() });
        rx.borrow_and_update().clone()
    }

    #[test]
    fn no_port_is_no_board_and_a_command_shows_while_it_works() {
        let dir = std::env::temp_dir().join(format!("n333-esp32-watch-{}", std::process::id()));
        let (tx, mut rx) = watch::channel(Seen::Looking);
        let d = dir.clone();
        std::thread::spawn(move || look(&tx, &d, || None));
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        assert_eq!(next(&rt, &mut rx), Seen::None);
        let c = claim::Claim::take(&dir, "flash").unwrap();
        c.percent(12);
        while next(&rt, &mut rx) != Seen::Busy("flash 12".into()) {}
        drop(c);
        assert_eq!(next(&rt, &mut rx), Seen::None);
    }
}
