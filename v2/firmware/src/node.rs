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
use n333_zero::settings::IDENTITY;
use n333_zero::{FlashJournal, Settings};

/// The cable name of a language pack for the screen (`n333_zero::lang`).
const LANG: &str = "lang";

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
    /// Connection bytes from and to the network this epoch (the payload the
    /// cable carried, before its hex).
    cable_in: u64,
    cable_out: u64,
    boot_free: usize,
    /// Free PSRAM at the start (its size, less what the start took).
    boot_psram: usize,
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
    /// The screen module, when built in.
    #[cfg(feature = "screen")]
    screen: crate::screen::Screen,
    /// The identity as text, once set.
    id: Option<String>,
}

/// One answer line on the cable.
fn reply(key: &str, value: &str) {
    println!("{}", Line::Reply { key: key.into(), value: value.into() }.text());
}

/// Free internal memory and free PSRAM now, and the least free memory (both
/// together) since the start.
fn heap() -> (usize, usize, usize) {
    let s = esp_alloc::HEAP.stats();
    let free = |c: esp_alloc::MemoryCapability| esp_alloc::HEAP.free_caps(c.into());
    (free(esp_alloc::MemoryCapability::Internal), free(esp_alloc::MemoryCapability::External), s.size.saturating_sub(s.max_usage))
}

fn id_of(settings: &Settings) -> Option<String> {
    settings.identity.as_ref().and_then(|s| identity(s).ok()).map(|l| l.id.text())
}

impl Zero {
    /// The state at the start: the settings and journal the flash holds.
    pub fn new(mut store: Store, region: Region, rng: Rng, #[cfg(feature = "screen")] screen: crate::screen::Screen) -> Self {
        let settings = store.settings();
        let journal = Some(FlashJournal::open(region));
        let (boot_free, boot_psram, _) = heap();
        println!("zero: PSRAM {boot_psram} bytes free, internal memory {boot_free} bytes free");
        let counts = Counts { boot_free, boot_psram, ..Counts::default() };
        let id = id_of(&settings);
        let (inbox, asked) = (Inbox::default(), BTreeMap::new());
        #[rustfmt::skip]
        let zero = Self { store, settings, journal, board: None, clock: None, inbox, rng, asked, counts, #[cfg(feature = "screen")] screen, id };
        zero
    }

    /// The next press or release of the BOOT button (`true`: down); never
    /// without the screen module, which is what the button is for.
    pub async fn button(&mut self) -> bool {
        #[cfg(feature = "screen")]
        {
            self.screen.button.wait_for_any_edge().await;
            self.screen.button.is_low()
        }
        #[cfg(not(feature = "screen"))]
        core::future::pending().await
    }

    /// The screen's view of the node now, sent to the panel (nothing without
    /// the screen module).
    pub fn draw(&mut self) {
        #[cfg(feature = "screen")]
        self.draw_screen();
    }

    /// The button went down or up (nothing without the screen module).
    pub fn press(&mut self, down: bool) {
        #[cfg(feature = "screen")]
        if self.screen.press(down, &mut self.settings.screen) {
            self.store.save(&self.settings);
            self.draw_screen();
        }
        #[cfg(not(feature = "screen"))]
        let _ = down;
    }

    #[cfg(feature = "screen")]
    fn draw_screen(&mut self) {
        use n333_zero::views::{Info, Phase};
        let t = Instant::now();
        let g = self.board.as_ref().map(Board::glance).unwrap_or_default();
        let phase = match (&self.board, &self.settings.network, &self.settings.identity) {
            (Some(_), _, _) => Phase::Running,
            (None, Some(_), Some(_)) => Phase::Waiting,
            _ => Phase::Setup,
        };
        let (internal, psram, _) = heap();
        let limit = self.settings.network.as_ref().map_or(0, |n| usize::from(n.watch));
        let info = Info {
            now_ms: Instant::now().duration_since_epoch().as_millis(),
            phase,
            neighbours: g.neighbours,
            believers: g.believers,
            praying: g.praying,
            watched: if self.board.is_some() { g.watched } else { (0, limit) },
            epoch: g.epoch,
            into_epoch: g.into_epoch,
            identity: self.id.as_deref().unwrap_or(""),
            build: BUILD,
            free: (internal, psram),
        };
        self.screen.draw(&info, self.settings.screen);
        self.counts.busy_us += us(t);
    }

    /// Says which firmware and identity this is (at the start, and when asked).
    pub fn hello(&self) {
        println!("{}", Line::Hello { build: BUILD.into(), identity: self.id.clone() }.text());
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
            Line::Data { conn, bytes } => {
                self.counts.cable_in += bytes.len() as u64;
                self.node(|b| b.data(conn, &bytes));
            }
            Line::Hello { .. } | Line::Open { .. } | Line::Reply { .. } => {}
        }
    }

    /// An item the computer put in, whole: a part of the settings, or something
    /// for the journal.
    fn whole(&mut self, name: &str, len: u32, digest: &[u8; 32]) {
        let Some(bytes) = self.inbox.whole(name, len, digest) else {
            return reply("refused", name);
        };
        if name == LANG {
            return self.lang(&bytes);
        }
        let said = if self.settings.take(name, &bytes) {
            if name == IDENTITY {
                self.id = id_of(&self.settings);
            }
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

    /// A language pack for the screen (`n333_zero::lang`), or none to take it
    /// out; the screen speaks it from now on.
    fn lang(&mut self, bytes: &[u8]) {
        #[cfg(feature = "screen")]
        {
            use n333_zero::views::Language;
            let pack = n333_zero::lang::Pack::from_slot(bytes);
            if pack.is_none() && !bytes.is_empty() || !self.store.save_pack(bytes) {
                return reply("refused", LANG);
            }
            let said = pack.as_ref().map_or_else(|| String::from("lang none"), |p| format!("lang {}", p.code));
            self.settings.screen.language = if pack.is_some() { Language::Pack } else { Language::English };
            self.screen.set_pack(pack);
            self.store.save(&self.settings);
            self.draw_screen();
            reply("kept", &said);
        }
        #[cfg(not(feature = "screen"))]
        {
            let _ = bytes;
            reply("refused", "lang (this firmware has no screen)");
        }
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
        let (free, psram, low) = heap();
        let c = &self.counts;
        reply("heap", &format!("free={free} psram={psram} low={low} boot={} boot-psram={}", c.boot_free, c.boot_psram));
        #[cfg(feature = "screen")]
        reply("screen", &format!("panel={} language={:?} pack={}", u8::from(self.screen.is_there()), self.settings.screen.language, self.screen.pack_code()));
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
            let (free, psram, low) = heap();
            let c = &self.counts;
            println!(
                "zero: epoch {} node {} ms, busy {} ms, cable in {} out {} bytes, heap free {free} psram {psram} low {low}",
                c.epoch,
                c.node_us / 1000,
                c.busy_us / 1000,
                c.cable_in,
                c.cable_out
            );
        }
        let c = &mut self.counts;
        (c.epoch, c.node_us, c.busy_us, c.cable_in, c.cable_out) = (epoch, 0, 0, 0, 0);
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
                    self.counts.cable_out += bytes.len() as u64;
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
