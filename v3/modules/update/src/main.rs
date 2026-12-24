//! `333-mod-update`: the heavy updater, as a module of `333-nano`.
//!
//! It looks for new versions now and then (from each trusted source and from
//! mirrors the user lists), brings newer files into `modules/staged/` with
//! downloads that resume, checks them against their source's signed manifest,
//! and tells the node, which shows it in `333-nano status`. It never installs
//! anything: the user does, with `333-nano update` or `333-nano module update
//! NAME`, which check the staged file again before using it; and
//! `333-nano module rollback NAME` or `333-nano update rollback` puts the
//! previous version back.
//!
//! In Tor mode it reaches the sources only through the Tor module's SOCKS port,
//! and waits while Tor is not ready, or off in a home that ran through it.
//!
//! Beside a node that is part of 333 Standard it looks for a newer 333 Standard
//! as a whole instead (`app.rs`) and starts the app to tell the user, or to
//! install it when they chose that. The window asks it for the same things with
//! `333-nano update --lines look` and `333-nano update --lines get`.
//!
//! Settings: `mirror URL` (any number), `every HOURS` (default 24), `first
//! SECONDS` (the first look after start, default 120), `auto yes` (a newer 333
//! Standard is installed by itself while its window is closed).

#![forbid(unsafe_code)]

mod app;
mod check;
#[cfg(test)]
mod tests;

use app::{AppUpdate, Trouble};
use n333_fetch::Held;
use n333_modkit::app::App;
use n333_modkit::keyset::{KeySet, OFFICIAL_KEYS};
use n333_modkit::link::Order;
use n333_modkit::update::Here;
use n333_modkit::{Link, Message, Registry};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: 333-nano update look   ask whether a newer 333 Standard is out
       333-nano update get    download it and check it; 333 Standard installs it";

/// What the module needs from its Setup.
struct Config {
    node_home: PathBuf,
    node_version: String,
    mirrors: Vec<String>,
    every: Duration,
    first: Duration,
    /// The node's VPN proxy under the VPN lock.
    vpn: Option<std::net::SocketAddr>,
    /// Whether a newer 333 Standard is installed unasked.
    auto: bool,
}

/// The 333 Standard this node is part of: its program, and the update of it for
/// `home`. The node that started this says which program it is.
fn standard(home: &Path, lines: bool) -> Option<(PathBuf, AppUpdate)> {
    let nano = std::env::var_os(n333_modkit::NANO).map(PathBuf::from)?;
    let version = std::env::var(n333_modkit::NANO_VERSION).ok()?;
    App::of(&nano)?;
    let here = Here::of(&nano)?;
    let keys = OFFICIAL_KEYS.and_then(KeySet::parse)?;
    let program = nano.with_file_name(n333_modkit::os::program_name("333-standard"));
    let bases = app::bases(home);
    Some((program, AppUpdate { home: home.to_path_buf(), keys, version, here, target: n333_modkit::target_here(), bases, lines }))
}

fn config(setup: &Message) -> Config {
    let hours = setup.get("every").and_then(|h| h.parse::<u64>().ok()).filter(|h| (1..=720).contains(h)).unwrap_or(24);
    let first = setup.get("first").and_then(|s| s.parse::<u64>().ok()).unwrap_or(120);
    Config {
        node_home: setup.get("node-home").map_or_else(|| PathBuf::from("."), PathBuf::from),
        node_version: setup.get("node-version").unwrap_or("0").to_string(),
        mirrors: setup.all("mirror").filter(|m| m.starts_with("https://") || m.starts_with("http://")).map(str::to_string).collect(),
        every: Duration::from_secs(hours * 3600),
        first: Duration::from_secs(first),
        vpn: setup.get(n333_modkit::VPN_PROXY).and_then(|p| p.parse().ok()),
        auto: setup.get("auto") == Some("yes"),
    }
}

/// One look, off the async thread; the lines for the node.
async fn look(c: &Config) -> Vec<(String, String)> {
    let mut lines = vec![("ready".to_string(), "1".to_string())];
    let mut notice = |text: String| lines.push(("notice".into(), text));
    let route = n333_fetch::route(&c.node_home, c.vpn);
    let app = standard(&c.node_home, false);
    let of_app = app.is_some();
    if let Some((program, update)) = app {
        let (via, auto) = (route.clone(), c.auto);
        let said = tokio::task::spawn_blocking(move || update.daily(via, auto, &program)).await;
        if let Some(s) = said.unwrap_or_else(|e| Some(e.to_string())) {
            notice(s);
        }
    }
    let via = match route {
        Ok(v) => v,
        // The app said so above.
        Err(_) if of_app => return lines,
        Err(e) => {
            notice(if matches!(e, Held::Tor(_)) { "waiting for Tor before looking for new versions".into() } else { e.to_string() });
            return lines;
        }
    };
    let (home, mirrors, version) = (c.node_home.clone(), c.mirrors.clone(), c.node_version.clone());
    let (found, errors) = tokio::task::spawn_blocking(move || check::run(&Registry::of_home(&home), &mirrors, via, &version, of_app))
        .await
        .unwrap_or_else(|e| (Vec::new(), vec![e.to_string()]));
    for e in &errors {
        n333_modkit::errln!("{e}");
    }
    for f in &found {
        notice(f.notice());
    }
    if found.is_empty() && !errors.is_empty() {
        notice(format!("the last look for new versions failed: {}", errors.last().map_or("", String::as_str)));
    }
    lines
}

async fn send(link: &mut Link, lines: &[(String, String)]) -> io::Result<()> {
    let pairs: Vec<(&str, &str)> = lines.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    link.state(&pairs).await
}

async fn as_module() -> io::Result<()> {
    let mut link = Link::from_stdio()?;
    let setup = link.hello("update", env!("CARGO_PKG_VERSION"), &["update"]).await?;
    let c = config(&setup);
    let mut lines = vec![("ready".to_string(), "1".to_string())];
    send(&mut link, &lines).await?;
    let mut next = tokio::time::Instant::now() + c.first;
    loop {
        tokio::select! {
            () = tokio::time::sleep_until(next) => {
                lines = look(&c).await;
                send(&mut link, &lines).await?;
                next = tokio::time::Instant::now() + c.every;
            }
            order = link.order() => match order {
                Order::Ask => send(&mut link, &lines).await?,
                Order::Stop => return Ok(()),
            },
        }
    }
}

/// `333-nano update look` and `get`, for the window (`lines`) or a person.
fn command(home: &Path, lines: bool, words: &[&str]) -> Result<String, Trouble> {
    let (_, app) = standard(home, lines).ok_or(Trouble("no-app", String::new()))?;
    // Beside a node its Setup says where its VPN is; here the running node does.
    let via = n333_fetch::route(home, None);
    match words {
        ["look"] => {
            let state = app.look(via)?;
            let found = state.newer_than(&app.version).map(|f| f.version.clone());
            Ok(match (found, lines) {
                (Some(v), true) => format!("found {v}"),
                (Some(v), false) => format!("333 Standard {v} is out. Open 333 Standard to install it."),
                (None, true) => "newest".into(),
                (None, false) => format!("333 Standard {} is the newest.", app.version),
            })
        }
        ["get"] => {
            let (new, old) = app.get(via)?;
            let old = old.as_deref().unwrap_or("none");
            Ok(if lines { format!("got {new}\nold {old}") } else { format!("333 Standard {new} is downloaded and checked. Open 333 Standard to install it.") })
        }
        _ => Err(Trouble("usage", USAGE.into())),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if let ["--home", home, rest @ ..] = words.as_slice() {
        let lines = rest.first() == Some(&"--lines");
        return match command(Path::new(home), lines, rest.get(usize::from(lines)..).unwrap_or_default()) {
            Ok(said) => {
                n333_modkit::outln!("{said}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                n333_modkit::errln!("{}", if lines { e.line() } else { e.to_string() });
                ExitCode::FAILURE
            }
        };
    }
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    match rt.block_on(as_module()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{e} (333-mod-update is started by 333-nano: 333-nano module add update)\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}
