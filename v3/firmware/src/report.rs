//! What the board says of itself: the `status` answer on the cable, and one
//! line at each epoch's end of what the epoch cost it (time, traffic, memory).

use crate::node::Zero;
use alloc::format;
use alloc::string::String;
use esp_hal::time::Instant;
use esp_println::println;
use n333_zero::cable::Line;

/// What the board counts for its status and its line at each epoch.
#[derive(Default)]
pub struct Counts {
    pub epoch: u64,
    /// Microseconds inside the node this epoch (the engine's work, sealing
    /// included).
    pub node_us: u64,
    /// Microseconds handling the cable, the network and the clock this epoch,
    /// the node's part included.
    pub busy_us: u64,
    /// Connection bytes from and to other nodes this epoch (sealed, as they
    /// go over the network; on the cable, before its hex).
    pub net_in: u64,
    pub net_out: u64,
    pub boot_free: usize,
    /// Free PSRAM at the start (its size, less what the start took).
    pub boot_psram: usize,
}

/// One answer line on the cable.
pub fn reply(key: &str, value: &str) {
    println!("{}", Line::Reply { key: key.into(), value: value.into() }.text());
}

/// Free internal memory and free PSRAM now, and the least free memory (both
/// together) since the start.
pub fn heap() -> (usize, usize, usize) {
    let s = esp_alloc::HEAP.stats();
    let free = |c: esp_alloc::MemoryCapability| esp_alloc::HEAP.free_caps(c.into());
    (free(esp_alloc::MemoryCapability::Internal), free(esp_alloc::MemoryCapability::External), s.size.saturating_sub(s.max_usage))
}

impl Zero {
    /// The `status` answer.
    pub(crate) fn status(&self) {
        let (free, psram, low) = heap();
        let c = &self.counts;
        reply("heap", &format!("free={free} psram={psram} low={low} boot={} boot-psram={}", c.boot_free, c.boot_psram));
        #[cfg(feature = "screen")]
        reply(
            "screen",
            &format!(
                "panel={} language={:?} pack={}",
                u8::from(crate::screen::is_there()),
                self.settings.screen.language,
                self.store.pack().map_or_else(|| "en".into(), |p| p.code)
            ),
        );
        reply("uptime", &format!("{}", Instant::now().duration_since_epoch().as_secs()));
        let s = &self.settings;
        let via = s.network.as_ref().map_or("-", |n| if n.via == n333_zero::settings::Via::Wifi { "wifi" } else { "cable" });
        reply("settings", &format!("network={} wifi={} identity={} via={via}", s.network.is_some(), s.wifi.is_some(), s.identity.is_some()));
        reply("wifi", &crate::net::status(self.net.as_ref()));
        let from = self.time_from.as_deref().unwrap_or("-");
        reply("clock", &self.clock.map_or_else(|| String::from("-"), |c| format!("{} from={from}", c.now())));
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
    /// on the cable, network and clock in all, the chip's idle time when the
    /// bench build measures it, the node's traffic, and the heap.
    pub(crate) fn end_of_epoch(&mut self, now: u64) {
        let Some(net) = self.settings.network.as_ref().map(|n| u64::from(n.net.max(1))) else { return };
        let epoch = now / net;
        if epoch == self.counts.epoch {
            return;
        }
        if self.counts.epoch != 0 && self.board.is_some() {
            let (free, psram, low) = heap();
            let c = &self.counts;
            let idle = crate::idle::take_ms().map_or_else(String::new, |ms| format!(", idle {ms} ms"));
            let (w, k) = self.board.as_ref().map(n333_zero::board::Board::glance).unwrap_or_default().watched;
            println!(
                "zero: epoch {} watched {w} of {k}, node {} ms, busy {} ms{idle}, in {} out {} bytes, heap free {free} psram {psram} low {low}",
                c.epoch,
                c.node_us / 1000,
                c.busy_us / 1000,
                c.net_in,
                c.net_out
            );
        } else {
            crate::idle::take_ms();
        }
        let c = &mut self.counts;
        (c.epoch, c.node_us, c.busy_us, c.net_in, c.net_out) = (epoch, 0, 0, 0, 0);
    }
}
