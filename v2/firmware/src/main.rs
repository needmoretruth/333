//! 333 nano zero: the 333 v2 node on an ESP32-S3.
//!
//! The chip's parts and nothing else: the heap, the flash, the USB cable and
//! the clock. The node is n333-zero's [`n333_zero::board::Board`] around the
//! same engine `333-nano` runs; `node` routes the cable's lines to it.
//!
//! The cable carries both the board's log and its messages (n333-zero's
//! `cable`): the computer's `333-nano esp32` puts the settings and identity in
//! over it, and in the lab it carries the board's connections.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(feature = "bench")]
mod bench;
mod chip;
mod node;
mod store;

use embassy_futures::select::{Either, select};
use embassy_time::{Duration, Instant, Timer};
use embedded_io_async::Read as _;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::rng::{Rng, TrngSource};
use esp_hal::timer::timg::TimerGroup;
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use esp_storage::FlashStorage;
use n333_zero::cable::Lines;

esp_bootloader_esp_idf::esp_app_desc!();

/// The node's clock step.
const TICK: Duration = Duration::from_millis(500);

#[esp_rtos::main]
async fn main(_spawner: embassy_executor::Spawner) -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    // The reclaimed RAM the ROM bootloader used, then as much as the linker leaves
    // with a 70 KB stack: a bigger static heap moves the stack's bottom under the
    // bootloader's and the chip stops at the start.
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    esp_alloc::heap_allocator!(size: 200 * 1024);
    let timers = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timers.timer0, peripherals.FROM_CPU_INTR0);
    // Held for the whole run: the ADC's noise is what makes the generator random.
    let _entropy = TrngSource::new(peripherals.RNG, peripherals.ADC1);
    let (store, region) = store::Store::new(FlashStorage::new(peripherals.FLASH));
    let (mut rx, _tx) = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async().split();
    let mut zero = node::Zero::new(store, region, Rng::new());
    zero.hello();
    let (mut lines, mut buf, mut next) = (Lines::default(), [0u8; 512], Instant::now() + TICK);
    loop {
        match select(Timer::at(next), rx.read(&mut buf)).await {
            Either::First(()) => {
                next = Instant::now() + TICK;
                zero.tick();
            }
            Either::Second(Ok(n)) => lines.push(buf.get(..n).unwrap_or_default(), |l| line(&mut zero, l)),
            Either::Second(Err(_)) => {}
        }
    }
}

/// One line from the cable: the bench, when built in, or the node.
fn line(zero: &mut node::Zero, text: &str) {
    #[cfg(feature = "bench")]
    if text == "#x bench" {
        return bench::run();
    }
    zero.line(text);
}
