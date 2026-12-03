//! The firmware's state between the cable and the node: the settings, the
//! journal (or the running node that holds it), the clock, and the counts the
//! board reports.
//!
//! Everything that decides is n333-zero's (tested on the computer); this file
//! only routes lines to it and its answers back to the cable.

use crate::chip::{Chip, Clock, us};
use crate::store::{Region, Store};
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use esp_hal::rng::Rng;
use esp_hal::time::{Duration, Instant};
use esp_println::println;
use n333_engine::ConnId;
use n333_zero::board::{Board, Out, identity, keep};
use n333_zero::cable::{CHUNK, Inbox, Line};
use n333_zero::{FlashJournal, Settings};

/// The firmware's build, in every Hello.
/// The firmware's version and, when the build named one (`N333_BUILD`, for
/// example the commit and time), which build: what `333-nano esp32 update` shows changed.
const BUILD: &str = match option_env!("N333_BUILD") {
    Some(b) => b,
    None => env!("CARGO_PKG_VERSION"),
};

/// How long the computer has to open a connection the board asked for.
const OPEN_WAIT: Duration = Duration::from_secs(10);

/// What the board counts for its status and its line at each epoch.
#[derive(Default)]
struct Counts {
    epoch: u64,
    /// Microseconds inside the node this epoch (the engine's work).
    node_us: u64,
    /// Microseconds handling the cable and the clock this epoch, the node's
    /// part included.
    busy_us: u64,
    boot_free: usize,
}

/// The firmware's state.
pub struct Zero {
    store: Store,
    settings: Settings,
    journal: Option<FlashJournal<Region>>,
    board: Option<Board<Region, Chip>>,
    clock: Option<Clock>,
    inbox: Inbox,
    rng: Rng,
    /// Connections asked of the computer and not answered yet.
    asked: BTreeMap<ConnId, Instant>,
    counts: Counts,
}

/// One answer line on the cable.
fn reply(key: &str, value: &str) {
    println!("{}", Line::Reply { key: key.into(), value: value.into() }.text());
}

/// Free heap now, and the least it has been since the start.
fn heap() -> (usize, usize) {
    let s = esp_alloc::HEAP.stats();
    (esp_alloc::HEAP.free(), s.size.saturating_sub(s.max_usage))
}

impl Zero {
    /// The state at the start: the settings and journal the flash holds.
    pub fn new(mut store: Store, region: Region, rng: Rng) -> Self {
        let settings = store.settings();
        let journal = Some(FlashJournal::open(region));
        let counts = Counts { boot_free: esp_alloc::HEAP.free(), ..Counts::default() };
        Self { store, settings, journal, board: None, clock: None, inbox: Inbox::default(), rng, asked: BTreeMap::new(), counts }
    }

    /// Says which firmware and identity this is (at the start, and when asked).
    pub fn hello(&self) {
        let id = self.settings.identity.as_ref().and_then(|s| identity(s).ok()).map(|l| l.id.text());
        println!("{}", Line::Hello { build: BUILD.into(), identity: id }.text());
    }

    /// A whole line from the cable.
    pub fn line(&mut self, text: &str) {
        let t = Instant::now();
        if let Some(line) = Line::parse(text) {
            self.take(line);
        }
        self.flush();
        self.counts.busy_us += us(t);
    }

    /// The clock's half-second step.
    pub fn tick(&mut self) {
        let t = Instant::now();
        let Some(now) = self.clock.map(|c| c.now()) else { return };
        self.end_of_epoch(now);
        let late: alloc::vec::Vec<ConnId> = self.asked.iter().filter(|(_, at)| at.elapsed() > OPEN_WAIT).map(|(c, _)| *c).collect();
        for conn in late {
            self.asked.remove(&conn);
            println!("{}", Line::Close(conn).text());
            self.node(|b| b.failed(conn));
        }
        self.node(|b| b.tick(now));
        self.flush();
        self.counts.busy_us += us(t);
    }

    /// Runs `f` on the node, if it runs, and counts its time.
    fn node(&mut self, f: impl FnOnce(&mut Board<Region, Chip>)) {
        if let Some(b) = self.board.as_mut() {
            let t = Instant::now();
            f(b);
            self.counts.node_us += us(t);
        }
    }

    fn take(&mut self, line: Line) {
        match line {
            Line::Time(t) => {
                self.clock = Some(Clock::set(t));
                self.start();
            }
            Line::Do(what) => self.command(&what),
            Line::Part { name, at, bytes } => {
                if !self.inbox.part(&name, at, &bytes) {
                    reply("refused", &name);
                }
            }
            Line::Whole { name, len, digest } => self.whole(&name, len, &digest),
            Line::Opened(conn) => {
                self.asked.remove(&conn);
                self.node(|b| b.opened(conn));
            }
            Line::Failed(conn) | Line::Close(conn) => {
                self.asked.remove(&conn);
                self.node(|b| b.failed(conn));
            }
            Line::Data { conn, bytes } => self.node(|b| b.data(conn, &bytes)),
            Line::Hello { .. } | Line::Open { .. } | Line::Reply { .. } => {}
        }
    }

    /// An item the computer put in, whole: a part of the settings, or something
    /// for the journal.
    fn whole(&mut self, name: &str, len: u32, digest: &[u8; 32]) {
        let Some(bytes) = self.inbox.whole(name, len, digest) else {
            return reply("refused", name);
        };
        let said = if self.settings.take(name, &bytes) {
            if self.store.save(&self.settings) { format!("{name} kept") } else { String::from("settings do not fit") }
        } else {
            let journal = match (self.board.as_mut(), self.journal.as_mut()) {
                (Some(b), _) => b.journal_mut(),
                (None, Some(j)) => j,
                (None, None) => return reply("refused", name),
            };
            match keep(journal, name, &bytes) {
                Some(said) => said,
                None => return reply("refused", name),
            }
        };
        reply("kept", &said);
    }

    /// Starts the node once the settings and the clock are there.
    fn start(&mut self) {
        let (Some(network), Some(secret), Some(clock)) = (&self.settings.network, &self.settings.identity, self.clock) else {
            return;
        };
        if self.board.is_some() {
            return;
        }
        let local = match identity(secret) {
            Ok(local) => local,
            Err(why) => return println!("zero: the identity put in does not fit: {why}"),
        };
        let Some(journal) = self.journal.take() else { return };
        println!("zero: node {} starts, watching up to {}", local.id.text(), network.watch);
        let t = Instant::now();
        self.board = Some(Board::new(network, local, journal, Chip(self.rng), clock.now()));
        self.counts.node_us += us(t);
    }

    fn command(&mut self, what: &str) {
        match what {
            "hello" => self.hello(),
            "status" => self.status(),
            "restart" => {
                reply("restart", "-");
                esp_hal::system::software_reset();
            }
            "forget" => {
                let ok = self.store.forget();
                reply("forgot", if ok { "all" } else { "failed" });
                esp_hal::system::software_reset();
            }
            _ => reply("unknown", what),
        }
    }

    fn status(&self) {
        let (free, low) = heap();
        reply("heap", &format!("free={free} low={low} boot={}", self.counts.boot_free));
        reply("uptime", &format!("{}", Instant::now().duration_since_epoch().as_secs()));
        reply(
            "settings",
            &format!("network={} wifi={} identity={}", self.settings.network.is_some(), self.settings.wifi.is_some(), self.settings.identity.is_some()),
        );
        reply("clock", &self.clock.map_or_else(|| String::from("-"), |c| format!("{}", c.now())));
        if let Some(b) = &self.board {
            let (used, all) = b.engine().journal().usage();
            reply("journal", &format!("blocks={used} of={all}"));
            for line in b.status_lines() {
                let (key, value) = line.split_once(' ').unwrap_or((line.as_str(), ""));
                reply(key, value);
            }
        }
        reply("end", "");
    }

    /// At an epoch's end, one line of what it cost: time inside the node, time
    /// on the cable and clock in all, and the heap.
    fn end_of_epoch(&mut self, now: u64) {
        let Some(net) = self.settings.network.as_ref().map(|n| u64::from(n.net.max(1))) else { return };
        let epoch = now / net;
        if epoch == self.counts.epoch {
            return;
        }
        if self.counts.epoch != 0 && self.board.is_some() {
            let (free, low) = heap();
            let c = &self.counts;
            println!("zero: epoch {} node {} ms, busy {} ms, heap free {free} low {low} boot {}", c.epoch, c.node_us / 1000, c.busy_us / 1000, c.boot_free);
        }
        (self.counts.epoch, self.counts.node_us, self.counts.busy_us) = (epoch, 0, 0);
    }

    /// Carries out what the node asked for.
    fn flush(&mut self) {
        let now = self.clock.map_or(0, |c| c.now());
        loop {
            let Some(out) = self.board.as_mut().and_then(Board::next_out) else { return };
            match out {
                Out::Open { conn, addr } => {
                    self.asked.insert(conn, Instant::now());
                    println!("{}", Line::Open { conn, addr }.text());
                }
                Out::Send { conn, bytes } => {
                    for chunk in bytes.chunks(CHUNK) {
                        println!("{}", Line::Data { conn, bytes: chunk.into() }.text());
                    }
                    self.node(|b| b.written(conn));
                }
                Out::Close(conn) => println!("{}", Line::Close(conn).text()),
                Out::Log(line) => println!("{now} {line}"),
            }
        }
    }
}
