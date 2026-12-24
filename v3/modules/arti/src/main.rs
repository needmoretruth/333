//! `333-mod-arti`: the node reaches the network through Tor built into this
//! module (arti), for machines without a `tor` program. It gives the node the
//! same two things `333-mod-tor` does: a SOCKS port on loopback (each peer on
//! its own circuits) and an onion service forwarding to the node's loopback
//! port, whose address is the only one the node then states.
//!
//! Bridges (obfs4, meek, webtunnel, snowflake) come from
//! `333-nano module set arti bridge "LINE"`, carried by the user's own
//! `lyrebird` and `snowflake-client`, as with `333-mod-tor`.
//!
//! It writes which Tor servers each connection goes through into its folder, for a
//! window that shows them, and leaves them all for new ones when it is asked there
//! (`n333_modkit::circuits`).
//!
//! Settings: `bridge LINE` (any number), `lyrebird PATH`, `snowflake PATH`.

#![forbid(unsafe_code)]

mod onion;
mod socks;

use arti_client::config::pt::TransportConfigBuilder;
use arti_client::config::{BridgeConfigBuilder, CfgPath, TorClientConfigBuilder};
use arti_client::{TorClient, TorClientConfig};
use futures::StreamExt;
use n333_modkit::bridge::{self, Programs};
use n333_modkit::link::Order;
use n333_modkit::{Link, Message};
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

/// The client configuration from the node's Setup: arti's state and cache in
/// the module's folder, and the bridges with their transport programs.
fn config(setup: &Message) -> Result<TorClientConfig, String> {
    let home = setup.get("home").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let mut b = TorClientConfigBuilder::from_directories(home.join("state"), home.join("cache"));
    let bridges = setup.all("bridge").map(bridge::parse).collect::<Result<Vec<_>, _>>()?;
    for br in &bridges {
        let parsed: BridgeConfigBuilder = br.line.parse().map_err(|e| format!("bridge {}: {e}", br.line))?;
        b.bridges().bridges().push(parsed);
    }
    for (transports, path) in Programs::find(setup.get("lyrebird"), setup.get("snowflake")).needed(&bridges, "arti")? {
        let mut t = TransportConfigBuilder::default();
        let protocols = transports.iter().map(|p| p.parse()).collect::<Result<Vec<_>, _>>().map_err(|e| format!("{e}"))?;
        t.protocols(protocols).path(CfgPath::new_literal(path)).run_on_startup(false);
        b.bridges().transports().push(t);
    }
    // Under the VPN lock every channel, and every bridge program through
    // TOR_PT_PROXY, goes through the node's VPN proxy.
    if let Some(p) = setup.get(n333_modkit::VPN_PROXY) {
        bridge::through_vpn(&bridges)?;
        let proxy: tor_chanmgr::ProxyProtocol = format!("socks5://{p}").parse().map_err(|e| format!("{p}: {e}"))?;
        b.channel().outbound_proxy(Some(proxy));
    }
    b.build().map_err(|e| e.to_string())
}

/// What the module tells the node.
#[derive(Default)]
struct State {
    ready: bool,
    progress: String,
    blocked: Option<String>,
    socks: String,
    onion: Option<String>,
}

impl State {
    fn lines(&self) -> Vec<(&str, String)> {
        let mut out = vec![("ready", if self.ready { "1" } else { "0" }.to_string()), ("socks", self.socks.clone())];
        if let Some(o) = &self.onion {
            out.push(("onion", o.clone()));
        }
        if !self.ready {
            out.push(("notice", format!("arti connecting: {}", self.progress)));
            if let Some(b) = &self.blocked {
                out.push(("notice", b.clone()));
            }
        }
        out
    }
}

async fn send(link: &mut Link, s: &State) -> io::Result<()> {
    let lines = s.lines();
    let pairs: Vec<(&str, &str)> = lines.iter().map(|(k, v)| (*k, v.as_str())).collect();
    link.state(&pairs).await
}

/// Says why the module cannot run, then waits to be stopped (a restart would not help).
async fn refuse(link: &mut Link, why: &str) -> io::Result<()> {
    n333_modkit::errln!("{why}");
    link.state(&[("ready", "0"), ("problem", why)]).await?;
    while !matches!(link.order().await, Order::Stop) {}
    Ok(())
}

/// The client, its SOCKS port and (when the node gave a port to forward to)
/// its onion service, all started; the state to report.
async fn start(setup: &Message) -> Result<(Arc<TorClient<tor_rtcompat::PreferredRuntime>>, State, Option<Arc<tor_hsservice::RunningOnionService>>), String> {
    let cfg = config(setup)?;
    let client = TorClient::builder().config(cfg).create_unbootstrapped().map_err(|e| e.to_string())?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|e| e.to_string())?;
    let socks = listener.local_addr().map_err(|e| e.to_string())?;
    let dir = setup.get("home").map_or_else(|| PathBuf::from("."), PathBuf::from);
    tokio::spawn(socks::serve(listener, Arc::clone(&client), dir));
    let forward = setup.get("forward").and_then(|f| f.split_once(' ')).and_then(|(_, to)| to.parse::<SocketAddr>().ok());
    let (service, onion) = match forward {
        Some(to) => onion::launch(&client, to).map(|(s, a)| (Some(s), Some(a)))?,
        None => (None, None),
    };
    let booting = Arc::clone(&client);
    tokio::spawn(async move {
        if let Err(e) = booting.bootstrap().await {
            n333_modkit::errln!("arti could not connect yet: {e}");
        }
    });
    Ok((client, State { socks: socks.to_string(), onion, ..State::default() }, service))
}

async fn as_module() -> io::Result<()> {
    // arti's TLS to relays is rustls, with the provider the program picks.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut link = Link::from_stdio()?;
    let setup = link.hello("arti", env!("CARGO_PKG_VERSION"), &["socks", "onion"]).await?;
    let (client, mut s, _service) = match start(&setup).await {
        Ok(started) => started,
        Err(e) => return refuse(&mut link, &e).await,
    };
    let dir = setup.get("home").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let mut events = client.bootstrap_events();
    send(&mut link, &s).await?;
    loop {
        tokio::select! {
            Some(status) = events.next() => {
                s.ready = status.ready_for_traffic();
                s.progress = status.to_string();
                s.blocked = status.blocked().map(|b| b.to_string());
                send(&mut link, &s).await?;
            }
            order = link.order() => match order {
                Order::Ask => send(&mut link, &s).await?,
                Order::Stop => {
                    socks::forget(&dir);
                    return Ok(());
                }
            },
        }
    }
}

fn main() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else {
        return ExitCode::FAILURE;
    };
    match rt.block_on(as_module()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{e} (333-mod-arti is started by 333-nano: 333-nano module add arti)");
            ExitCode::FAILURE
        }
    }
}
