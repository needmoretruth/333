//! The window: reads the link's snapshot each frame, draws the screen, hands
//! the user's orders to the link, and keeps the window's own choices.

use crate::link::{Link, Snapshot};
use crate::prefs::Prefs;
use crate::screen::draft::Draft;
use crate::screen::{self, Cx};
use crate::ui::fonts;
use crate::ui::look::{Fill, Look};
use crate::ui::theme::{apply, tokens_for};
use crate::ui::tokens::{self, Tokens};
use egui::{CentralPanel, Frame, Margin, Panel, ScrollArea, Ui};
use std::path::PathBuf;
use std::time::Duration;

/// The window's state between frames.
pub struct App {
    link: Link,
    look: &'static Look,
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
    /// What the first screen keeps between frames.
    scene: screen::home::Scene,
    /// Where the machine appears to be, read once.
    guess: Option<crate::country::Guess>,
    /// Whether the window has drawn itself.
    opened: bool,
}

impl App {
    /// A window on `link` for the node at `home`, drawn in `look`.
    #[must_use]
    pub fn new(link: Link, home: PathBuf, prefs: Prefs, look: &'static Look) -> Self {
        let empty = Draft::of(&n333_run_std::Settings::default(), "");
        crate::motion::ask();
        Self {
            link,
            look,
            prefs,
            prefs_path: Prefs::path(&home),
            home,
            tokens: look.tokens(false),
            applied: None,
            fonts_set: false,
            draft: empty.clone(),
            draft_base: empty,
            ring: (None, f64::MIN),
            scene: screen::home::Scene::default(),
            guess: crate::country::guess(),
            opened: false,
        }
    }

    fn theme(&mut self, ctx: &egui::Context) {
        self.tokens = tokens_for(ctx, self.look, self.prefs.theme);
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

    /// Sends the user's orders to the link and keeps the window's own choices.
    fn hand_on(
        &mut self,
        orders: Vec<crate::link::Order>,
        (expert, mine): (bool, bool),
        new_lang: Option<crate::catalog::Lang>,
        new_theme: Option<crate::ui::theme::Theme>,
    ) {
        for o in orders {
            self.link.send(o);
        }
        let mut changed = (expert, mine) != (self.prefs.expert, self.prefs.mine);
        (self.prefs.expert, self.prefs.mine) = (expert, mine);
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

/// The window of the first screen, a page, or the manual over them.
fn window(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let side = screen::side(ui.available_width());
    let page = Margin { left: side, right: side, top: 0, bottom: 0 };
    // The picture stands in the dark, its own light in the middle.
    let reading = screen::manual::reading(ui.ctx());
    let picture = !reading && screen::on_picture(ui, cx);
    let aside = screen::around(ui, cx);
    let foot = screen::has_foot(ui, cx) && !reading;
    if foot {
        let foot = Frame::new().fill(t.raised).inner_margin(Margin { left: tokens::PAGE, right: tokens::PAGE, top: 8, bottom: 12 });
        Panel::bottom("foot").frame(foot).show_separator_line(false).show(ui, |ui| screen::foot(ui, cx));
    }
    let ground = if picture { screen::home::ground(&t) } else { t.ground };
    screen::update::panel(ui, cx, ground);
    CentralPanel::default().frame(Frame::new().fill(ground)).show(ui, |ui| {
        let corner = ui.max_rect().min;
        if aside > 0.0 {
            screen::aside(ui, cx, corner);
        }
        // The picture goes on behind the ways beside it; a page begins after them.
        let from = if picture { 0.0 } else { aside };
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect().with_min_x(corner.x + from)));
        let ui = &mut ui;
        // The manual has a scroll of its own, so the page behind it stays where it was.
        if reading {
            screen::manual::window(ui, cx);
            return;
        }
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            // The mark's light at the top left, scrolling away with the page as on the sites.
            if !picture && t.look.fill == Fill::Facets {
                crate::ui::face::page_light(ui.painter(), ui.max_rect().min, ui.max_rect().width(), &t);
            }
            Frame::new().inner_margin(page).show(ui, |ui| screen::draw(ui, cx));
        });
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // New fonts apply from the next frame, and the first frame has none to draw with.
        if !self.fonts_set {
            self.fonts_set = true;
            ctx.set_fonts(fonts::definitions(self.look));
            ctx.request_repaint();
            return;
        }
        self.theme(&ctx);
        let t = self.tokens;
        let snap = self.link.snapshot();
        self.follow(&snap);
        let ring = self.ring(ctx.input(|i| i.time), &snap);
        let (mut expert, mut mine) = (self.prefs.expert, self.prefs.mine);
        let mut cx = Cx {
            lang: self.prefs.lang,
            t,
            snap: &snap,
            expert: &mut expert,
            mine: &mut mine,
            scene: &mut self.scene,
            new_lang: None,
            new_theme: None,
            draft: &mut self.draft,
            home: &self.home,
            orders: Vec::new(),
            ring,
            guess: self.guess.as_ref(),
        };
        window(ui, &mut cx);
        let (orders, new_lang, new_theme) = (std::mem::take(&mut cx.orders), cx.new_lang, cx.new_theme);
        self.hand_on(orders, (expert, mine), new_lang, new_theme);
        self.change_over(&ctx, &snap);
        if ring.is_some() {
            ctx.request_repaint();
        } else {
            // The link asks for a frame when something changed; this one is for
            // the lines that follow the clock alone.
            ctx.request_repaint_after(Duration::from_secs(if screen::follows_clock(&ctx) { 1 } else { 20 }));
        }
    }
}
