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
//! Settings: `mirror URL` (any number), `every HOURS` (default 24), `first
//! SECONDS` (the first look after start, default 120).

#![forbid(unsafe_code)]

mod check;
mod http;
#[cfg(test)]
mod tests;

use http::Via;
use n333_modkit::link::Order;
use n333_modkit::{Link, Message, Registry, Way};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

/// What the module needs from its Setup.
struct Config {
    node_home: PathBuf,
    node_version: String,
    mirrors: Vec<String>,
    every: Duration,
    first: Duration,
    /// The node's VPN proxy under the VPN lock.
    vpn: Option<std::net::SocketAddr>,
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
    }
}

/// How to reach the sources: through the Tor module when there is one (and
/// only once it is ready), else through the node's VPN proxy under the VPN lock
/// (which lets nothing out while the VPN is off), else straight out where the
/// home connects directly (`n333_modkit::way`). `None`: wait.
fn route(node_home: &Path, vpn: Option<std::net::SocketAddr>) -> Option<Via> {
    let t = match n333_modkit::way(node_home).ok()? {
        Way::Tor(t) => t,
        // The node's proxy goes through the VPN alone, or refuses while the node is held back.
        Way::Held(_) | Way::Vpn => return vpn.map(Via::Socks),
        Way::Direct => return Some(vpn.map_or(Via::Direct, Via::Socks)),
    };
    let text = n333_modkit::os::request(&n333_modkit::os::control_path(node_home), "status", Duration::from_secs(5))?;
    let line = text.lines().find_map(|l| l.strip_prefix(&format!("transport {t} ")))?;
    let socks = line.split(' ').find_map(|w| w.strip_prefix("socks="))?.parse().ok()?;
    line.contains("ready=1").then_some(Via::Socks(socks))
}

/// One look, off the async thread; the lines for the node.
async fn look(c: &Config) -> Vec<(String, String)> {
    let Some(via) = route(&c.node_home, c.vpn) else {
        return vec![("ready".into(), "1".into()), ("notice".into(), "waiting for Tor before looking for new versions".into())];
    };
    let (home, mirrors, version) = (c.node_home.clone(), c.mirrors.clone(), c.node_version.clone());
    let (found, errors) = tokio::task::spawn_blocking(move || check::run(&Registry::of_home(&home), &mirrors, via, &version))
        .await
        .unwrap_or_else(|e| (Vec::new(), vec![e.to_string()]));
    for e in &errors {
        eprintln!("{e}");
    }
    let mut lines = vec![("ready".to_string(), "1".to_string())];
    lines.extend(found.iter().map(|f| ("notice".to_string(), f.notice())));
    if found.is_empty() && !errors.is_empty() {
        lines.push(("notice".into(), format!("the last look for new versions failed: {}", errors.last().map_or("", String::as_str))));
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

fn main() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    match rt.block_on(as_module()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e} (333-mod-update is started by 333-nano: 333-nano module add update)");
            ExitCode::FAILURE
        }
    }
}
