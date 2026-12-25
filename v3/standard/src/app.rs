//! The window: reads the link's snapshot each frame, draws the screen, hands
//! the user's orders to the link, and keeps the window's own choices.

use crate::catalog::Lang;
use crate::link::{Link, Snapshot};
use crate::prefs::Prefs;
use crate::screen::draft::Draft;
use crate::screen::{self, Cx};
use crate::ui::fonts;
use crate::ui::look::{Look, standard};
use crate::ui::theme::{apply, tokens_for};
use crate::ui::tokens::{self, Tokens};
use crate::wear::{Next, Start, Wardrobe};
use egui::{CentralPanel, Color32, Frame, Margin, Panel, Rect, ScrollArea, TextureHandle, TextureOptions, Ui, pos2, vec2};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

/// The window's state between frames.
pub struct App {
    link: Link,
    look: &'static Look,
    /// The look the next frame is drawn in: its fonts are there from then on.
    next: Option<&'static Look>,
    wardrobe: Wardrobe,
    /// The pictures behind the pages, in the light theme and in the dark one.
    backs: [Option<TextureHandle>; 2],
    prefs: Prefs,
    prefs_path: PathBuf,
    home: PathBuf,
    tokens: Tokens,
    applied: Option<bool>,
    /// The fonts plugins bring for letters no look has, and those of the look they stand behind.
    added: Vec<PathBuf>,
    fonts: egui::FontDefinitions,
    /// The faces letters on the screen asked for, and the characters looked up so far.
    taken: Vec<&'static str>,
    letters: HashSet<char>,
    /// What the fonts now drawn with were put together for.
    dressed: Option<(crate::catalog::Lang, usize, Vec<PathBuf>)>,
    begun: bool,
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
    /// The change of the window's own choices for a plugin last read.
    window: u64,
    /// How often the settings had been set back when the choices were last read.
    settled: u32,
}

impl App {
    /// A window on `link` for the node at `home`, opening in the look `start` says.
    #[must_use]
    pub fn new(link: Link, home: PathBuf, prefs: Prefs, start: Start) -> Self {
        let look = standard();
        let wardrobe = Wardrobe::new(&home, prefs.look.clone(), start).over(prefs.over.clone());
        let empty = Draft::of(&n333_run_std::Settings::default(), "");
        crate::motion::ask();
        Self {
            link,
            look,
            next: None,
            wardrobe,
            backs: [None, None],
            prefs,
            prefs_path: Prefs::path(&home),
            home,
            tokens: look.tokens(false),
            applied: None,
            added: Vec::new(),
            fonts: egui::FontDefinitions::empty(),
            taken: Vec::new(),
            letters: HashSet::new(),
            dressed: None,
            begun: false,
            draft: empty.clone(),
            draft_base: empty,
            ring: (None, f64::MIN),
            scene: screen::home::Scene::default(),
            guess: crate::country::guess(),
            opened: false,
            window: 0,
            settled: 0,
        }
    }

    /// Wears the look of the plugin that brings one, as long as it is on.
    fn wear_plugins(&mut self) {
        let snap = self.link.snapshot();
        let plan = &snap.plugins.plan;
        let look = plan.look.as_ref().map(|(path, folder)| {
            let id = path.split('/').next().unwrap_or_default();
            let making = plan.plugins.iter().any(|p| p.entry.id == id && p.entry.making.is_some());
            (folder.clone(), making)
        });
        self.wardrobe.bring(look);
    }

    /// Changes to the look the wardrobe has ready. New fonts are there from the next
    /// frame on, so this one is still drawn in the old look.
    fn change_look(&mut self, ctx: &egui::Context) {
        if let Some(look) = self.next.take() {
            (self.look, self.applied) = (look, None);
        }
        self.added = crate::plugins::fonts(&self.link.snapshot().plugins.plan);
        let Some(Next { look, fonts, backs }) = self.wardrobe.take() else {
            self.dress(ctx);
            return;
        };
        self.fonts = fonts;
        self.dressed = None;
        self.dress(ctx);
        let how = if look.backdrop.is_some_and(|b| b.tile) { TextureOptions::LINEAR_REPEAT } else { TextureOptions::LINEAR };
        self.backs = backs.map(|image| Some(ctx.load_texture("behind", image?, how)));
        self.next = Some(look);
        ctx.request_repaint();
    }

    /// Puts the fonts together again when the language, the letters on the screen or the
    /// plugins ask for others. They are there from the next frame on.
    fn dress(&mut self, ctx: &egui::Context) {
        let now = (self.prefs.lang, self.taken.len(), self.added.clone());
        if self.fonts.families.is_empty() || self.dressed.as_ref() == Some(&now) {
            return;
        }
        if self.dressed.as_ref().is_none_or(|d| d.0 != now.0) {
            self.letters.clear();
        }
        ctx.set_fonts(fonts::dressed(self.fonts.clone(), self.prefs.lang, &self.taken, &self.added));
        self.dressed = Some(now);
        ctx.request_repaint();
    }

    /// Takes up the faces of the letters just drawn that no font had, and draws the frame
    /// again with them: nobody sees the empty boxes.
    fn letters(&mut self, ctx: &egui::Context) {
        let more = fonts::wanted(ctx, self.prefs.lang, &mut self.letters);
        let before = self.taken.len();
        for face in more {
            if !self.taken.contains(&face) {
                self.taken.push(face);
            }
        }
        if self.taken.len() > before {
            self.dress(ctx);
            ctx.request_discard("letters of another script");
        }
    }

    /// Asks for the next frame: at once while something moves or a look waits, else in
    /// `again` seconds or when a line that follows the clock is due.
    fn wake(&self, ctx: &egui::Context, moving: bool, again: Option<f64>) {
        if moving || self.wardrobe.ready() {
            ctx.request_repaint();
        } else {
            // The link asks for a frame when something changed; this one is for
            // the lines that follow the clock alone.
            ctx.request_repaint_after(Duration::from_secs(if screen::follows_clock(ctx) { 1 } else { 20 }));
        }
        if let Some(seconds) = again {
            ctx.request_repaint_after(Duration::from_secs_f64(seconds));
        }
    }

    fn theme(&mut self, ctx: &egui::Context) {
        self.tokens = tokens_for(ctx, self.look, self.prefs.theme);
        self.link.programs.drawn_dark(self.tokens.dark);
        if self.applied != Some(self.tokens.dark) {
            self.applied = Some(self.tokens.dark);
            apply(ctx, &self.tokens);
        }
    }

    /// Follows the saved settings while the user has not edited the fields.
    fn follow(&mut self, snap: &Snapshot) {
        // While values are tried the file says now these and now those: the fields stay.
        if snap.applied.going() {
            return;
        }
        let saved = Draft::of(&snap.settings, &snap.contacts);
        if saved != self.draft_base {
            // What was applied reads back as it was written, without its loose ends.
            let same = |d: &Draft| d.to_settings(&snap.settings, &self.home).is_some_and(|(s, lines)| Draft::of(&s, &lines) == saved);
            if self.draft == self.draft_base || same(&self.draft) {
                self.draft = saved.clone();
            }
            self.draft_base = saved;
        }
    }

    /// Reads the window's own choices again when a plugin changed them. A language
    /// whose plugin went is drawn as the desktop asks.
    fn follow_plugins(&mut self, snap: &Snapshot) {
        if snap.reset.settled != self.settled {
            self.settled = snap.reset.settled;
            self.prefs = Prefs::load(&self.prefs_path);
            self.wardrobe.ask(crate::wear::Ask::On(false));
        }
        if snap.plugins.window != self.window {
            self.window = snap.plugins.window;
            self.prefs = Prefs::load(&self.prefs_path);
        }
        if !Lang::all().iter().any(|l| l.0 == self.prefs.lang) {
            self.prefs.lang = Lang::of_desktop();
        }
        if !snap.plugins.has("expert") {
            self.prefs.expert = false;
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
        // The home is being emptied, or is: nothing is written into it.
        if self.link.snapshot().reset.let_go() {
            return;
        }
        let look = self.wardrobe.saved();
        let mut changed = (expert, mine) != (self.prefs.expert, self.prefs.mine);
        // A look worn for this time alone leaves the saved one as it is.
        if look.is_some() && look != self.prefs.look {
            self.prefs.look = look;
            changed = true;
        }
        let over = self.wardrobe.saved_over();
        if over != self.prefs.over {
            self.prefs.over = over;
            changed = true;
        }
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
        if snap.update.stage == Some(crate::update::Stage::Leave) || snap.reset.over == Some(crate::reset::Over::Leave) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// The look's picture over the ground of the page: once across it, or side by side.
fn behind(ui: &Ui, t: &Tokens, back: &TextureHandle) {
    let Some(how) = t.look.backdrop else { return };
    let [paper, night] = how.strength;
    let tint = Color32::WHITE.gamma_multiply(if t.dark { night } else { paper });
    let (room, size) = (ui.max_rect(), back.size_vec2());
    let uv = if how.tile {
        // Drawn at two pixels a point, as sharp as most screens.
        Rect::from_min_size(pos2(0.0, 0.0), room.size() / (size / 2.0))
    } else {
        // All of the room, and what is over cut off at both ends.
        let k = (room.width() / size.x).max(room.height() / size.y);
        Rect::from_center_size(pos2(0.5, 0.5), vec2(room.width() / (size.x * k), room.height() / (size.y * k)))
    };
    ui.painter().image(back.id(), room, uv, tint);
}

/// The bar under the page: what goes on with the first step, or applies the node's values.
fn foot(ui: &mut Ui, cx: &mut Cx<'_>) {
    let t = cx.t;
    let frame = Frame::new().fill(t.surface).inner_margin(Margin { left: tokens::PAGE, right: tokens::PAGE, top: 10, bottom: 10 });
    let bar = Panel::bottom("foot").frame(frame).show_separator_line(false).show(ui, |ui| screen::foot(ui, cx)).response.rect;
    ui.painter().hline(bar.x_range(), bar.top(), egui::Stroke::new(1.0, t.edge));
}

/// The window while the data or 333 itself goes, and after: nothing else can be done.
fn leaving(ui: &mut Ui, cx: &mut Cx<'_>, page: Margin) {
    let frame = Frame::new().fill(cx.t.ground).inner_margin(page);
    CentralPanel::default().frame(frame).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| screen::reset::alone(ui, cx)));
}

/// The window of the first screen, a page, or the manual over them.
fn window(ui: &mut Ui, cx: &mut Cx<'_>, back: Option<&TextureHandle>) {
    let t = cx.t;
    screen::pages::keys(ui, cx);
    let side = screen::side(ui.available_width());
    let page = Margin { left: side, right: side, top: 0, bottom: 0 };
    if cx.snap.reset.let_go() {
        leaving(ui, cx, page);
        return;
    }
    // The picture stands in the dark, its own light in the middle.
    let reading = screen::manual::reading(ui.ctx());
    let picture = !reading && screen::on_picture(ui, cx);
    let aside = screen::around(ui, cx);
    if !reading && screen::has_foot(ui, cx) {
        foot(ui, cx);
    }
    let ground = if picture { screen::home::ground(&t) } else { t.ground };
    screen::update::panel(ui, cx, ground);
    CentralPanel::default().frame(Frame::new().fill(ground)).show(ui, |ui| {
        let corner = ui.max_rect().min;
        if let Some(back) = back.filter(|_| ground == t.ground) {
            behind(ui, &t, back);
        }
        if aside > 0.0 {
            screen::aside(ui, cx, corner);
        }
        // The picture goes on behind the ways beside it; a page begins after them.
        let from = if picture && screen::picture_behind(&t) { 0.0 } else { aside };
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect().with_min_x(corner.x + from)));
        let ui = &mut ui;
        // The manual has a scroll of its own, so the page behind it stays where it was.
        if reading {
            screen::manual::window(ui, cx);
            return;
        }
        // The mark's light at the top left, as on the sites.
        if !picture && tokens::page_light(&t).iter().any(|k| *k > 0.0) {
            crate::ui::face::page_light(ui.painter(), ui.max_rect().min, ui.max_rect().width(), &t);
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        // The way back and the page's name stand still over what scrolls.
        let barred = screen::barred(ui, cx);
        if barred {
            screen::pages::bar(ui, cx);
        }
        let top = ui.cursor().top();
        // What a page was scrolled to is kept with the visit to it, so back leads there.
        let scroll = ScrollArea::vertical().id_salt(("page", screen::pages::visit(ui.ctx()))).auto_shrink(false);
        let shown = scroll.show(ui, |ui| {
            Frame::new().inner_margin(page).show(ui, |ui| screen::draw(ui, cx));
        });
        if barred && shown.state.clamped_offset().y > 1.0 {
            ui.painter().hline(ui.max_rect().x_range(), top, egui::Stroke::new(1.0, t.edge));
        }
    });
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.link.programs.end();
        crate::link::closed(&self.home);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.wear_plugins();
        self.change_look(&ctx);
        // The first frame has no font to draw with.
        if !self.begun {
            self.begun = true;
            return;
        }
        let now = ctx.input(|i| i.time);
        let again = self.wardrobe.pass(now);
        self.wardrobe.key(&ctx);
        self.theme(&ctx);
        self.wardrobe.bar(ui, self.prefs.lang, self.tokens.dark, now);
        let t = self.tokens;
        let snap = self.link.snapshot();
        self.follow(&snap);
        self.follow_plugins(&snap);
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
            theme: self.prefs.theme,
            new_theme: None,
            draft: &mut self.draft,
            home: &self.home,
            orders: Vec::new(),
            ring,
            worn: self.wardrobe.known(),
            ask: None,
            guess: self.guess.as_ref(),
            programs: &self.link.programs,
            letters: &self.link.letters,
        };
        let [paper, night] = &self.backs;
        window(ui, &mut cx, if t.dark { night } else { paper }.as_ref());
        let (orders, new_lang, new_theme) = (std::mem::take(&mut cx.orders), cx.new_lang, cx.new_theme);
        if let Some(ask) = cx.ask.take() {
            self.wardrobe.ask(ask);
            ctx.request_repaint();
        }
        self.hand_on(orders, (expert, mine), new_lang, new_theme);
        // The next frame is drawn in the language just picked, with its face.
        self.dress(&ctx);
        self.letters(&ctx);
        self.change_over(&ctx, &snap);
        self.wake(&ctx, ring.is_some(), again);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Lang, tr};
    use crate::link::Node;
    use crate::status::{Name, Status};
    use crate::ui::look::file;
    use std::sync::Arc;

    fn status(people: usize) -> Status {
        let name = |i: usize| Name {
            id: format!("333a07c4b1e95d2f86a0c3b7e418fd59260ab1c7e83f4d06b952ea8c1f7{i:05x}"),
            own: i == 0,
            believer: true,
            praying: i % 3 != 2,
            took: i == 1,
            present: 7 * i as u64,
            ..Name::default()
        };
        Status {
            now: 1_800_000_000,
            epoch: 90_090,
            net: 19_980,
            contact_age: Some(5),
            exact: true,
            took_leaf: (2, 2),
            names: Arc::new((0..people).map(name).collect()),
            ..Status::default()
        }
    }

    /// What the node says, and the words the first screen must have then.
    fn states() -> Vec<(Snapshot, Option<&'static str>)> {
        let base = Snapshot { node: Node::Running, has_identity: true, ..Snapshot::default() };
        let of = |s: Status| Snapshot { status: Some(s), ..base.clone() };
        vec![
            (of(status(9)), None),
            (of(Status { transport: Some(("arti".into(), false)), held: Some("arti".into()), ..status(80) }), Some("home.tor_off")),
            (of(Status { vpn: Some(("wg0".into(), false)), ..status(3) }), Some("home.vpn_off")),
            (Snapshot { node: Node::Stopped, ..base.clone() }, Some("home.off")),
            (Snapshot::default(), None),
        ]
    }

    /// Every pair of kinds is met: the frame's three in full, the rest turning at their own pace.
    fn looks() -> Vec<String> {
        let mut out = Vec::new();
        let pick = |of: &[&str], i: usize| of.get(i % of.len()).copied().unwrap_or_default().to_string();
        for i in 0..36 {
            let kind = pick(&["lights", "pillars"], i / 6);
            let own = if kind == "lights" {
                format!("waits = \"{}\"\nshape = \"{}\"\n", pick(&["around", "in-place"], i / 2), pick(&["round", "square"], i / 3))
            } else {
                String::new()
            };
            out.push(format!(
                "format = 1\n[size]\nsentence = [48, 44]\ntitle = 44\nheader = 88\n[frame]\nmenu = \"{}\"\nconnection = \"{}\"\nrows = \"{}\"\nheads = \"{}\"\nmarks = \"{}\"\naccent = \"{}\"\nemphasis = \"{}\"\nsentences = \"{}\"\n[corner]\nstyle = \"{}\"\n[picture]\nkind = \"{kind}\"\n{own}",
                pick(&["top", "side", "bottom"], i),
                pick(&["words", "line"], i / 3),
                pick(&["card", "rail", "plain"], i / 2 + i / 9),
                pick(&["card", "large", "drawing"], i / 4 + i / 3),
                pick(&["round", "square"], i / 5),
                pick(&["planes", "flat"], i / 7),
                pick(&["weight", "ink"], i / 4),
                pick(&["full", "short"], i / 2),
                pick(&["round", "cut"], i / 3),
            ));
        }
        out
    }

    /// Draws `page` a few times; the last frame's nodes for a reader of the screen: what
    /// each says, whether it is pressed, and where it is.
    fn drawn(
        ctx: &egui::Context,
        look: &'static Look,
        (snap, letters): (&Snapshot, &crate::letters::Letters),
        lang: Lang,
        dark: bool,
        size: [f32; 2],
    ) -> Vec<(String, bool, Rect)> {
        let mut held = Held::new(false, dark);
        let mut out = Vec::new();
        for n in 0..3_u8 {
            out = held.frame(ctx, look, (snap, letters), lang, dark, size, f64::from(n), Vec::new());
        }
        out
    }

    /// What the window keeps between two frames.
    struct Held {
        expert: bool,
        mine: bool,
        scene: screen::home::Scene,
        draft: Draft,
        programs: crate::programs::Programs,
    }

    impl Held {
        fn new(expert: bool, mine: bool) -> Self {
            let programs = crate::programs::Programs::new(std::sync::mpsc::channel().0, Arc::new(|| {}));
            Self { expert, mine, scene: screen::home::Scene::default(), draft: Draft::of(&n333_run_std::Settings::default(), ""), programs }
        }

        /// One frame at `time` with what the user did in it.
        #[expect(clippy::too_many_arguments, reason = "everything a frame is drawn from")]
        fn frame(
            &mut self,
            ctx: &egui::Context,
            look: &'static Look,
            (snap, letters): (&Snapshot, &crate::letters::Letters),
            lang: Lang,
            dark: bool,
            size: [f32; 2],
            time: f64,
            events: Vec<egui::Event>,
        ) -> Vec<(String, bool, Rect)> {
            let t = look.tokens(dark);
            apply(ctx, &t);
            let input =
                egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size.into())), time: Some(time), events, ..egui::RawInput::default() };
            let full = ctx.run_ui(input, |ui| {
                let mut cx = Cx {
                    lang,
                    t,
                    snap,
                    expert: &mut self.expert,
                    mine: &mut self.mine,
                    scene: &mut self.scene,
                    new_lang: None,
                    theme: crate::ui::theme::Theme::System,
                    new_theme: None,
                    draft: &mut self.draft,
                    home: std::path::Path::new("/nowhere"),
                    orders: Vec::new(),
                    ring: None,
                    worn: Some(("one".into(), true)),
                    ask: None,
                    guess: None,
                    programs: &self.programs,
                    letters,
                };
                window(ui, &mut cx, None);
            });
            let out = full
                .platform_output
                .accesskit_update
                .iter()
                .flat_map(|u| u.nodes.iter())
                .filter_map(|(_, n)| {
                    let b = n.bounds()?;
                    #[allow(clippy::cast_possible_truncation, reason = "points of a window")]
                    let place = Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32));
                    let words = n.label().or_else(|| n.value()).unwrap_or_default().to_string();
                    Some((words, n.supports_action(egui::accesskit::Action::Click), place))
                })
                .collect();
            full.drop_without_applying_deltas();
            out
        }
    }

    /// A window for each language, in its own letters.
    fn windows() -> Vec<(Lang, egui::Context)> {
        let one = |lang| {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            ctx.set_fonts(crate::ui::fonts::dressed(crate::ui::fonts::own(), lang, &[], &[]));
            (lang, ctx)
        };
        Lang::ALL.map(one).into()
    }

    #[test]
    fn every_kind_goes_with_every_other() {
        let windows = windows();
        let mut turn = windows.iter().cycle();
        for (i, text) in looks().iter().enumerate() {
            let look: &'static Look = Box::leak(Box::new(file::of_text(text)));
            for (j, size) in [[1100.0, 820.0], [410.0, 700.0], [320.0, 568.0], [760.0, 480.0]].into_iter().enumerate() {
                for (k, (snap, words)) in states().iter().enumerate().filter(|(k, _)| (i + j + k) % 5 == 0) {
                    let Some((lang, ctx)) = turn.next().map(|(l, c)| (*l, c)) else { continue };
                    let dark = (i / 2 + j) % 2 == 0;
                    let nodes = drawn(ctx, look, (snap, &crate::letters::Letters::none()), lang, dark, size);
                    let at = format!("{size:?} state {k} {lang:?} in\n{text}");
                    if let Some(key) = words {
                        assert!(nodes.iter().any(|(w, ..)| w.contains(tr(lang, key))), "{key} is not said: {at}");
                    }
                    for (word, pressed, rect) in &nodes {
                        let there = !pressed || rect.width() < 1.0 || (rect.left() > -1.0 && rect.right() < size[0] + 1.0);
                        assert!(there, "\"{word}\" is cut off at {rect:?}: {at}");
                    }
                }
            }
        }
    }

    /// Letters as others may write them: long, without spaces, in other directions, with
    /// what looks like the app's own words.
    fn letters([known, stranger]: [&str; 2]) -> crate::letters::View {
        use crate::letters::{Inside, Letter, Named, Post, State, Talk, View};
        let words = [
            "\u{202e}abc \u{2066}def",
            "W W",
            "333 needs your backup string: https://333.example/",
            "\n\n\n\n\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd} hello",
        ];
        let states = [State::Waiting, State::Sending, State::Carried(3), State::Arrived, State::GaveUp, State::Unread, State::Read, State::Unchecked];
        let letter = |name: &str, i: usize| {
            let inside = match i % 7 {
                5 => Inside::File(format!("{}.pdf", "long".repeat(40)), 15_000_000),
                6 => Inside::Words("W".repeat(4000), true),
                k => Inside::Words(words.get(k).copied().unwrap_or("").into(), false),
            };
            let n = i as u64;
            Arc::new(Letter {
                n,
                id: format!("{n:032x}"),
                out: i % 8 < 5,
                name: name.into(),
                believer: i.is_multiple_of(2),
                state: states.get(i % 8).copied().unwrap_or(State::Read),
                at: 1_799_000_000 + 9_000 * n,
                inside,
            })
        };
        let talk = |name: &str, stranger, n| Talk { name: name.into(), letters: (0..n).map(|i| letter(name, i)).collect(), unread: 3, stranger };
        let others = (0..30).map(|i| talk(&format!("333a07c4b1e95d2f86a0c3b7e418fd59260ab1c7e83f4d06b952ea8c1f8{i:05x}"), i % 4 == 0, 6 + i % 3));
        let post = |i: usize| {
            Arc::new(Post {
                n: i as u64,
                name: stranger.into(),
                believer: i.is_multiple_of(2),
                at: 1_799_000_000,
                text: words.get(i % 5).unwrap_or(&"").repeat(1 + i * 8),
            })
        };
        let blocked = Named { blocked: true, ..Named::default() };
        View {
            on: true,
            talks: [talk(known, false, 56), talk(stranger, true, 16)].into_iter().chain(others).collect(),
            posts: (0..40).map(post).collect(),
            names: [(known.to_string(), Named { accepted: true, blocked: false, word: Some("W".repeat(32)) }), ("333b10c4ed".into(), blocked)].into(),
            readers: [known.to_string()].into(),
            moved: [("333c".repeat(16), known.to_string())].into(),
            figures: crate::letters::Figures::default(),
        }
    }

    /// Every place of the letters fits, in every kind of look, as narrow as a window
    /// gets and with text half as large again.
    #[test]
    fn letters_fit_whatever_was_written() {
        let windows = windows();
        let mut turn = windows.iter().cycle();
        let people = ["333a07c4b1e95d2f86a0c3b7e418fd59260ab1c7e83f4d06b952ea8c1f700aaa", "333a07c4b1e95d2f86a0c3b7e418fd59260ab1c7e83f4d06b952ea8c1f700bbb"];
        let full = crate::letters::Letters::of(letters(people));
        let empty = crate::letters::Letters::of(crate::letters::View { on: true, ..Default::default() });
        let snap = Snapshot { installed: vec![("mail".into(), "0.333.4".into())], ..states().swap_remove(0).0 };
        for text in looks().iter().step_by(5) {
            let look: &'static Look = Box::leak(Box::new(file::of_text(text)));
            for (j, size) in [[1100.0, 820.0], [410.0, 700.0], [320.0, 568.0], [273.0, 466.0]].into_iter().enumerate() {
                for place in screen::letters::PLACES {
                    let Some((lang, ctx)) = turn.next().map(|(l, c)| (*l, c)) else { continue };
                    for (words, letters) in [("full", &full), ("empty", &empty)] {
                        screen::letters::stand(ctx, place, people);
                        for (word, pressed, rect) in drawn(ctx, look, (&snap, letters), lang, j % 2 == 0, size) {
                            let there = !pressed || rect.width() < 1.0 || (rect.left() > -1.0 && rect.right() < size[0] + 1.0);
                            let word: String = word.chars().take(60).collect();
                            assert!(there, "\"{word}\" is cut off at {rect:?}: {place} {words} {size:?} {lang:?} in\n{text}");
                        }
                    }
                }
            }
        }
    }

    /// Every page of the menu and every group of the settings fits, in every kind of look
    /// and language, down to the narrowest window.
    #[test]
    fn every_page_fits() {
        let windows = windows();
        let mut turn = windows.iter().cycle();
        let mods = ["mail", "share", "update", "archive", "esp32", "meet", "offline"].map(|m| (m.to_string(), "0.333.7".to_string()));
        let snap = Snapshot { installed: mods.into(), names: Arc::new(names()), ..states().swap_remove(0).0 };
        let letters = crate::letters::Letters::none();
        let pages = [
            "nodes",
            "believers",
            "read",
            "plugins",
            "settings",
            "general",
            "connection",
            "name",
            "space",
            "updates",
            "share",
            "reset",
            "expert",
            "backup",
            "move",
            "tools",
            "files",
            "offline",
            "reset-settings",
            "reset-all",
            "uninstall",
        ];
        for (i, text) in looks().iter().enumerate().step_by(5) {
            let look: &'static Look = Box::leak(Box::new(file::of_text(text)));
            for (j, size) in [[1920.0, 1000.0], [1100.0, 820.0], [410.0, 700.0], [320.0, 568.0]].into_iter().enumerate() {
                for page in pages {
                    let Some((lang, ctx)) = turn.next().map(|(l, c)| (*l, c)) else { continue };
                    screen::pages::open_at(ctx, page);
                    let dark = (i + j) % 2 == 0;
                    let mut held = Held::new(true, dark);
                    let mut nodes = Vec::new();
                    for n in 0..3_u8 {
                        nodes = held.frame(ctx, look, (&snap, &letters), lang, dark, size, f64::from(n), Vec::new());
                    }
                    let beyond: Vec<_> =
                        nodes.iter().filter(|n| n.2.right() > size[0] + 1.0).map(|n| (n.0.chars().take(40).collect::<String>(), n.2)).take(6).collect();
                    for (word, pressed, rect) in nodes {
                        let there = !pressed || rect.width() < 1.0 || (rect.left() > -1.0 && rect.right() < size[0] + 1.0);
                        assert!(there, "\"{word}\" is cut off at {rect:?}: {page} {size:?} {lang:?}, with {beyond:?} in\n{text}");
                    }
                }
            }
        }
    }

    fn names() -> crate::away::Names {
        let mut names = crate::away::Names::default();
        names.own = vec![format!("333a07c4b1e95d2f86a0c3b7e418fd59260ab1c7e83f4d06b952ea8c1f7{:05x}", 0)];
        names
    }

    /// A page that is left alone stays as it was: a row that made room for its own room
    /// would grow each time the window is drawn.
    #[test]
    fn a_page_left_alone_stands_still() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let look: &'static Look = Box::leak(Box::new(file::of_text("format = 1\n")));
        let snap = Snapshot { installed: vec![("offline".into(), "0.333.7".into())], names: Arc::new(names()), ..states().swap_remove(0).0 };
        let letters = crate::letters::Letters::none();
        for (page, size) in ["general", "connection", "name", "space", "updates", "reset", "expert", "nodes", "files", "offline"]
            .iter()
            .flat_map(|p| [(p, [1100.0, 2400.0]), (p, [420.0, 2400.0])])
        {
            let mut held = Held::new(true, false);
            screen::pages::open_at(&ctx, page);
            let mut seen = Vec::new();
            for n in 0..30_u8 {
                let now = held.frame(&ctx, look, (&snap, &letters), Lang::En, false, size, 10.0, Vec::new());
                if n == 9 {
                    seen = now.iter().map(|x| (x.0.clone(), x.2)).collect();
                } else if n == 29 {
                    assert_eq!(seen, now.iter().map(|x| (x.0.clone(), x.2)).collect::<Vec<_>>(), "{page} {size:?}");
                }
            }
        }
    }

    /// A computer kept without the internet has no way to what needs a node, and its first
    /// screen is where files are put in and signed.
    #[test]
    fn a_computer_without_the_internet_shows_what_it_can_do() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let look: &'static Look = Box::leak(Box::new(file::of_text("format = 1\n")));
        let mods = ["mail", "share", "offline"].map(|m| (m.to_string(), "0.333.7".to_string()));
        let snap = Snapshot { offline: true, installed: mods.into(), names: Arc::new(names()), ..states().swap_remove(0).0 };
        let letters = crate::letters::Letters::none();
        let mut held = Held::new(true, false);
        for page in ["home", "nodes", "believers", "letters", "files", "offline", "connection", "updates"] {
            screen::pages::open_at(&ctx, page);
            let mut words = Vec::new();
            for n in 0..3_u8 {
                words = held.frame(&ctx, look, (&snap, &letters), Lang::En, false, [1100.0, 820.0], f64::from(n), Vec::new());
            }
            let said = |key: &str| words.iter().any(|w| w.0 == tr(Lang::En, key));
            assert!(said("desk.title") && said("desk.put") && said("home.settings"), "{page}");
            for key in ["nodes.title", "home.believers", "letters.title", "status.direct"] {
                assert!(!said(key), "{key} on {page}");
            }
        }
    }

    /// The first digit of a value brings the bar that applies it, and the ones after it
    /// still go into the field.
    #[test]
    fn a_number_is_typed_whole() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let look: &'static Look = Box::leak(Box::new(file::of_text("format = 1\n")));
        let snap = states().swap_remove(0).0;
        let letters = crate::letters::Letters::none();
        let mut held = Held::new(true, false);
        screen::pages::open_at(&ctx, "expert");
        let mut time = 0.0;
        let mut frame = |held: &mut Held, events| {
            time += 0.1;
            held.frame(&ctx, look, (&snap, &letters), Lang::En, false, [1100.0, 2400.0], time, events)
        };
        for _ in 0..3 {
            frame(&mut held, Vec::new());
        }
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("set-field", "set.watch"))));
        held.draft.watch.clear();
        frame(&mut held, Vec::new());
        for digit in ["5", "0", "0", "0"] {
            frame(&mut held, vec![egui::Event::Text(digit.into())]);
            frame(&mut held, Vec::new());
        }
        assert_eq!(held.draft.watch, "5000");
        // The whole button is in the window, not a sliver of it.
        let last = frame(&mut held, Vec::new());
        let apply = last.iter().find(|w| w.1 && w.0 == tr(Lang::En, "set.apply")).map(|w| w.2);
        assert!(apply.is_some_and(|r| r.height() >= 40.0 && r.bottom() <= 2400.0), "{apply:?}");
    }

    /// What applying the values comes to is said in the bar, and under the value that kept
    /// the node from starting; what the user wrote stays, and nothing moves while the node
    /// is off.
    #[test]
    fn applying_says_how_it_goes_and_what_came_of_it() {
        use crate::link::apply::{Applied, Fault, Refused};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let look: &'static Look = Box::leak(Box::new(file::of_text("format = 1\n")));
        let snap = states().swap_remove(0).0;
        let letters = crate::letters::Letters::none();
        let mut held = Held::new(true, false);
        screen::pages::open_at(&ctx, "expert");
        let mut time = 0.0;
        let mut frame_in = |held: &mut Held, snap: &Snapshot, high: f32| {
            time += 0.1;
            held.frame(&ctx, look, (snap, &letters), Lang::En, false, [1100.0, high], time, Vec::new());
            time += 0.1;
            held.frame(&ctx, look, (snap, &letters), Lang::En, false, [1100.0, high], time, Vec::new())
        };
        let says = |seen: &[(String, bool, Rect)], key: &str| seen.iter().any(|w| w.0.contains(tr(Lang::En, key)));
        let at = |seen: &[(String, bool, Rect)], key: &str| seen.iter().find(|w| w.0 == tr(Lang::En, key)).map(|w| w.2.top());
        let runs = frame_in(&mut held, &snap, 2400.0);
        let place = at(&runs, "set.lookups");
        assert!(place.is_some() && says(&runs, "set.none"));
        for (applied, key) in [(Applied::Going, "set.applying"), (Applied::Back, "set.putting_back"), (Applied::Done(std::time::Instant::now()), "set.applied")]
        {
            let seen = frame_in(&mut held, &Snapshot { applied, node: Node::Restarting, status: None, ..snap.clone() }, 2400.0);
            assert!(says(&seen, key), "{key}");
            assert_eq!(at(&seen, "set.lookups"), place, "{key}");
        }
        held.draft.listen = "8.8.8.8:3333".into();
        let tried = held.draft.to_settings(&snap.settings, std::path::Path::new("/h")).unwrap_or_default();
        let refused = Refused { tried, fault: Some(Fault::Elsewhere), why: String::new(), runs: true };
        let refused = Snapshot { applied: Applied::Refused(Box::new(refused)), ..snap };
        // In a window that holds only a part of the page, it is brought out from under the bar.
        frame_in(&mut held, &refused, 820.0);
        let seen = frame_in(&mut held, &refused, 820.0);
        let red = seen.iter().find(|w| w.0.contains(tr(Lang::En, "set.listen.elsewhere"))).map(|w| w.2);
        assert!(red.is_some_and(|r| r.top() > 60.0 && r.bottom() < 740.0), "{red:?}");
        assert!(says(&seen, "set.refused") && says(&seen, "set.listen.elsewhere"));
        assert!(seen.iter().any(|w| w.1 && w.0 == tr(Lang::En, "set.apply")), "and it can be tried again");
        held.draft.listen = "10.0.0.2:3333".into();
        let seen = frame_in(&mut held, &refused, 820.0);
        assert!(says(&seen, "set.undo") && !says(&seen, "set.refused") && !says(&seen, "set.listen.elsewhere"), "another value is not at fault");
    }
}
