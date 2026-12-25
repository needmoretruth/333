//! The 333 v3 runtime on an operating system.
//!
//! One thread (tokio's current-thread runtime): the engine is a state machine that
//! never waits, so a second thread would only add memory. Sockets, the clock, the
//! files and the local API live here; the protocol lives in the pure crates.

#![forbid(unsafe_code)]

pub mod beside;
pub mod carry;
pub mod clear;
pub mod control;
mod door;
pub mod egress;
pub mod entry;
mod fallback;
mod fallen;
pub mod gateway;
mod guest;
mod hold;
pub mod home;
mod lock;
mod logs;
mod mainline;
pub mod meet;
mod modules;
pub mod naming;
mod net;
pub mod node;
mod offloop;
mod platform;
mod portmap;
pub mod prayers;
mod proxy;
pub mod punch;
mod reach;
pub mod reset;
pub mod seal;
pub mod serving;
pub mod socks;
mod status;
pub mod tags;
mod tickets;
mod traffic;
mod upnp;
pub mod vpn;
mod wire_log;

pub use home::{Home, Settings, Stored, read_identity, save_roots, write_identity};
pub use node::{Node, invite, open, run, run_until, unix_now};
pub use platform::OsPlatform;
pub use seal::Encrypt;
pub use status::{nodes_lines, status_lines};
