//! The flash chip, shared by the journal and the settings (partitions.csv).
//!
//! `esp-storage` does the chip's part (and the `unsafe` it needs); here are only
//! the two regions the firmware writes: the `zero` partition with the settings'
//! two slots, and the `journal` partition the engine's journal lives in.

use alloc::rc::Rc;
use alloc::vec;
use core::cell::RefCell;
use esp_storage::FlashStorage;
use n333_zero::settings::SLOT;
use n333_zero::{BLOCK, Flash, Settings};

/// Where the `zero` partition starts (partitions.csv).
const ZERO: u32 = 0x31_0000;
/// Where in it the screen's language pack sits (`n333_zero::lang`, 32 KB at
/// most): the second half, which the settings' two slots leave free.
#[cfg(feature = "screen")]
const PACK: u32 = ZERO + 0x8000;
/// Where the `journal` partition starts, and its size (partitions.csv).
const JOURNAL: (u32, u32) = (0x32_0000, 0xCE_0000);
/// Erased flash reads as this.
const ERASED: u8 = 0xff;

type Chip = Rc<RefCell<FlashStorage<'static>>>;

/// The journal's region of the chip, as n333-zero's [`Flash`].
pub struct Region {
    chip: Chip,
}

impl Flash for Region {
    fn size(&self) -> u32 {
        JOURNAL.1
    }

    fn read(&self, at: u32, buf: &mut [u8]) -> bool {
        self.chip.borrow_mut().read(JOURNAL.0 + at, buf).is_ok()
    }

    fn write(&mut self, at: u32, data: &[u8]) -> bool {
        self.chip.borrow_mut().write_nor(JOURNAL.0 + at, data).is_ok()
    }

    fn erase(&mut self, at: u32) -> bool {
        let from = JOURNAL.0 + at;
        self.chip.borrow_mut().erase(from, from + BLOCK).is_ok()
    }
}

/// The settings' slots, beside the journal's region.
pub struct Store {
    chip: Chip,
    /// The counter of the slot written last.
    counter: u32,
}

impl Store {
    /// Takes the chip; returns the store and the journal's region.
    pub fn new(chip: FlashStorage<'static>) -> (Self, Region) {
        let chip = Rc::new(RefCell::new(chip));
        (Self { chip: chip.clone(), counter: 0 }, Region { chip })
    }

    fn slot(&self, n: u32) -> vec::Vec<u8> {
        let mut buf = vec![ERASED; SLOT];
        if self.chip.borrow_mut().read(ZERO + n * SLOT as u32, &mut buf).is_err() {
            buf.fill(ERASED);
        }
        buf
    }

    /// The newest whole settings, or empty ones on a new board.
    pub fn settings(&mut self) -> Settings {
        let found = Settings::newest(&self.slot(0), &self.slot(1));
        let (counter, settings) = found.unwrap_or_default();
        self.counter = counter;
        settings
    }

    /// Writes `settings` into the slot not written last, so that a power cut
    /// leaves the other; false if they do not fit or the flash failed.
    pub fn save(&mut self, settings: &Settings) -> bool {
        let counter = self.counter.wrapping_add(1);
        let Some(image) = settings.to_slot(counter) else {
            return false;
        };
        let at = ZERO + (counter % 2) * SLOT as u32;
        let mut chip = self.chip.borrow_mut();
        let ok = chip.erase(at, at + SLOT as u32).is_ok() && chip.write_nor(at, &image).is_ok();
        if ok {
            self.counter = counter;
        }
        ok
    }

    /// The language pack the board holds, if it holds one.
    #[cfg(feature = "screen")]
    pub fn pack(&self) -> Option<n333_zero::lang::Pack> {
        let mut buf = vec![ERASED; n333_zero::lang::MOST];
        self.chip.borrow_mut().read(PACK, &mut buf).ok()?;
        n333_zero::lang::Pack::from_slot(&buf)
    }

    /// Keeps a pack's slot image (empty: none); false if it does not fit or the
    /// flash failed.
    #[cfg(feature = "screen")]
    pub fn save_pack(&mut self, slot: &[u8]) -> bool {
        let mut chip = self.chip.borrow_mut();
        let most = n333_zero::lang::MOST as u32;
        slot.len() <= most as usize && chip.erase(PACK, PACK + most).is_ok() && (slot.is_empty() || chip.write_nor(PACK, slot).is_ok())
    }

    /// Forgets everything the board was given or gathered: both settings slots,
    /// and the head of every journal block (the journal erases a block whose
    /// head it does not know before it uses it), which is seconds where erasing
    /// all 13 MB would be minutes.
    pub fn forget(&mut self) -> bool {
        let mut chip = self.chip.borrow_mut();
        let mut ok = chip.erase(ZERO, ZERO + 2 * SLOT as u32).is_ok();
        for block in (0..JOURNAL.1).step_by(BLOCK as usize) {
            let at = JOURNAL.0 + block;
            ok &= chip.erase(at, at + SLOT as u32).is_ok();
        }
        self.counter = 0;
        ok
    }
}
