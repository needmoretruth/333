//! The screen module (the `screen` feature): the OLED, the BOOT button, and
//! the language pack if the board holds one. It runs on the second core
//! ([`crate::front`]): the node hands it a [`Shot`] of itself twice a second and
//! the flames move whatever the node does.
//!
//! The default firmware has none of this and runs headless; `333-nano esp32 add
//! screen` writes the firmware built with it. What it draws is n333-zero's
//! (`views`), in English unless the computer put a language pack in
//! (`333-nano esp32 add ko`), which the board keeps beside its settings.

use crate::panel::Panel;
use alloc::string::String;
use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, Ordering};
use embassy_futures::select::{Either3, select3};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use esp_hal::gpio::{Input, InputConfig, Pull};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::peripherals::{GPIO0, GPIO8, GPIO9, I2C0};
use n333_zero::lang::Pack;
use n333_zero::panel::Picture;
use n333_zero::settings::Screen as Choice;
use n333_zero::views::{self, Info, Language, Pc, Phase};

/// A press this long or longer changes the language (with a pack); a shorter
/// one the view.
const HOLD: Duration = Duration::from_millis(800);
/// Shorter is a bounce of the button's contact, not a press.
const BOUNCE: Duration = Duration::from_millis(30);
/// Between two pictures: the flames change every 130 ms.
const FRAME: Duration = Duration::from_millis(65);
/// How long the picture for a write stays when none follows.
const WRITE: Duration = Duration::from_secs(20);

/// The node as the screen shows it.
#[derive(Clone)]
pub struct Shot {
    pub phase: Phase,
    pub wifi: Option<bool>,
    pub glance: n333_zero::board::Glance,
    pub watched: (usize, usize),
    pub identity: String,
    pub threes: u8,
    pub build: &'static str,
    pub free: (usize, usize),
    /// When it was taken: the round goes on while the node works.
    pub at: Instant,
}

/// The language pack and the choice of view and language, from the settings.
type Set = (Option<Pack>, Choice);
type Shared<T> = Mutex<CriticalSectionRawMutex, RefCell<T>>;

static SHOT: Shared<Option<Shot>> = Mutex::new(RefCell::new(None));
/// What the node's core sets; what the button chose, to be kept.
static SET: Signal<CriticalSectionRawMutex, Set> = Signal::new();
pub static CHOSEN: Signal<CriticalSectionRawMutex, Choice> = Signal::new();
static WRITING: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static WRITTEN: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static THERE: AtomicBool = AtomicBool::new(false);

/// The parts of the chip the screen has.
pub struct Pins {
    pub i2c: I2C0<'static>,
    pub sda: GPIO8<'static>,
    pub scl: GPIO9<'static>,
    pub button: GPIO0<'static>,
}

/// Shows `shot` from now on.
pub fn show(shot: Shot) {
    SHOT.lock(|s| *s.borrow_mut() = Some(shot));
}

/// Uses `pack` (none: English only) and `choice` from now on.
pub fn set(pack: Option<Pack>, choice: Choice) {
    SET.signal((pack, choice));
}

/// Whether a panel answered.
pub fn is_there() -> bool {
    THERE.load(Ordering::Relaxed)
}

/// Shows that the firmware is about to be written; back once the panel has it,
/// for it keeps that picture until the new firmware starts.
pub async fn writing() {
    WRITTEN.reset();
    WRITING.signal(());
    let _ = with_timeout(Duration::from_millis(400), WRITTEN.wait()).await;
}

/// The screen: a picture every [`FRAME`], and the button.
#[embassy_executor::task]
pub async fn run(pins: Pins, set: Set) {
    let i2c = I2c::new(pins.i2c, I2cConfig::default().with_frequency(esp_hal::time::Rate::from_khz(400)));
    let mut panel = Panel::new(i2c.ok().map(|bus| bus.with_sda(pins.sda).with_scl(pins.scl).into_async()));
    let mut button = Input::new(pins.button, InputConfig::default().with_pull(Pull::Up));
    let (mut picture, (mut pack, mut choice)) = (Picture::default(), set);
    let glyphs = |pack: &Option<Pack>| pack.as_ref().map(|p| p.glyphs.clone()).unwrap_or_default();
    picture.set_glyphs(glyphs(&pack));
    let (mut pressed, mut writing): (Option<Instant>, Option<Instant>) = (None, None);
    let (mut frame, mut framed) = (0, Instant::MIN);
    let mut next = Instant::now();
    loop {
        match select3(Timer::at(next), button.wait_for_any_edge(), WRITING.wait()).await {
            Either3::First(()) => next = Instant::now() + FRAME,
            Either3::Second(()) => {
                let before = choice;
                match (button.is_low(), pressed) {
                    (true, None) => pressed = Some(Instant::now()),
                    (false, Some(at)) => {
                        pressed = None;
                        match at.elapsed() {
                            held if held >= HOLD && pack.is_some() => choice.language = choice.language.next(),
                            held if held >= BOUNCE => choice.view = choice.view.next(),
                            _ => {}
                        }
                    }
                    _ => {}
                }
                if choice == before {
                    continue;
                }
                CHOSEN.signal(choice);
            }
            Either3::Third(()) => writing = Some(Instant::now()),
        }
        if let Some((p, c)) = SET.try_take() {
            (pack, choice) = (p, c);
            picture.set_glyphs(glyphs(&pack));
        }
        let now = crate::front::frame();
        if now != frame {
            (frame, framed) = (now, Instant::now());
        }
        let Some(shot) = SHOT.lock(|s| s.borrow().clone()) else { continue };
        let pc = match () {
            () if framed == Instant::MIN || framed.elapsed() > Duration::from_millis(500) => Pc::Away,
            () if crate::front::talking() => Pc::Talking,
            () => Pc::Plugged,
        };
        let (into, net) = shot.glance.into_epoch;
        let info = Info {
            now_ms: Instant::now().as_millis(),
            phase: if writing.is_some_and(|at| at.elapsed() < WRITE) { Phase::Writing } else { shot.phase },
            pc,
            wifi: shot.wifi,
            neighbours: shot.glance.neighbours,
            believers: shot.glance.believers,
            praying: shot.glance.praying,
            watched: shot.watched,
            epoch: shot.glance.epoch,
            into_epoch: ((into + shot.at.elapsed().as_secs()).min(net), net),
            identity: &shot.identity,
            threes: shot.threes,
            build: shot.build,
            free: shot.free,
        };
        let words = pack.as_ref().filter(|_| choice.language == Language::Pack);
        views::draw(&mut picture, &info, choice.view, words);
        panel.show(&picture).await;
        THERE.store(panel.is_there(), Ordering::Relaxed);
        if info.phase == Phase::Writing {
            WRITTEN.signal(());
        }
    }
}
