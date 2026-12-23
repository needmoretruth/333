//! The 128x64 SH1106 OLED on I2C (SDA GPIO8, SCL GPIO9), as OfflineCoin's
//! firmware drives it (`firmware/src/screen.rs`, same owner, Apache-2.0).
//!
//! The panel is optional: the board runs without one and picks one up within
//! two seconds of it being plugged in. Only the part of a row that changed is
//! sent, so a flame's flicker is a hundred bytes. The picture itself is
//! n333-zero's (`panel`, `views`), which the computer renders the same way.

use esp_hal::Async;
use esp_hal::i2c::master::I2c;
use esp_hal::time::Instant;
use n333_zero::panel::{PAGES, Picture, WIDTH};

const ADDRESS: u8 = 0x3C;
/// How often a board with no panel looks for one.
const LOOK_EVERY_MS: u64 = 2_000;
/// The SH1106 has 132 columns of memory and the panel starts at the third.
const COLUMN_OFFSET: u8 = 2;
const COMMAND: u8 = 0x00;
const DATA: u8 = 0x40;
/// Plenty on a desk, and an organic panel ages with how hard it is driven
/// (OfflineCoin's default).
const BRIGHT: u8 = 0x40;
#[rustfmt::skip]
const STARTUP: [u8; 24] = [
    COMMAND, 0xAE, 0xD5, 0x80, 0xA8, 0x3F, 0xD3, 0x00, 0x40, 0x8D, 0x14, 0x20, 0x00, 0xA1, 0xC8,
    0xDA, 0x12, 0x81, BRIGHT, 0xD9, 0xF1, 0xDB, 0x40, 0xA4,
];
const SWITCH_ON: [u8; 3] = [COMMAND, 0xA6, 0xAF];

type Rows = [[u8; WIDTH]; PAGES];

/// The panel, if one answers.
pub struct Panel {
    /// The bus, unless its settings were refused (then the board runs without).
    bus: Option<I2c<'static, Async>>,
    /// What the panel holds, or `None` while no panel has answered.
    shown: Option<Rows>,
    look_at: u64,
}

fn ms() -> u64 {
    Instant::now().duration_since_epoch().as_millis()
}

impl Panel {
    /// The panel on `bus`; nothing is sent until the first [`Panel::show`].
    pub fn new(bus: Option<I2c<'static, Async>>) -> Self {
        Self { bus, shown: None, look_at: 0 }
    }

    /// Whether a panel answered the last time.
    pub fn is_there(&self) -> bool {
        self.shown.is_some()
    }

    /// Sends what changed in `picture`. A failure forgets the panel, so the next
    /// call starts it from nothing, which is what a panel plugged back in needs.
    pub async fn show(&mut self, picture: &Picture) {
        if self.shown.is_none() {
            if ms() < self.look_at {
                return;
            }
            self.look_at = ms() + LOOK_EVERY_MS;
            if self.start().await.is_err() {
                return;
            }
        }
        let Some(mut shown) = self.shown.take() else { return };
        let mut data = [DATA; WIDTH + 1];
        for (page, old) in shown.iter_mut().enumerate() {
            let row = picture.page(page);
            let changed = |(new, old): (&u8, &u8)| new != old;
            let Some(first) = row.iter().zip(old.iter()).position(changed) else { continue };
            let tail = row.iter().rev().zip(old.iter().rev()).position(changed).unwrap_or(0);
            let end = WIDTH - tail;
            let (Some(new), Some(old), Some(out)) = (row.get(first..end), old.get_mut(first..end), data.get_mut(1..=end - first)) else { return };
            old.copy_from_slice(new);
            out.copy_from_slice(new);
            let sent = data.get(..=end - first).unwrap_or_default();
            if self.select(page, first).await.is_err() || self.write(sent).await.is_err() {
                return;
            }
        }
        self.shown = Some(shown);
    }

    async fn start(&mut self) -> Result<(), ()> {
        self.write(&STARTUP).await?;
        let mut blank = [0u8; WIDTH + 1];
        if let Some(first) = blank.first_mut() {
            *first = DATA;
        }
        for page in 0..PAGES {
            self.select(page, 0).await?;
            self.write(&blank).await?;
        }
        self.write(&SWITCH_ON).await?;
        self.shown = Some([[0; WIDTH]; PAGES]);
        Ok(())
    }

    async fn select(&mut self, page: usize, column: usize) -> Result<(), ()> {
        let column = u8::try_from(column).unwrap_or(0) + COLUMN_OFFSET;
        let page = u8::try_from(page).unwrap_or(0);
        self.write(&[COMMAND, 0xB0 | page, column & 0x0F, 0x10 | column >> 4]).await
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<(), ()> {
        self.bus.as_mut().ok_or(())?.write_async(ADDRESS, bytes).await.map_err(drop)
    }
}
