//! 333 nano zero: the 333 v3 node on an ESP32-S3.
//!
//! The chip's parts and nothing else: the heap (8 MB of PSRAM first, as on
//! OfflineCoin's board), the flash, the USB cable and the clock; with the
//! `screen` feature (the screen module) also the OLED and the BOOT button. The
//! cable's lines and the screen have the second core to themselves (`front`), so
//! both go on while the node works. The node is n333-zero's [`n333_zero::board::Board`] around the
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
mod front;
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
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::rng::{Rng, TrngSource};
use esp_hal::system::Stack;
use esp_hal::timer::timg::TimerGroup;
use esp_storage::FlashStorage;
use static_cell::StaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

/// The second core's stack: a picture and its words are drawn on it.
static FRONT_STACK: StaticCell<Stack<16384>> = StaticCell::new();
static FRONT: StaticCell<esp_rtos::embassy::Executor> = StaticCell::new();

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
    // The second core stops while the flash is written: its code runs from it.
    let (store, region) = store::Store::new(FlashStorage::new(peripherals.FLASH).multicore_auto_park());
    let mut zero = node::Zero::new(store, region, Rng::new());
    let usb = peripherals.USB_DEVICE;
    #[cfg(feature = "screen")]
    let (pins, set) = (screen::Pins { i2c: peripherals.I2C0, sda: peripherals.GPIO8, scl: peripherals.GPIO9, button: peripherals.GPIO0 }, zero.screen_set());
    esp_rtos::start_second_core(peripherals.CPU_CTRL, peripherals.FROM_CPU_INTR1, FRONT_STACK.init(Stack::new()), move || {
        FRONT.init(esp_rtos::embassy::Executor::new()).run(|spawner| {
            spawner.spawn(front::read(usb).unwrap());
            #[cfg(feature = "screen")]
            spawner.spawn(screen::run(pins, set).unwrap());
        })
    });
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
    let mut next = Instant::now() + TICK;
    loop {
        let network = async {
            match &wake {
                Some(w) => w.wait().await,
                None => core::future::pending().await,
            }
        };
        match select4(Timer::at(next), front::LINES.receive(), chosen(), network).await {
            Either4::First(()) => {
                next = Instant::now() + TICK;
                zero.tick();
                zero.draw();
            }
            Either4::Second(text) => line(&mut zero, &text),
            Either4::Third(choice) => zero.chose(choice),
            Either4::Fourth(()) => zero.network(),
        }
    }
}

/// What the board's button chose; never without the screen module, which is
/// what the button is for.
async fn chosen() -> n333_zero::settings::Screen {
    #[cfg(feature = "screen")]
    return screen::CHOSEN.wait().await;
    #[cfg(not(feature = "screen"))]
    core::future::pending().await
}

/// One line from the cable: the bench, when built in, or the node.
fn line(zero: &mut node::Zero, text: &str) {
    #[cfg(feature = "bench")]
    if text == "#x bench" {
        return bench::run();
    }
    zero.line(text);
}
