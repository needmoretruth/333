//! 333 in a browser tab and on a free Worker, compiled to WebAssembly
//! (spec/stable.md 13): the tab's node ([`tab`]), which reaches the network
//! through gateways' WebSockets, and the kit a Worker prays with ([`kit`]).
//!
//! This file is the page's side: what `wasm-bindgen` turns into JavaScript.
//! The page draws randomness (`crypto.getRandomValues`), moves bytes and keeps
//! the tab's storage; everything that decides is in the crates below.
//! `build.sh` beside this folder builds it into the site (`site/assets/web/`).

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod entropy;
pub use n333_offline::kit;
pub mod tab;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use entropy::{Entropy, Web};
use n333_wire::Identity;
use n333_zero::board::Out;
use tab::Gateway;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// The page's (or the script's) randomness.
    #[wasm_bindgen(js_namespace = crypto, js_name = getRandomValues)]
    fn get_random_values(buf: &mut [u8]);
}

/// Randomness from the page.
#[derive(Clone, Copy, Default)]
pub struct Page;

impl Entropy for Page {
    fn fill(&mut self, out: &mut [u8]) {
        // getRandomValues fills at most 65,536 bytes a call.
        for chunk in out.chunks_mut(65_536) {
            get_random_values(chunk);
        }
    }
}

/// Seconds from the page's milliseconds.
fn seconds(ms: f64) -> u64 {
    if ms.is_finite() && ms > 0.0 {
        // Unix time in milliseconds is far below 2^53, so the cast is exact
        // to the millisecond.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let s = (ms / 1000.0) as u64;
        s
    } else {
        0
    }
}

fn gateways(list: &[String]) -> Result<Vec<Gateway>, JsError> {
    list.iter().map(|g| Gateway::parse(g).ok_or_else(|| JsError::new(&alloc::format!("not a gateway's node: {g}")))).collect()
}

fn genesis_of(text: &str) -> Result<Identity, JsError> {
    Identity::parse(text).ok_or_else(|| JsError::new("not an identity"))
}

/// A connection number, as the page holds it (below 2^53).
#[allow(clippy::cast_precision_loss)]
fn conn_out(c: u64) -> f64 {
    c as f64
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn conn_in(c: f64) -> u64 {
    c as u64
}

/// The node of this tab.
#[wasm_bindgen]
pub struct Tab(tab::Tab<Page>);

/// One thing the node asks of the page: `open` a WebSocket for connection
/// `conn` to the gateway of `addr`, `send` bytes on it, `close` it, or `log`.
#[wasm_bindgen(getter_with_clone)]
pub struct Ask {
    /// `open`, `send`, `close` or `log`.
    pub kind: String,
    /// The connection.
    pub conn: f64,
    /// Where to (`open`) or the line (`log`).
    pub text: String,
    /// The bytes (`send`).
    pub bytes: Vec<u8>,
}

/// What the page shows of the node.
#[wasm_bindgen]
#[derive(Clone, Copy)]
pub struct View {
    /// The current epoch.
    pub epoch: f64,
    /// Seconds into it.
    pub into: f64,
    /// Its length in seconds.
    pub length: f64,
    /// Gateways in touch.
    pub neighbours: u32,
    /// Identities in standing.
    pub believers: u32,
    /// Identities counted present this epoch.
    pub praying: u32,
    /// Identities watched.
    pub watched: u32,
    /// Epochs this identity was counted present, of those seen.
    pub present: u32,
    /// Epochs it was not.
    pub absent: u32,
    /// Whether it is a believer (two thirds of the last 333 epochs).
    pub standing: bool,
    /// Whether it was counted present this epoch.
    pub now: bool,
    /// Whether this node has the network's 333.txt (it takes part fully).
    pub file: bool,
}

#[allow(clippy::cast_precision_loss)]
fn float(n: u64) -> f64 {
    n as f64
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[wasm_bindgen]
impl Tab {
    /// A new identity on the network of `genesis` (epochs of `net` seconds)
    /// reaching it through `gateways` (each `identity@ip:port`), at `now_ms`.
    ///
    /// # Errors
    /// When a gateway or the genesis does not read, or the identity cannot be made.
    pub fn create(net: u32, genesis: &str, gateways: Vec<String>, now_ms: f64) -> Result<Self, JsError> {
        let list = self::gateways(&gateways)?;
        tab::Tab::create(net, genesis_of(genesis)?, &list, seconds(now_ms)).map(Self).ok_or_else(|| JsError::new("the identity could not be made"))
    }

    /// The tab's node again from what it kept.
    ///
    /// # Errors
    /// When what it kept does not read.
    pub fn open(kept: &[u8], journal: Vec<u8>, gateways: Vec<String>, now_ms: f64) -> Result<Self, JsError> {
        let list = self::gateways(&gateways)?;
        tab::Tab::open(kept, journal, &list, seconds(now_ms)).map(Self).ok_or_else(|| JsError::new("what this tab kept does not read"))
    }

    /// What to keep besides the journal.
    pub fn kept(&self) -> Vec<u8> {
        self.0.kept()
    }

    /// The journal, to keep whole.
    pub fn journal(&self) -> Vec<u8> {
        self.0.journal()
    }

    /// The identity's name.
    pub fn identity(&self) -> String {
        self.0.identity().text()
    }

    /// The backup, to write down or type into a program.
    pub fn backup(&self) -> String {
        self.0.backup()
    }

    /// The clock moved on.
    pub fn tick(&mut self, now_ms: f64) {
        self.0.board_mut().tick(seconds(now_ms));
    }

    /// The WebSocket of `conn` opened.
    pub fn opened(&mut self, conn: f64) {
        self.0.board_mut().opened(conn_in(conn));
    }

    /// The WebSocket of `conn` failed or closed.
    pub fn failed(&mut self, conn: f64) {
        self.0.board_mut().failed(conn_in(conn));
    }

    /// Bytes came on `conn`.
    pub fn data(&mut self, conn: f64, bytes: &[u8]) {
        self.0.board_mut().data(conn_in(conn), bytes);
    }

    /// What was sent on `conn` is on its way.
    pub fn written(&mut self, conn: f64) {
        self.0.board_mut().written(conn_in(conn));
    }

    /// The next thing the node asks of the page, if any.
    pub fn ask(&mut self) -> Option<Ask> {
        let ask = |kind: &str, conn: u64, text: String, bytes: Vec<u8>| Some(Ask { kind: kind.to_string(), conn: conn_out(conn), text, bytes });
        loop {
            return match self.0.next_out()? {
                Out::Open { conn, addr } => ask("open", conn, addr, Vec::new()),
                Out::Send { conn, bytes } => ask("send", conn, String::new(), bytes),
                Out::Close(conn) => ask("close", conn, String::new(), Vec::new()),
                Out::Log(line) => ask("log", 0, line, Vec::new()),
                // Kept by the tab itself; the page keeps `kept()` again.
                Out::Identity(_) => continue,
            };
        }
    }

    /// What the page shows.
    pub fn view(&self) -> View {
        let g = self.0.board().glance();
        let mine = self.0.mine();
        let file = self.0.board().engine().status().file;
        View {
            epoch: float(g.epoch),
            into: float(g.into_epoch.0),
            length: float(g.into_epoch.1),
            neighbours: count(g.neighbours),
            believers: count(g.believers),
            praying: count(g.praying),
            watched: count(g.watched.0),
            present: mine.as_ref().map_or(0, |m| m.present),
            absent: mine.as_ref().map_or(0, |m| m.absent),
            standing: mine.as_ref().is_some_and(|m| m.standing),
            now: mine.as_ref().is_some_and(|m| m.now),
            file,
        }
    }
}

/// A Worker's kit: a new identity's `kit.json` and `kit.bin`, and its backup.
#[wasm_bindgen(getter_with_clone)]
pub struct WorkerKit {
    /// The identity's name.
    pub identity: String,
    /// The backup, to write down: the Worker never holds it.
    pub backup: String,
    /// `kit.json`.
    pub json: String,
    /// `kit.bin`.
    pub bin: Vec<u8>,
}

/// Makes a new identity and its Worker's kit for `count` epochs from `now_ms`,
/// praying to `contacts` (`ip:port`).
///
/// # Errors
/// When the genesis does not read or the identity cannot be made.
#[wasm_bindgen(js_name = makeKit)]
pub fn make_kit(net: u32, genesis: &str, contacts: Vec<String>, now_ms: f64, count: u32) -> Result<WorkerKit, JsError> {
    let backup = Page.draw();
    let to = kit::Making { net, genesis: genesis_of(genesis)?, contacts: &contacts, now: seconds(now_ms), count };
    let made = kit::make(backup, &to, &mut Web(Page));
    let made = made.ok_or_else(|| JsError::new("the identity could not be made"))?;
    Ok(WorkerKit { identity: made.identity.text(), backup: n333_wire::backup_grouped(&backup), json: made.json, bin: made.bin })
}

/// What a gateway's address answers (`identity@ip:port`) reads as one.
#[wasm_bindgen(js_name = isGateway)]
pub fn is_gateway(text: &str) -> bool {
    Gateway::parse(text).is_some()
}

#[cfg(test)]
mod tests;
