//! The board's face, on the chip's second core: the cable's lines come in, and
//! the screen and its button run, whatever the node does.
//!
//! The node's work holds its core for as long as it takes: at a round's end a
//! full watch is some twenty seconds of signatures. When that loop also read the
//! cable, the board answered nothing meanwhile, the computer took it for a board
//! without firmware, and the screen stood still. Here a Hello is answered at
//! once, the lines wait in order for the node, and the screen shows its last
//! word with the time going on.

use alloc::string::String;
use core::cell::RefCell;
use core::sync::atomic::{AtomicU32, Ordering};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embedded_io_async::Read as _;
use esp_hal::peripherals::USB_DEVICE;
use esp_hal::time::Instant;
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_println::println;
use n333_zero::cable::{Line, Lines};

/// Lines that may wait for the node; the cable waits when it is full.
const WAITING: usize = 128;
/// The computer's 333 speaks to the board every few seconds: silent for longer,
/// it is off.
const TALKS_MS: u32 = 15_000;

/// The cable's lines, for the node.
pub static LINES: Channel<CriticalSectionRawMutex, String, WAITING> = Channel::new();
/// The Hello line, as the node last made it.
static HELLO: Mutex<CriticalSectionRawMutex, RefCell<String>> = Mutex::new(RefCell::new(String::new()));
/// When the last line came (milliseconds since the start; 0: none yet).
static HEARD: AtomicU32 = AtomicU32::new(0);

fn ms() -> u32 {
    // Wraps after 49 days; only differences are used.
    Instant::now().duration_since_epoch().as_millis() as u32
}

/// Keeps `line` as the answer to the computer's `hello`.
pub fn keep_hello(line: String) {
    HELLO.lock(|h| *h.borrow_mut() = line);
}

/// Prints the Hello.
pub fn hello() {
    let line = HELLO.lock(|h| h.borrow().clone());
    if !line.is_empty() {
        println!("{line}");
    }
}

/// Whether the computer's 333 speaks to the board now.
#[cfg(feature = "screen")]
pub fn talking() -> bool {
    let heard = HEARD.load(Ordering::Relaxed);
    heard != 0 && ms().wrapping_sub(heard) < TALKS_MS
}

/// The bus's count of the computer's frames, one each millisecond: it stands
/// still when no computer is on the cable.
#[cfg(feature = "screen")]
pub fn frame() -> u16 {
    USB_DEVICE::regs().fram_num().read().sof_frame_index().bits()
}

/// Takes the cable's lines in: `hello` is answered here, the rest is the node's.
#[embassy_executor::task]
pub async fn read(usb: USB_DEVICE<'static>) {
    let mut rx = UsbSerialJtag::new(usb).into_async().split().0;
    let (mut lines, mut buf) = (Lines::default(), [0u8; 512]);
    loop {
        let n = rx.read(&mut buf).await.unwrap_or_else(|never| match never {});
        let mut whole = alloc::vec::Vec::new();
        lines.push(buf.get(..n).unwrap_or_default(), |l| whole.push(String::from(l)));
        for line in whole {
            HEARD.store(ms().max(1), Ordering::Relaxed);
            match Line::parse(&line) {
                Some(Line::Do(what)) if what == "hello" => hello(),
                #[cfg(feature = "screen")]
                Some(Line::Do(what)) if what == "writing" => {
                    crate::screen::writing().await;
                    crate::report::reply("writing", "-");
                }
                _ => LINES.send(line).await,
            }
        }
    }
}
