//! 333 nano zero: the 333 v2 node on an ESP32-S3.
//!
//! The chip's parts and nothing else: the heap (8 MB of PSRAM first, as on
//! OfflineCoin's board), the flash, the USB cable and the clock; with the
//! `screen` feature (the screen module) also the OLED and the BOOT button. The node is n333-zero's [`n333_zero::board::Board`] around the
//! same engine `333-nano` runs; `node` routes the cable's lines to it.
//!
//! The cable carries both the board's log and its messages (n333-zero's
//! `cable`): the computer's `333-nano esp32` puts the settings, the identity
//! and the Wi-Fi in over it. Once the Wi-Fi is in, the board joins it, takes
//! the time from its time servers and dials other nodes itself (`net`), so it
//! runs with no computer beside it; a board set to dial over the cable has its
//! connections carried there instead.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(feature = "bench")]
mod bench;
mod chip;
mod idle;
mod net;
mod node;
#[cfg(feature = "screen")]
mod panel;
mod report;
#[cfg(feature = "screen")]
mod screen;
mod store;
mod time;

use embassy_futures::select::{Either4, select4};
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
async fn main(spawner: embassy_executor::Spawner) -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    // PSRAM first, so the node's memory lands there and internal memory stays
    // free for the radio (OfflineCoin's order); then the reclaimed RAM the ROM
    // bootloader used, and a little more for what must be internal.
    esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram);
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    esp_alloc::heap_allocator!(size: 64 * 1024);
    let timers = TimerGroup::new(peripherals.TIMG0);
    #[cfg(not(feature = "bench"))]
    esp_rtos::start(timers.timer0, peripherals.FROM_CPU_INTR0);
    #[cfg(feature = "bench")]
    esp_rtos::start_with_idle_hook(timers.timer0, peripherals.FROM_CPU_INTR0, idle::hook);
    // Held for the whole run: the ADC's noise is what makes the generator random.
    let _entropy = TrngSource::new(peripherals.RNG, peripherals.ADC1);
    let (store, region) = store::Store::new(FlashStorage::new(peripherals.FLASH));
    let (mut rx, _tx) = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async().split();
    #[cfg(feature = "screen")]
    let screen = {
        use esp_hal::gpio::{Input, InputConfig, Pull};
        use esp_hal::i2c::master::{Config as I2cConfig, I2c};
        let i2c = I2c::new(peripherals.I2C0, I2cConfig::default().with_frequency(esp_hal::time::Rate::from_khz(400)));
        let (sda, scl) = (peripherals.GPIO8, peripherals.GPIO9);
        let panel = panel::Panel::new(i2c.ok().map(|bus| bus.with_sda(sda).with_scl(scl)));
        let button = Input::new(peripherals.GPIO0, InputConfig::default().with_pull(Pull::Up));
        screen::Screen::new(panel, button, store.pack())
    };
    #[rustfmt::skip]
    let mut zero = node::Zero::new(store, region, Rng::new(), #[cfg(feature = "screen")] screen);
    zero.hello();
    // Wi-Fi when the computer put one in: the board's connections go over it
    // when its network says `via wifi`, and the clock comes from its servers.
    let wifi = zero.settings().wifi.clone();
    let wake = wifi.and_then(|w| net::start(spawner, peripherals.WIFI, &w, u64::from(Rng::new().random()) << 32 | u64::from(Rng::new().random()))).map(|net| {
        let wake = net.wake();
        zero.set_net(net);
        wake
    });
    if zero.settings().wifi.is_some() && wake.is_none() {
        esp_println::println!("zero: Wi-Fi did not start");
    }
    zero.draw();
    let (mut lines, mut buf, mut next, mut ticks) = (Lines::default(), [0u8; 512], Instant::now() + TICK, 0u32);
    loop {
        let network = async {
            match &wake {
                Some(w) => w.wait().await,
                None => core::future::pending().await,
            }
        };
        match select4(Timer::at(next), rx.read(&mut buf), zero.button(), network).await {
            Either4::First(()) => {
                next = Instant::now() + TICK;
                zero.tick();
                ticks = ticks.wrapping_add(1);
                if ticks % 2 == 0 {
                    zero.draw();
                }
            }
            Either4::Second(Ok(n)) => lines.push(buf.get(..n).unwrap_or_default(), |l| line(&mut zero, l)),
            Either4::Second(Err(_)) => {}
            Either4::Third(down) => zero.press(down),
            Either4::Fourth(()) => zero.network(),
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
