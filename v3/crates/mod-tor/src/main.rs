//! `333-mod-tor`: the node reaches the network through the machine's own tor.
//!
//! The module ships no C: it runs the `tor` program the user installed (`apt
//! install tor`, `brew install tor`) with a configuration of its own, so it never
//! touches a system tor the user already runs. Tor gives the node a SOCKS port
//! (each peer on its own circuit) and an onion service that forwards to the node's
//! loopback port; the onion address is the only address the node then states.
//! Bridges (obfs4, meek, webtunnel, snowflake) come from
//! `333-nano module set tor bridge "LINE"`, carried by `lyrebird` and
//! `snowflake-client`, also the user's own programs.
//!
//! Settings: `bridge LINE` (any number), `tor PATH`, `lyrebird PATH`, `snowflake PATH`.

#![forbid(unsafe_code)]

mod torrc;

use n333_modkit::bridge::{self, Programs, program};
use n333_modkit::link::Order;
use n333_modkit::{Link, Message};
use std::io::{self, BufRead, BufReader};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use torrc::Config;

/// A free loopback port for tor's SOCKS listener.
fn free_port() -> io::Result<u16> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// The configuration from the node's Setup.
fn config(setup: &Message) -> Result<Config, String> {
    let data = setup.get("home").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let forward = setup.get("forward").and_then(|f| f.split_once(' ')).and_then(|(_, to)| to.parse::<SocketAddr>().ok());
    let bridges = setup.all("bridge").map(bridge::parse).collect::<Result<Vec<_>, _>>()?;
    let programs = Programs::find(setup.get("lyrebird"), setup.get("snowflake"));
    let socks = free_port().map_err(|e| format!("no free loopback port: {e}"))?;
    let proxy = setup.get(n333_modkit::VPN_PROXY).map(|p| p.parse::<SocketAddr>().map_err(|e| format!("{p}: {e}"))).transpose()?;
    if proxy.is_some() {
        bridge::through_vpn(&bridges)?;
    }
    Ok(Config { data, socks, forward, bridges, programs, proxy, owner: std::process::id() })
}

/// Creates a folder only its owner can open: on Unix tor refuses an onion folder
/// others can read. On Windows the folder takes the access of the user's own
/// profile folder it is made in, and tor does not check modes there.
fn private_dir(p: &Path) -> io::Result<()> {
    std::fs::create_dir_all(p)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes the configuration and starts tor; its log lines come on the channel.
fn start(c: &Config, tor: &Path, lines: tokio::sync::mpsc::UnboundedSender<String>) -> Result<Child, String> {
    let text = c.text()?;
    private_dir(&c.data.join("tor")).map_err(|e| e.to_string())?;
    private_dir(&c.onion_dir()).map_err(|e| e.to_string())?;
    let (rc, defaults) = (c.data.join("torrc"), c.data.join("torrc-defaults"));
    std::fs::write(&rc, text).map_err(|e| format!("{}: {e}", rc.display()))?;
    // An empty defaults file: a system tor's defaults never reach this one.
    std::fs::write(&defaults, b"").map_err(|e| format!("{}: {e}", defaults.display()))?;
    let mut child = Command::new(tor)
        .arg("--defaults-torrc")
        .arg(&defaults)
        .arg("-f")
        .arg(&rc)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("{}: {e}", tor.display()))?;
    let out = child.stdout.take().ok_or("tor has no output")?;
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            n333_modkit::errln!("{line}");
            if lines.send(line).is_err() {
                return;
            }
        }
    });
    Ok(child)
}

/// What the module tells the node.
#[derive(Default)]
struct State {
    progress: u8,
    summary: String,
    warning: Option<String>,
    socks: String,
    onion: Option<String>,
}

impl State {
    fn lines(&self) -> Vec<(String, String)> {
        let mut out = vec![("ready".to_string(), if self.progress == 100 { "1" } else { "0" }.to_string()), ("socks".into(), self.socks.clone())];
        if let Some(o) = &self.onion {
            out.push(("onion".into(), format!("{o}:{}", torrc::ONION_PORT)));
        }
        if self.progress < 100 {
            out.push(("notice".into(), format!("tor connecting {}%: {}", self.progress, self.summary)));
        }
        if let Some(w) = self.warning.as_ref().filter(|_| self.progress < 100) {
            out.push(("notice".into(), w.clone()));
        }
        out
    }
}

async fn send(link: &mut Link, s: &State) -> io::Result<()> {
    let lines = s.lines();
    let pairs: Vec<(&str, &str)> = lines.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    link.state(&pairs).await
}

/// Says why the module cannot run, then waits to be stopped (a restart would not help).
async fn refuse(link: &mut Link, why: &str) -> io::Result<()> {
    n333_modkit::errln!("{why}");
    link.state(&[("ready", "0"), ("problem", why)]).await?;
    while !matches!(link.order().await, Order::Stop) {}
    Ok(())
}

fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

async fn as_module() -> io::Result<()> {
    let mut link = Link::from_stdio()?;
    let setup = link.hello("tor", env!("CARGO_PKG_VERSION"), &["socks", "onion"]).await?;
    let Some(tor) = program(setup.get("tor"), &["tor"]) else {
        return refuse(&mut link, "tor is not installed (apt install tor, dnf install tor, brew install tor), or: 333-nano module set tor tor PATH").await;
    };
    let c = match config(&setup) {
        Ok(c) => c,
        Err(e) => return refuse(&mut link, &e).await,
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut child = match start(&c, &tor, tx) {
        Ok(child) => child,
        Err(e) => return refuse(&mut link, &e).await,
    };
    let mut s = State { socks: format!("127.0.0.1:{}", c.socks), ..State::default() };
    let hostname = c.onion_dir().join("hostname");
    send(&mut link, &s).await?;
    loop {
        tokio::select! {
            line = rx.recv() => {
                let Some(line) = line else {
                    let _ = child.wait();
                    link.state(&[("ready", "0"), ("problem", "tor ended; see modules/tor.log")]).await?;
                    return Err(io::Error::other("tor ended"));
                };
                if let Some((p, summary)) = torrc::bootstrap(&line) {
                    (s.progress, s.summary) = (p, summary.to_string());
                } else if line.contains("[warn]") || line.contains("[err]") {
                    s.warning = line.split_once("] ").map(|(_, w)| w.to_string());
                } else {
                    continue;
                }
                s.onion = std::fs::read_to_string(&hostname).ok().map(|h| h.trim().to_string()).filter(|h| h.ends_with(".onion"));
                send(&mut link, &s).await?;
            }
            order = link.order() => match order {
                Order::Ask => {
                    s.onion = std::fs::read_to_string(&hostname).ok().map(|h| h.trim().to_string()).filter(|h| h.ends_with(".onion"));
                    send(&mut link, &s).await?;
                }
                Order::Stop => break,
            },
        }
    }
    stop(&mut child);
    Ok(())
}

fn main() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    match rt.block_on(as_module()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{e} (333-mod-tor is started by 333-nano: 333-nano module add tor)");
            ExitCode::FAILURE
        }
    }
}
