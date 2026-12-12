//! The module as the node runs it (no command): it looks for a board on the USB
//! ports, says what it found, and carries the connections of a board that was
//! set up ([`crate::bridge`]), so a board on the cable reaches the network
//! through this computer while the module is on. Switching the module off stops
//! all of it and frees the port, which is what writing firmware needs.
//!
//! What it found goes to the node as the state value `board` (one of `none`,
//! `silent PORT`, `new PORT BUILD`, `on PORT BUILD IDENTITY`), which the window
//! shows in its own words, and as an English notice for `333-nano status`.

use crate::bridge;
use crate::cable::Cable;
use n333_modkit::link::{Link, Order};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::watch;

/// How often the ports are looked at.
const LOOK: Duration = Duration::from_secs(3);
/// How long a board has to answer when it is found.
const ANSWER: Duration = Duration::from_secs(8);
/// How long before a board that did not answer is asked again (opening the port
/// again and again would keep a board with other firmware from its work).
const SILENT_AGAIN: Duration = Duration::from_secs(60);

/// What the module sees on the ports.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    /// No board.
    None,
    /// A board that does not answer as a 333 board (no firmware written yet).
    Silent(PathBuf),
    /// A 333 board with no identity yet (not set up).
    New(PathBuf, String),
    /// A set-up board, its connections carried by this computer.
    On(PathBuf, String, String),
}

impl Seen {
    /// The state value `board`.
    fn value(&self) -> String {
        match self {
            Self::None => "none".into(),
            Self::Silent(p) => format!("silent {}", p.display()),
            Self::New(p, b) => format!("new {} {b}", p.display()),
            Self::On(p, b, id) => format!("on {} {b} {id}", p.display()),
        }
    }

    /// The notice `333-nano status` shows.
    fn notice(&self) -> String {
        match self {
            Self::None => "no board on a USB port".into(),
            Self::Silent(p) => format!("the board at {} does not answer: write the firmware (333-nano esp32 flash)", p.display()),
            Self::New(p, b) => format!("the board at {} runs build {b} and has no identity yet: 333-nano esp32 setup", p.display()),
            Self::On(p, b, id) => format!("the board {id} at {} runs build {b}; its connections go through this computer", p.display()),
        }
    }
}

/// Looks at the ports until the process ends, sending each change to `tx`.
fn look(tx: &watch::Sender<Seen>, port: impl Fn() -> Option<PathBuf>) {
    let mut silent: Option<(PathBuf, std::time::Instant)> = None;
    loop {
        let found = port();
        let asked_lately = |p: &Path| silent.as_ref().is_some_and(|(s, at)| s == p && at.elapsed() < SILENT_AGAIN);
        let seen = match found {
            None => Seen::None,
            Some(p) if asked_lately(&p) => Seen::Silent(p),
            Some(p) => match Cable::open(&p).and_then(|mut c| c.hello_within(ANSWER).map(|h| (c, h))) {
                Err(_) => {
                    silent = Some((p.clone(), std::time::Instant::now()));
                    Seen::Silent(p)
                }
                Ok((_, (build, None))) => Seen::New(p, build),
                Ok((mut cable, (build, Some(id)))) => {
                    // The node runs modules in their folder in its home.
                    let home = std::env::current_dir().ok().and_then(|d| Some(d.parent()?.parent()?.to_path_buf()));
                    match home.and_then(|h| crate::cross::when_named(&mut cable, &h, &id)) {
                        Some(Ok(said)) => {
                            eprintln!("{} {said}", crate::setup::unix_now());
                            // It starts again under the switch; found again, it is carried.
                            let _ = cable.send(&n333_zero::cable::Line::Do("restart".into()));
                            std::thread::sleep(LOOK);
                            continue;
                        }
                        Some(Err(said)) => eprintln!("{} {said}", crate::setup::unix_now()),
                        None => {}
                    }
                    tx.send_replace(Seen::On(p, build, id));
                    // Until the cable fails: the board was taken out or restarted.
                    if let Err(e) = bridge::run(cable, Duration::ZERO) {
                        eprintln!("{} the bridge ended: {e}", crate::setup::unix_now());
                    }
                    continue;
                }
            },
        };
        tx.send_if_modified(|old| std::mem::replace(old, seen.clone()) != seen);
        std::thread::sleep(LOOK);
    }
}

/// The state lines for `seen`.
fn lines(seen: &Seen) -> [(&'static str, String); 3] {
    [("ready", "1".into()), ("board", seen.value()), ("notice", seen.notice())]
}

/// Runs as a module of the node until it says Stop.
///
/// # Errors
/// When the link to the node fails.
pub(crate) async fn run() -> io::Result<()> {
    let mut link = Link::from_stdio()?;
    let setup = link.hello("esp32", env!("CARGO_PKG_VERSION"), &["board"]).await?;
    crate::bridge::lock(setup.get(n333_modkit::VPN_PROXY).is_some());
    let (tx, mut rx) = watch::channel(Seen::None);
    std::thread::spawn(move || look(&tx, crate::found_port));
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
mod tests {
    use super::*;

    #[test]
    fn each_finding_has_a_value_and_a_notice() {
        let p = PathBuf::from("/dev/ttyACM0");
        assert_eq!(Seen::None.value(), "none");
        assert_eq!(Seen::Silent(p.clone()).value(), "silent /dev/ttyACM0");
        assert_eq!(Seen::New(p.clone(), "b7".into()).value(), "new /dev/ttyACM0 b7");
        let on = Seen::On(p, "b7".into(), "333id".into());
        assert_eq!(on.value(), "on /dev/ttyACM0 b7 333id");
        assert!(on.notice().contains("through this computer"));
    }

    #[test]
    fn no_port_is_no_board() {
        let (tx, rx) = watch::channel(Seen::Silent(PathBuf::from("x")));
        let t = std::thread::spawn(move || look(&tx, || None));
        let mut rx = rx;
        let rt = tokio::runtime::Builder::new_current_thread().build();
        let seen = rt.ok().and_then(|rt| rt.block_on(async { rx.changed().await.ok().map(|()| rx.borrow().clone()) }));
        assert_eq!(seen, Some(Seen::None));
        drop(t);
    }
}
