//! Puts a look on and takes it off while the window is open. The app's own look is
//! always one key away, a new one goes back by itself unless it is kept, and one the
//! window closed under is not put on again by itself. What asks all this is drawn in
//! the app's own font and colours, whatever is worn.

use crate::catalog::{Lang, say, tr};
use crate::ui::fonts::plain;
use crate::ui::look::file::{self, Note, Worn};
use crate::ui::look::{Look, standard};
use crate::ui::tokens;
use egui::{Button, ColorImage, FontDefinitions, FontId, Frame, Key, Label, Margin, Modifiers, Panel, RichText, Stroke, Ui, vec2};
use std::path::{Path, PathBuf};

/// Seconds a look on trial stays without an answer.
const TRIAL: f64 = 20.0;
/// Seconds after which a look is one the window can be drawn in.
const PROVEN: f64 = 5.0;
/// Seconds between two looks at the files of a folder that is followed.
const EVERY: f64 = 0.4;
/// The file in the home that says a look is being put on.
const MARK: &str = "look-opening";
/// What opens the app's own look and brings the other back.
pub const KEY: &str = if cfg!(target_os = "macos") { "Cmd+Shift+L" } else { "Ctrl+Shift+L" };

/// What can be asked of the look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Wears the look of this folder and asks whether to keep it.
    Try(PathBuf),
    /// Keeps the look on trial.
    Keep,
    /// Puts the known look on, or the app's own.
    On(bool),
}

/// How the window opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// As the user left it.
    #[default]
    Saved,
    /// In the app's own look, this time.
    Own,
    /// In the look of a folder this time, followed as its files change.
    Once(PathBuf),
    /// The same, asking whether to keep it.
    Try(PathBuf),
}

/// The files of a folder as they were.
type Stamp = Vec<(PathBuf, u64, Option<std::time::SystemTime>)>;

/// A look to change to, whole.
pub struct Next {
    /// Its values.
    pub look: &'static Look,
    /// Its fonts and the app's.
    pub fonts: FontDefinitions,
    /// The pictures behind the pages.
    pub backs: [Option<ColorImage>; 2],
}

/// What is worn, and what is known of it.
pub struct Wardrobe {
    home: PathBuf,
    /// The folder of the known look, and whether it is worn.
    dir: Option<PathBuf>,
    on: bool,
    /// Whether the choice outlives the window.
    kept: bool,
    /// Whether the folder's files are followed.
    followed: bool,
    /// The look the user chose, and whether it is on.
    mine: Option<(bool, PathBuf)>,
    /// The look a plugin brings, and whether the plugin is being made: worn as long as
    /// the plugin is on, unless the user keeps another one while it is.
    brought: Option<(PathBuf, bool)>,
    /// The plugin's look the user's own was kept over.
    over: Option<PathBuf>,
    /// Whether the plugin's is the known look.
    plugins: bool,
    /// Whether the window was opened in a look for this time alone.
    only: bool,
    /// Whether the look came on trial.
    tried: bool,
    next: Option<Next>,
    /// Whether what is drawn is the look of `dir`.
    worn: bool,
    notes: Vec<Note>,
    closed: bool,
    stamp: Stamp,
    changing: Option<Stamp>,
    look_at: f64,
    /// Since when the look is on trial, and since when it is proven.
    trial: Option<f64>,
    put: Option<f64>,
}

impl Wardrobe {
    /// What the window opens in: `mine` is the folder the user chose and whether it is on.
    #[must_use]
    pub fn new(home: &Path, mine: Option<(bool, PathBuf)>, start: Start) -> Self {
        let (kept, followed, trial) = (start == Start::Saved, matches!(start, Start::Once(_) | Start::Try(_)), matches!(start, Start::Try(_)));
        let (on, dir) = match start {
            Start::Saved => mine.clone().map_or((false, None), |(on, dir)| (on, Some(dir))),
            Start::Own => (false, mine.clone().map(|(_, dir)| dir)),
            Start::Once(dir) | Start::Try(dir) => (true, Some(dir)),
        };
        let mut w = Self {
            home: home.into(),
            dir,
            on,
            kept,
            followed,
            mine,
            brought: None,
            over: None,
            plugins: false,
            only: !kept,
            tried: trial,
            next: None,
            worn: false,
            notes: Vec::new(),
            closed: false,
            stamp: Stamp::new(),
            changing: None,
            look_at: 0.0,
            trial: trial.then_some(f64::MAX),
            put: None,
        };
        // It closed while this look was being put on: not again by itself.
        if std::fs::remove_file(w.home.join(MARK)).is_ok() && w.kept && w.on {
            w.on = false;
            w.mine = w.saved();
            w.notes = vec![Note::plain("looks.stopped", &[KEY])];
        }
        if w.on {
            w.read();
        }
        w.next.get_or_insert_with(own_look);
        w
    }

    /// The plugin's look the user's own was kept over, as it was saved.
    #[must_use]
    pub fn over(mut self, over: Option<PathBuf>) -> Self {
        self.over = over;
        self
    }

    /// Follows the look a plugin brings, its folder and whether its files are being
    /// worked on. It is the one asked for last unless the user kept another over it.
    pub fn bring(&mut self, brought: Option<(PathBuf, bool)>) {
        if self.brought == brought {
            return;
        }
        if self.brought.is_some() && brought.is_none() {
            self.over = None;
        }
        self.brought = brought;
        // One worn this time alone stays, and one on trial waits for its answer.
        if !self.only && self.trial.is_none() {
            self.settle();
        }
    }

    /// Wears what is worn when nothing is on trial: the look of a plugin or the one the
    /// user keeps, else the app's own.
    fn settle(&mut self) {
        let plugin = self.brought.clone().filter(|(dir, _)| self.over.as_ref() != Some(dir));
        (self.trial, self.only, self.plugins) = (None, false, plugin.is_some());
        let known = plugin.map(|(dir, making)| (true, dir, making)).or_else(|| self.mine.clone().map(|(on, dir)| (on, dir, false)));
        match known {
            Some((true, dir, making)) => {
                let same = self.worn && self.dir.as_ref() == Some(&dir) && self.stamp == file::stamp(&dir);
                (self.dir, self.on, self.followed) = (Some(dir), true, making);
                (self.kept, self.tried) = (!self.plugins, false);
                if !same {
                    self.read();
                }
            }
            // The one that was tried can still be turned on.
            _ if self.tried => self.take_off(),
            other => {
                (self.dir, self.kept, self.followed) = (other.map(|(_, dir, _)| dir), true, false);
                self.take_off();
            }
        }
    }

    /// Goes to the app's own look.
    fn take_off(&mut self) {
        self.proven();
        self.notes.clear();
        (self.trial, self.on, self.worn) = (None, false, false);
        self.next = Some(own_look());
    }

    /// The user's choice is the known look, over whatever a plugin brings.
    fn chosen(&mut self) {
        self.mine = self.dir.clone().map(|dir| (self.on, dir));
        self.over = self.brought.as_ref().map(|(dir, _)| dir.clone());
        (self.kept, self.only, self.plugins, self.tried) = (true, false, false, false);
    }

    /// What is to be saved: the known folder and whether it is on.
    #[must_use]
    pub fn saved(&self) -> Option<(bool, PathBuf)> {
        self.dir.clone().filter(|_| self.kept).map(|dir| (self.on, dir))
    }

    /// The plugin's look that one was kept over, to be saved with it.
    #[must_use]
    pub fn saved_over(&self) -> Option<PathBuf> {
        self.over.clone()
    }

    /// The name of the known look and whether it is worn.
    #[must_use]
    pub fn known(&self) -> Option<(String, bool)> {
        // One a plugin brings is switched with the plugin.
        let dir = self.dir.as_ref().filter(|_| !self.plugins)?;
        // A look lies in the folder `look` of what brought it.
        let named = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
        let whole = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        let name = named(&whole).filter(|n| n != "look").or_else(|| whole.parent().and_then(named)).unwrap_or_default();
        Some((name, self.on))
    }

    /// Whether a look waits to be changed to.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.next.is_some()
    }

    /// The look to change to, once.
    pub fn take(&mut self) -> Option<Next> {
        self.next.take()
    }

    /// Reads the folder and gets its look ready; what is worn stays where there is none.
    fn read(&mut self) {
        let Some(dir) = &self.dir else { return };
        self.stamp = file::stamp(dir);
        self.closed = false;
        match file::read(dir) {
            Ok(Worn { look, fonts, backs, notes }) => {
                self.notes = notes;
                if self.kept && self.home.is_dir() {
                    let _ = std::fs::write(self.home.join(MARK), "");
                    self.put = Some(f64::MAX);
                }
                // A look is read once for each change of its files, and is a few kilobytes:
                // everything drawn may hold on to it.
                self.next = Some(Next { look: Box::leak(Box::new(look)), fonts, backs });
                self.worn = true;
            }
            Err(note) => {
                self.notes = vec![note];
                self.on = self.worn;
            }
        }
    }

    /// Carries out what was asked.
    pub fn ask(&mut self, ask: Ask) {
        match ask {
            Ask::Try(dir) => {
                (self.dir, self.on, self.kept, self.followed) = (Some(dir), true, false, true);
                (self.plugins, self.tried, self.trial) = (false, true, Some(f64::MAX));
                self.read();
            }
            Ask::Keep => {
                self.trial = None;
                self.chosen();
            }
            // Refused: back to what was worn before it.
            Ask::On(false) if self.trial.is_some() => self.settle(),
            Ask::On(on) => {
                self.on = on;
                if on {
                    // Turned on again after a trial, it is kept.
                    if self.tried {
                        self.chosen();
                    }
                    self.read();
                } else {
                    self.take_off();
                }
                if self.kept {
                    self.mine = self.saved();
                }
            }
        }
    }

    fn proven(&mut self) {
        if self.put.take().is_some() {
            let _ = std::fs::remove_file(self.home.join(MARK));
        }
    }

    /// Follows the clock and the files; seconds until it wants to again.
    pub fn pass(&mut self, now: f64) -> Option<f64> {
        // The clock starts with the first frame drawn in it.
        for since in [&mut self.trial, &mut self.put].into_iter().flatten() {
            *since = since.min(now);
        }
        if self.put.is_some_and(|since| now - since > PROVEN) {
            self.proven();
        }
        if self.trial.is_some_and(|since| now - since > TRIAL) {
            self.ask(Ask::On(false));
        }
        if self.followed && self.on && now >= self.look_at {
            self.look_at = now + EVERY;
            let stamp = self.dir.as_deref().map(file::stamp).unwrap_or_default();
            // Once two looks at it agree, whoever writes it is done.
            if stamp == self.stamp {
                self.changing = None;
            } else if self.changing.as_ref() == Some(&stamp) {
                self.changing = None;
                self.read();
            } else {
                self.changing = Some(stamp);
            }
        }
        if self.followed && self.on { Some(EVERY) } else { self.trial.or(self.put).map(|_| 1.0) }
    }

    /// The key that opens the app's own look from any other, and back.
    pub fn key(&mut self, ctx: &egui::Context) {
        if self.dir.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::L)) {
            self.ask(Ask::On(!self.on));
        }
    }

    /// The bar at the foot of the window while there is something to ask or to say.
    pub fn bar(&mut self, ui: &mut Ui, lang: Lang, dark: bool, now: f64) {
        let wrong: Vec<&Note> = self.notes.iter().filter(|n| n.wrong).collect();
        let first = wrong.first().filter(|_| !self.closed).map(|n| n.say(lang));
        if self.trial.is_none() && first.is_none() {
            return;
        }
        let t = standard().tokens(dark);
        let mut lines = Vec::new();
        if let Some(since) = self.trial {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "seconds left of a few")]
            let left = (TRIAL - (now - since)).clamp(0.0, TRIAL).ceil() as u32;
            lines.push((tr(lang, "looks.keep").to_string(), t.ink));
            lines.push((say(lang, "looks.back_in", &[&left.to_string()]), t.dim));
        }
        if let Some(first) = first {
            let more = wrong.len() - 1;
            lines.push((if more > 0 { format!("{first} {}", say(lang, "looks.more", &[&more.to_string()])) } else { first }, t.ink));
        }
        let presses: &[(&str, Press)] = match (self.trial.is_some(), self.on) {
            (true, _) => &[("looks.yes", Press::Keep), ("looks.no", Press::Own)],
            (false, true) => &[("looks.own", Press::Own), ("looks.close", Press::Close)],
            (false, false) => &[("looks.close", Press::Close)],
        };
        let mut pressed = None;
        let frame = Frame::new().fill(t.raised).stroke(Stroke::new(1.0, t.edge)).inner_margin(Margin::symmetric(tokens::PAGE, 12));
        Panel::bottom("look-bar").frame(frame).resizable(false).show_separator_line(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            for (text, ink) in lines {
                ui.add(Label::new(RichText::new(text).font(FontId::new(15.0, plain())).color(ink)).wrap().selectable(false));
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (key, press) in presses {
                    let words = RichText::new(tr(lang, key)).font(FontId::new(15.0, plain())).color(t.ink);
                    let button = Button::new(words).fill(t.surface).stroke(Stroke::new(1.0, t.control)).corner_radius(10).min_size(vec2(88.0, 44.0));
                    if ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        pressed = Some(*press);
                    }
                }
            });
        });
        match pressed {
            Some(Press::Keep) => self.ask(Ask::Keep),
            Some(Press::Own) => self.ask(Ask::On(false)),
            Some(Press::Close) => self.closed = true,
            None => {}
        }
    }
}

impl Drop for Wardrobe {
    /// Closed by the user, not by the look.
    fn drop(&mut self) {
        self.proven();
    }
}

#[derive(Clone, Copy)]
enum Press {
    Keep,
    Own,
    Close,
}

fn own_look() -> Next {
    let own = file::standard();
    Next { look: standard(), fonts: own.fonts, backs: own.backs }
}

/// Says in `lang` what there is to say of the look in `dir`; whether nothing in it is wrong.
#[must_use]
pub fn checked(dir: &Path, lang: Lang) -> (Vec<String>, bool) {
    match file::read(dir) {
        Ok(worn) => {
            let fine = worn.notes.iter().all(|n| !n.wrong);
            let mut lines: Vec<String> = worn.notes.iter().filter(|n| n.wrong).map(|n| n.say(lang)).collect();
            // To leave a value out is allowed: all of them are one line.
            let left: Vec<&str> = worn.notes.iter().filter(|n| !n.wrong).flat_map(file::Note::about).collect();
            if !left.is_empty() {
                lines.push(say(lang, "looks.left", &[&left.join(", ")]).replace(crate::catalog::NO_BREAK, " "));
            }
            lines.push(tr(lang, if fine { "looks.fine" } else { "looks.mended" }).into());
            (lines, fine)
        }
        Err(note) => (vec![note.say(lang)], false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("n333-wear-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        dir
    }

    #[test]
    fn a_look_goes_back_unless_it_is_kept() {
        let (home, dir) = (folder("home"), folder("look"));
        assert!(std::fs::write(dir.join("look.toml"), "format = 1\n[size]\ntext = 18\n").is_ok());
        let mut w = Wardrobe::new(&home, None, Start::Saved);
        assert_eq!((w.take().map(|n| n.look == standard()), w.saved()), (Some(true), None));
        w.ask(Ask::Try(dir.clone()));
        assert_eq!((w.take().map(|n| n.look.text), w.saved()), (Some(18.0), None));
        w.pass(100.0);
        w.pass(119.0);
        assert!(w.take().is_none() && w.known().is_some_and(|(_, on)| on));
        w.pass(121.0);
        assert_eq!((w.ready(), w.take().map(|n| n.look == standard()), w.saved()), (true, Some(true), None));
        // Turned on again it was chosen.
        w.ask(Ask::On(true));
        assert_eq!(w.saved(), Some((true, dir.clone())));
        w.ask(Ask::Try(dir.clone()));
        w.ask(Ask::Keep);
        assert_eq!(w.saved(), Some((true, dir.clone())));
        // A file in the middle of being written changes nothing yet.
        w.take();
        w.pass(200.0);
        assert!(std::fs::write(dir.join("look.toml"), "format = 1\n[size]\ntext = 20.5\n").is_ok());
        w.pass(201.0);
        assert!(w.take().is_none());
        w.pass(202.0);
        assert_eq!(w.take().map(|n| n.look.text), Some(20.5));
        // One that is no TOML leaves on what is worn, and says so.
        assert!(std::fs::write(dir.join("look.toml"), "format = = 1").is_ok());
        w.pass(203.0);
        w.pass(204.0);
        assert!(w.take().is_none() && w.notes.iter().any(|n| n.wrong));
        for d in [home, dir] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_plugins_look_is_worn_as_long_as_it_is_on() {
        let (home, one, two) = (folder("home3"), folder("look3"), folder("look4"));
        assert!(std::fs::write(one.join("look.toml"), "format = 1\n[size]\ntext = 18\n").is_ok());
        assert!(std::fs::write(two.join("look.toml"), "format = 1\n[size]\ntext = 20\n").is_ok());
        let text = |w: &mut Wardrobe| w.take().map(|n| n.look.text);
        let saved = (true, one.clone());
        let mut w = Wardrobe::new(&home, Some(saved.clone()), Start::Saved);
        assert_eq!(text(&mut w), Some(18.0));
        w.bring(Some((two.clone(), false)));
        assert_eq!((text(&mut w), w.saved(), w.known()), (Some(20.0), None, None));
        w.bring(Some((two.clone(), false)));
        assert_eq!(text(&mut w), None, "read once");
        w.bring(None);
        assert_eq!((text(&mut w), w.saved()), (Some(18.0), Some(saved)));
        let mut w = Wardrobe::new(&home, None, Start::Saved);
        w.bring(Some((two.clone(), false)));
        w.bring(None);
        assert_eq!(w.take().map(|n| n.look == standard()), Some(true));
        // A window opened in one look stays in it.
        let mut w = Wardrobe::new(&home, None, Start::Own);
        w.take();
        w.bring(Some((two.clone(), false)));
        assert_eq!(text(&mut w), None);
        for d in [home, one, two] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_look_that_is_refused_goes_back_to_the_one_worn_before() {
        let home = folder("home4");
        let look = |name: &str, text: &str| {
            let dir = folder(name);
            assert!(std::fs::write(dir.join("look.toml"), format!("format = 1\n[size]\ntext = {text}\n")).is_ok());
            dir
        };
        let (mine, plugins, new) = (look("mine", "17"), look("plugins", "18"), look("new", "19"));
        let text = |w: &mut Wardrobe| w.take().map(|n| n.look.text);
        // The user's own.
        let mut w = Wardrobe::new(&home, Some((true, mine.clone())), Start::Saved);
        w.take();
        w.ask(Ask::Try(new.clone()));
        assert_eq!(text(&mut w), Some(19.0));
        w.ask(Ask::On(false));
        assert_eq!((text(&mut w), w.saved()), (Some(17.0), Some((true, mine.clone()))));
        // A plugin's, asked for last; nobody answers.
        w.bring(Some((plugins.clone(), false)));
        assert_eq!((text(&mut w), w.saved(), w.known()), (Some(18.0), None, None));
        w.ask(Ask::Try(new.clone()));
        w.take();
        w.pass(1.0);
        w.pass(22.0);
        assert_eq!((text(&mut w), w.saved(), w.known()), (Some(18.0), None, None));
        // Kept, it is over the plugin's, now and when the window opens again.
        w.ask(Ask::Try(new.clone()));
        w.ask(Ask::Keep);
        w.take();
        assert_eq!((w.saved(), w.saved_over()), (Some((true, new.clone())), Some(plugins.clone())));
        let mut w = Wardrobe::new(&home, w.saved(), Start::Saved).over(w.saved_over());
        w.take();
        w.bring(Some((plugins.clone(), false)));
        assert_eq!((text(&mut w), w.known().map(|k| k.1)), (None, Some(true)));
        // The plugin installed once more is asked for last.
        w.bring(None);
        w.bring(Some((plugins.clone(), false)));
        assert_eq!(text(&mut w), Some(18.0));
        // Opened on trial from the command line.
        let mut w = Wardrobe::new(&home, Some((true, mine.clone())), Start::Try(new.clone()));
        w.bring(Some((plugins.clone(), false)));
        assert_eq!(text(&mut w), Some(19.0));
        w.ask(Ask::On(false));
        assert_eq!(text(&mut w), Some(18.0));
        for d in [home, mine, plugins, new] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_look_the_window_closed_under_is_not_put_on_again() {
        let (home, dir) = (folder("home2"), folder("look2"));
        assert!(std::fs::write(dir.join("look.toml"), "format = 1\n[size]\ntext = 18\n").is_ok());
        let saved = Some((true, dir.clone()));
        let w = Wardrobe::new(&home, saved.clone(), Start::Saved);
        assert!(home.join(MARK).exists());
        // Gone without a word, as when the toolkit stops the program.
        std::mem::forget(w);
        let mut w = Wardrobe::new(&home, saved.clone(), Start::Saved);
        assert_eq!(w.take().map(|n| n.look == standard()), Some(true));
        assert_eq!(w.saved(), Some((false, dir.clone())));
        drop(Wardrobe::new(&home, saved, Start::Saved));
        assert!(!home.join(MARK).exists(), "closed by the user");
        for d in [home, dir] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
