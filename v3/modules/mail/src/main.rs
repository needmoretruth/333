//! `333-mod-mail`: letters between 333 names (spec/messages.md). The node starts
//! it beside itself; it keeps the user's own letters, and carries everybody's,
//! locked, so that one arrives though its writer or its reader is off.
//!
//! Started by its node it takes a few settings (`333-nano module set mail ...`);
//! run as `333-nano mail ...` it is a command that asks the running one.

#![forbid(unsafe_code)]

mod api;
mod cmd;
mod core;
mod hand;
mod kept;
mod own;
mod peers;
mod purse;
mod send;
mod settings;
mod store;
mod talk;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
mod view;

use crate::core::App;
use n333_modkit::Link;
use n333_modkit::link::Order;
use n333_modkit::os::control_path;
use n333_run_std::carry::{MODULE, inbox};
use n333_run_std::control;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};

/// Seconds something just made is held back from others, more or less.
const WAIT: u64 = 60;

/// How often the module looks at its node, which is little work for it while it
/// knows few others and more for one that knows thousands, and at its own keys.
const LOOK: Duration = Duration::from_secs(1);
const LOOK_NODE: u64 = 15;
const LOOK_NODE_OF_FEW: u64 = 3;
const FEW: usize = 64;
const LOOK_KEYS: u64 = 60;

fn say(what: &str, e: impl std::fmt::Display) -> String {
    format!("{what}: {e}")
}

/// Opens the two sockets: the local API, and the connections the node took.
fn listen(app: &Arc<App>) -> Result<(), String> {
    let taken = inbox(&app.dir);
    std::fs::create_dir_all(&taken).and_then(|()| n333_modkit::os::make_private_dir(&taken)).map_err(|e| say("mail", e))?;
    let asked = app.clone();
    control::each(&control_path(&app.dir), move |s| api::serve(asked.clone(), s)).map_err(|e| say("the local API of mail", e))?;
    let app = app.clone();
    let take = move |s| {
        let app = app.clone();
        async move {
            let mut s = BufReader::new(s);
            let mut from = String::new();
            // `from N`: the node already bounds how many one address opens.
            if s.read_line(&mut from).await.is_ok_and(|n| n > 0) {
                let source = from.trim().strip_prefix("from ").and_then(|n| n.parse().ok()).unwrap_or(0);
                talk::talk(&app, s, talk::Role::Taken(source)).await;
            }
        }
    };
    control::each(&control_path(&taken), take).map_err(|e| say("the connections of mail", e))
}

/// Looks at the node, the keys and what is old, over and over.
async fn tend(app: Arc<App>) {
    let mut turn = 0u64;
    loop {
        let quick = app.wait < WAIT;
        let few = app.core().view.reachable.len() < FEW;
        if turn.is_multiple_of(if few { LOOK_NODE_OF_FEW } else { LOOK_NODE })
            && let Some(v) = view::View::of(&app.node).await
        {
            app.core().view = v;
        }
        if turn.is_multiple_of(if quick { 5 } else { LOOK_KEYS })
            && let Err(e) = send::own(&app).await
        {
            n333_modkit::errln!("{e}");
        }
        if turn.is_multiple_of(if quick { 5 } else { LOOK_KEYS })
            && let Err(e) = view::follow(&app).await
        {
            n333_modkit::errln!("{e}");
        }
        if turn.is_multiple_of(3600)
            && let Err(e) = app.core().expire()
        {
            n333_modkit::errln!("{e}");
        }
        if app.core().store.show_due(crate::core::now()) {
            app.grew();
        }
        app.stirred();
        turn += 1;
        tokio::time::sleep(LOOK).await;
    }
}

/// Has the app beside this node, if there is one, show a notice of a letter that came
/// and was not read at once in an open window: at most one in a while, whatever comes.
async fn notice(app: Arc<App>) {
    let beside = |nano: std::ffi::OsString| Path::new(&nano).with_file_name(n333_modkit::os::program_name("333-standard"));
    let Some(standard) = std::env::var_os(n333_modkit::NANO).map(beside).filter(|p| p.is_file()) else { return };
    let mut events = app.told.subscribe();
    loop {
        let n = match events.recv().await {
            Ok(core::Event::Letter(n)) => n,
            Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            Err(_) => return,
        };
        tokio::time::sleep(Duration::from_secs(3)).await;
        let due = {
            let c = app.core();
            !matches!(c.settings.tell, "ask" | "off")
                && c.letters
                    .all
                    .get(&n)
                    .is_some_and(|k| !k.gone && !k.out && k.state == kept::State::Unread && c.is_shown(&k.name) && c.known(&k.name) != settings::Known::Blocked)
        };
        if due {
            let (program, home) = (standard.clone(), app.node.clone());
            let _ = tokio::task::spawn_blocking(move || n333_modkit::os::outlive(&program, &home, "--letters")).await;
            tokio::time::sleep(Duration::from_secs(20)).await;
            events = events.resubscribe();
        }
    }
}

/// Tells the node how many letters wait to be read, whenever that changes: what a
/// program that shows the node shows without asking this module.
async fn report(link: &mut Link, app: &App) {
    let mut before = None;
    loop {
        let (now, carriers) = {
            let c = app.core();
            (c.unread(), c.carrying())
        };
        if before != Some((now, carriers)) {
            before = Some((now, carriers));
            let (unread, new, carriers) = (now.0.to_string(), now.1.to_string(), carriers.to_string());
            if link.state(&[("ready", "1"), ("unread", &unread), ("new", &new), ("carriers", &carriers)]).await.is_err() {
                return;
            }
        }
        tokio::select! {
            o = link.order() => match o {
                Order::Stop => return,
                Order::Ask => before = None,
            },
            () = tokio::time::sleep(Duration::from_secs(2)) => {}
        }
    }
}

/// Started by a node: what it needs comes in the Setup, and a Stop ends it.
async fn as_module() -> Result<(), String> {
    let mut link = Link::from_stdio().map_err(|e| e.to_string())?;
    let setup = link.hello(MODULE, env!("CARGO_PKG_VERSION"), &[MODULE]).await.map_err(|e| e.to_string())?;
    let path = |key: &str| setup.get(key).map(PathBuf::from).ok_or_else(|| format!("the node gave no {key}"));
    let wait = setup.get("wait").and_then(|w| w.parse().ok()).unwrap_or(WAIT).clamp(1, WAIT);
    let opened = App::open(path("node-home")?, path("home")?, wait).map_err(|e| say("mail", e)).and_then(|app| listen(&app).map(|()| app));
    let app = match opened {
        Ok(app) => app,
        Err(e) => {
            let _ = link.state(&[("ready", "0"), ("problem", &e)]).await;
            while !matches!(link.order().await, Order::Stop) {}
            return Err(e);
        }
    };
    tokio::spawn(tend(app.clone()));
    tokio::spawn(hand::links(app.clone()));
    tokio::spawn(send::outgoing(app.clone()));
    tokio::spawn(notice(app.clone()));
    report(&mut link, &app).await;
    Ok(())
}

fn main() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.split_first() {
        None => rt.block_on(as_module()),
        Some((home, rest)) if home == "--home" => match rest.split_first() {
            Some((home, words)) => {
                let dir = n333_modkit::Registry::of_home(Path::new(home)).data(MODULE);
                rt.block_on(cmd::run(&control_path(&dir), words)).map(|out| n333_modkit::out!("{out}"))
            }
            None => Err("--home DIR".into()),
        },
        Some(_) => Err("333-nano mail runs this".into()),
    };
    // What is being locked or read from the disk need not be waited for.
    rt.shutdown_background();
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{e}");
            ExitCode::FAILURE
        }
    }
}
