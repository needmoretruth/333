//! The window: reads the link's snapshot each frame, draws the screen, hands
//! the user's orders to the link, and keeps the window's own choices.

use crate::link::{Link, Snapshot};
use crate::prefs::Prefs;
use crate::screen::draft::Draft;
use crate::screen::{self, Cx};
use crate::ui::fonts;
use crate::ui::theme::{apply, tokens_for};
use crate::ui::tokens::{self, Tokens};
use egui::{CentralPanel, Frame, Margin, Panel, ScrollArea, Ui};
use std::path::PathBuf;
use std::time::Duration;

/// The window's state between frames.
pub struct App {
    link: Link,
    prefs: Prefs,
    prefs_path: PathBuf,
    home: PathBuf,
    tokens: Tokens,
    applied: Option<bool>,
    fonts_set: bool,
    /// The expert fields, and the saved settings they started from.
    draft: Draft,
    draft_base: Draft,
    /// The state code last drawn and when it changed (for the ring).
    ring: (Option<u8>, f64),
    /// Whether the window still has to fit its height to the basic screen,
    /// and the content height last seen with the time it was first seen.
    fit: bool,
    fit_seen: (f32, f64),
    /// Where the machine appears to be, read once.
    guess: Option<crate::country::Guess>,
    /// Whether the window has drawn itself.
    opened: bool,
}

impl App {
    /// A window on `link` for the node at `home`.
    #[must_use]
    pub fn new(link: Link, home: PathBuf, prefs: Prefs, fit: bool) -> Self {
        let empty = Draft::of(&n333_run_std::Settings::default(), "");
        Self {
            link,
            prefs,
            prefs_path: Prefs::path(&home),
            home,
            tokens: tokens::light(),
            applied: None,
            fonts_set: false,
            draft: empty.clone(),
            draft_base: empty,
            ring: (None, f64::MIN),
            fit,
            fit_seen: (0.0, 0.0),
            guess: crate::country::guess(),
            opened: false,
        }
    }

    fn theme(&mut self, ctx: &egui::Context) {
        self.tokens = tokens_for(ctx, self.prefs.theme);
        if self.applied != Some(self.tokens.dark) {
            self.applied = Some(self.tokens.dark);
            apply(ctx, &self.tokens);
        }
    }

    /// Follows the saved settings while the user has not edited the fields.
    fn follow(&mut self, snap: &Snapshot) {
        let saved = Draft::of(&snap.settings, &snap.contacts);
        if saved != self.draft_base {
            if self.draft == self.draft_base {
                self.draft = saved.clone();
            }
            self.draft_base = saved;
        }
    }

    /// How far the ring has grown, while it grows.
    fn ring(&mut self, now: f64, snap: &Snapshot) -> Option<f32> {
        let code = screen::state_code(snap);
        if self.ring.0 != Some(code) {
            // No ring for the first state drawn: nothing changed yet.
            self.ring.1 = if self.ring.0.is_some() { now } else { f64::MIN };
            self.ring.0 = Some(code);
        }
        let r = (now - self.ring.1) / tokens::RING_SECONDS;
        #[allow(clippy::cast_possible_truncation, reason = "a fraction for drawing")]
        (0.0..1.0).contains(&r).then_some(r as f32)
    }

    /// Fits the window's height to the basic screen once its content has held
    /// the same height for a second and a half with the node's state in it
    /// (the first answers fill the modules and lines in over a few frames).
    fn fit_height(&mut self, ctx: &egui::Context, height: f32, answered: bool) {
        if !self.fit || !answered || self.prefs.expert {
            return;
        }
        let now = ctx.input(|i| i.time);
        if (height - self.fit_seen.0).abs() > 0.5 {
            self.fit_seen = (height, now);
        } else if now - self.fit_seen.1 >= 1.5 {
            self.fit = false;
            // Never past the screen, whose bars take some of it: what stands at the
            // window's foot would be out of sight.
            let room = ctx.input(|i| {
                let v = i.viewport();
                let below = v.outer_rect.map_or(0.0, |w| w.top()) + 60.0;
                v.monitor_size.map_or(f32::INFINITY, |m| (m.y * 0.86).min(m.y - below))
            });
            let height = height.min(room.max(ctx.content_rect().height()));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(ctx.content_rect().width(), height)));
        }
    }

    /// Sends the user's orders to the link and keeps the window's own choices.
    fn hand_on(&mut self, orders: Vec<crate::link::Order>, expert: bool, new_lang: Option<crate::catalog::Lang>, new_theme: Option<crate::ui::theme::Theme>) {
        for o in orders {
            self.link.send(o);
        }
        let mut changed = expert != self.prefs.expert;
        self.prefs.expert = expert;
        if let Some(l) = new_lang {
            self.prefs.lang = l;
            changed = true;
        }
        if let Some(theme) = new_theme {
            self.prefs.theme = theme;
            changed = true;
        }
        if changed {
            let _ = self.prefs.save(&self.prefs_path);
        }
    }
}

impl App {
    /// A change of version passes from one window to the next: this one, drawn once,
    /// says it runs, and closes when the one it opened has said so.
    fn change_over(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        if !self.opened {
            self.opened = true;
            if self.home.is_dir() {
                let _ = n333_modkit::update::Note::Opened.write(&self.home, crate::update::VERSION);
            }
        }
        if snap.update.stage == Some(crate::update::Stage::Leave) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // New fonts apply from the next frame, and the first frame has none to draw with.
        if !self.fonts_set {
            self.fonts_set = true;
            ctx.set_fonts(fonts::definitions());
            ctx.request_repaint();
            return;
        }
        self.theme(&ctx);
        let t = self.tokens;
        let snap = self.link.snapshot();
        self.follow(&snap);
        let ring = self.ring(ctx.input(|i| i.time), &snap);
        let mut expert = self.prefs.expert;
        let mut cx = Cx {
            lang: self.prefs.lang,
            t,
            snap: &snap,
            expert: &mut expert,
            new_lang: None,
            new_theme: None,
            draft: &mut self.draft,
            home: &self.home,
            orders: Vec::new(),
            ring,
            guess: self.guess.as_ref(),
        };
        let page = Margin { left: tokens::PAGE, right: tokens::PAGE, top: 0, bottom: 0 };
        if screen::has_foot(&cx) {
            let foot = Frame::new().fill(t.raised).inner_margin(Margin { left: tokens::PAGE, right: tokens::PAGE, top: 8, bottom: 12 });
            Panel::bottom("foot").frame(foot).show_separator_line(false).show(ui, |ui| screen::foot(ui, &mut cx));
        }
        screen::update::panel(ui, &mut cx);
        let shown = CentralPanel::default().frame(Frame::new().fill(t.ground)).show(ui, |ui| {
            let shown = ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                // The mark's light at the top left, scrolling away with the page as on the sites.
                crate::ui::face::page_light(ui.painter(), ui.max_rect().min, ui.max_rect().width(), &t);
                Frame::new().inner_margin(page).show(ui, |ui| screen::draw(ui, &mut cx));
            });
            shown.content_size.y.ceil()
        });
        let (orders, new_lang, new_theme) = (std::mem::take(&mut cx.orders), cx.new_lang, cx.new_theme);
        self.fit_height(&ctx, shown.inner, snap.status.is_some());
        self.hand_on(orders, expert, new_lang, new_theme);
        self.change_over(&ctx, &snap);
        if ring.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
}
