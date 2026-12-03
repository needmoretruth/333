//! The screen module (the `screen` feature): the OLED, the BOOT button, and
//! the language pack if the board holds one.
//!
//! The default firmware has none of this and runs headless; `333-nano esp32 add
//! screen` writes the firmware built with it. What it draws is n333-zero's
//! (`views`), in English unless the computer put a language pack in
//! (`333-nano esp32 add ko`), which the board keeps beside its settings.

use crate::panel::Panel;
use esp_hal::gpio::Input;
use esp_hal::time::{Duration, Instant};
use n333_zero::lang::Pack;
use n333_zero::panel::Picture;
use n333_zero::settings::Screen as Choice;
use n333_zero::views::{self, Info, Language};

/// A press this long or longer changes the language (with a pack); a shorter
/// one the view.
const HOLD: Duration = Duration::from_millis(800);
/// Shorter is a bounce of the button's contact, not a press.
const BOUNCE: Duration = Duration::from_millis(30);

/// The screen, the button and the pack.
pub struct Screen {
    panel: Panel,
    picture: Picture,
    /// The BOOT button (GPIO0, low while pressed), which the main loop waits on.
    pub button: Input<'static>,
    pressed: Option<Instant>,
    pack: Option<Pack>,
}

impl Screen {
    /// The screen with the pack the board holds, if any.
    pub fn new(panel: Panel, button: Input<'static>, pack: Option<Pack>) -> Self {
        let mut s = Self { panel, picture: Picture::default(), button, pressed: None, pack: None };
        s.set_pack(pack);
        s
    }

    /// Uses `pack` from now on (none: English only).
    pub fn set_pack(&mut self, pack: Option<Pack>) {
        self.picture.set_glyphs(pack.as_ref().map(|p| p.glyphs.clone()).unwrap_or_default());
        self.pack = pack;
    }

    /// The pack's language, or `en` without one (for the status).
    pub fn pack_code(&self) -> &str {
        self.pack.as_ref().map_or("en", |p| p.code.as_str())
    }

    /// Whether a panel answered.
    pub fn is_there(&self) -> bool {
        self.panel.is_there()
    }

    /// Draws `info` as `choice` says and sends what changed.
    pub fn draw(&mut self, info: &Info, choice: Choice) {
        let pack = self.pack.as_ref().filter(|_| choice.language == Language::Pack);
        views::draw(&mut self.picture, info, choice.view, pack);
        self.panel.show(&self.picture);
    }

    /// The button went down (`true`) or up; true when `choice` changed: a press
    /// turns the view, a long one the language when there is a pack.
    pub fn press(&mut self, down: bool, choice: &mut Choice) -> bool {
        match (down, self.pressed) {
            (true, None) => self.pressed = Some(Instant::now()),
            (false, Some(at)) => {
                self.pressed = None;
                match at.elapsed() {
                    held if held >= HOLD && self.pack.is_some() => choice.language = choice.language.next(),
                    held if held >= BOUNCE => choice.view = choice.view.next(),
                    _ => return false,
                }
                return true;
            }
            _ => {}
        }
        false
    }
}
