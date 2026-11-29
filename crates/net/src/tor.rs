//! Being a Tor client: where the node keeps its Tor state, how it bootstraps, and
//! how it reaches another node's onion address.
//!
//! Hosting is the other half and lives in [`host`].
//!
//! WHY THE PATHS ARE EXPLICIT. Arti's defaults put state and cache under the user's
//! home directory, shared by every arti-based program on the machine. Two nodes
//! started with defaults fight over the same lock files, and the failure is quiet
//! rather than loud. Every node here names its own directories.

pub mod host;

use std::path::PathBuf;
use std::sync::Arc;

use arti_client::config::pt::TransportConfigBuilder;
use arti_client::config::{BridgeConfigBuilder, CfgPath};
use arti_client::{DataStream, TorAddr, TorClient, TorClientConfig};

pub use crate::bridges::Bridges;
use tor_rtcompat::PreferredRuntime;

/// The nickname arti files this node's onion-service keys under.
///
/// FROZEN in effect: the nickname is a path component in the keystore, so changing
/// it makes arti look in a different place, find no key, generate a new one, and
/// give the node a different onion address.
pub const SERVICE_NICKNAME: &str = "n333";

/// A running Tor client, shared between the hosting and dialling halves.
pub type Client = Arc<TorClient<PreferredRuntime>>;

/// Where this node keeps the state that has to survive a restart.
#[derive(Debug, Clone)]
pub struct Paths {
    /// Arti's state directory. The onion-service identity key lives under it, so
    /// losing this directory means losing the node's onion address for good.
    pub state_dir: PathBuf,
    /// Arti's directory cache. Losing it costs one slow bootstrap, nothing more.
    pub cache_dir: PathBuf,
}

/// Things that can go wrong being a Tor client.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Arti refused an operation.
    ///
    /// Boxed because arti's error type is 168 bytes; unboxed it would make every
    /// `Result` in this module that large, on the success path too.
    #[error(transparent)]
    Tor(#[from] Box<arti_client::Error>),
    /// The configuration this node assembled is not valid.
    #[error("tor configuration")]
    Config(#[from] arti_client::config::ConfigBuildError),
    /// The peer's address is not one arti will dial.
    #[error(transparent)]
    Address(#[from] arti_client::TorAddrError),
    /// A bridge line was not one arti could read.
    ///
    /// Carried as text rather than as arti's error type: a person who has pasted a
    /// bridge line wants to be told which line and what is wrong with it, and both of
    /// those are already in the message.
    #[error("bridge: {0}")]
    Bridge(String),
}

/// Start a Tor client and wait until it has bootstrapped.
///
/// Bootstrapping is minutes on a cold cache and seconds on a warm one. Arti retries
/// on its own — 128 times by default — so a caller that needs to give up must impose
/// its own deadline rather than wait for this to return an error.
///
/// `trust_directory_permissions` relaxes arti's refusal to start when the state or
/// cache directory is group- or world-accessible. It exists for scratch directories
/// and containers with odd ownership; a real node should leave it off and fix the
/// permissions instead.
///
/// `bridges` is how to get in where the ordinary way in is blocked. Empty is the
/// ordinary case and changes nothing.
///
/// # Errors
/// Fails if the configuration is invalid or arti cannot start.
///
/// # Panics
/// Arti panics rather than returning an error when there is no async runtime in
/// context. Call this from inside a Tokio runtime.
pub async fn bootstrap(
    paths: &Paths,
    trust_directory_permissions: bool,
    bridges: &Bridges,
) -> Result<Client, Error> {
    let mut builder = TorClientConfig::builder();
    builder
        .storage()
        .state_dir(CfgPath::new_literal(paths.state_dir.clone()))
        .cache_dir(CfgPath::new_literal(paths.cache_dir.clone()));
    if trust_directory_permissions {
        builder.storage().permissions().dangerously_trust_everyone();
    }
    put_the_bridges_in(&mut builder, bridges)?;
    let config = builder.build()?;
    Ok(TorClient::create_bootstrapped(config)
        .await
        .map_err(Box::new)?)
}

/// Open a stream to another node's onion address.
///
/// The connection is deliberately made with the client's default preferences. Every
/// form of per-stream isolation arti offers becomes part of the key under which it
/// caches rendezvous circuits, so isolating streams would mean building a fresh
/// circuit — seconds of it — for every peer contact.
///
/// # Errors
/// Fails if the address is malformed, the peer never published a descriptor, or the
/// circuit cannot be built.
pub async fn connect(client: &Client, onion_address: &str, port: u16) -> Result<DataStream, Error> {
    Ok(client
        .connect((onion_address, port))
        .await
        .map_err(Box::new)?)
}

/// Open a stream to a plain address through an exit relay.
///
/// For a node that hides: the far end sees the relay, never this machine, so reaching
/// a node that only answers on a socket does not put this node's address on the wire.
/// An IP address is handed to arti as one, never resolved here; a name is resolved by
/// the exit, so no lookup leaves this machine either.
///
/// # Errors
/// Fails if the address is malformed or local, no exit allows the port, or the far
/// end does not answer.
pub async fn connect_through_exit(
    client: &Client,
    host: &str,
    port: u16,
) -> Result<DataStream, Error> {
    let target = match host.parse::<std::net::IpAddr>() {
        Ok(ip) => TorAddr::dangerously_from((ip, port))?,
        Err(_) => TorAddr::from((host, port))?,
    };
    Ok(client.connect(target).await.map_err(Box::new)?)
}

/// Add whatever bridges were given, and the program that speaks for them.
///
/// Nothing is set when nothing was given: arti's own default is to use bridges when
/// bridges are configured, so an empty list leaves the ordinary way in exactly as it
/// was rather than turning something off.
fn put_the_bridges_in(
    builder: &mut arti_client::config::TorClientConfigBuilder,
    bridges: &Bridges,
) -> Result<(), Error> {
    if bridges.is_empty() {
        return Ok(());
    }
    for line in &bridges.lines {
        let bridge: BridgeConfigBuilder = line
            .parse()
            .map_err(|e| Error::Bridge(format!("{line}: {e}")))?;
        builder.bridges().bridges().push(bridge);
    }
    let named = bridges.transports();
    if named.is_empty() {
        return Ok(());
    }
    let mut protocols = Vec::with_capacity(named.len());
    for name in &named {
        protocols
            .push(name.parse().map_err(|e| {
                Error::Bridge(format!("{name} is not a transport arti knows: {e}"))
            })?);
    }
    let mut transport = TransportConfigBuilder::default();
    transport
        .protocols(protocols)
        .path(CfgPath::new(bridges.helper().to_owned()))
        .run_on_startup(true);
    builder.bridges().transports().push(transport);
    Ok(())
}
