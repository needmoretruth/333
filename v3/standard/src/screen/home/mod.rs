//! The first screen: the figure 333 made of the believers' prayers. A light is
//! one believer's prayer of the round now; the switch under it shows this node's
//! own prayers instead, one light each. Under the picture the same is said in
//! words, with the one thing to press when there is one. What the node counts for
//! itself is in expert mode (`super::expert`); everything else one can do is on
//! the pages of the header (`super::pages`).

mod graph;
pub(super) mod ink;
mod paint;
mod pillars;
mod record;
mod seats;
mod stage;
mod stand;

use super::way;
use super::{Cx, chrome};
use crate::catalog::{count, rough, say, tr};
use crate::clock;
use crate::link::Node;
use crate::motion;
use crate::ui::fonts::{medium, strong};
use crate::ui::look::{Lights, Look, Picture};
use crate::ui::tokens::{self, Tokens};
use crate::ui::widgets::{self, Work, button, copy, note, quiet_button};
use egui::{
    Align, Color32, FontFamily, FontId, Id, Key, Label, Layout, Order as Layer, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};
pub(super) use graph::height;
use graph::{Graph, Shown};
use paint::{Brush, PRAYERS};
use record::Record;
use seats::{FEW, Seats};
use stage::{Press, Words};
pub(super) use stage::{Stage, last_touch, stood, tor_failed};
pub(super) use stand::threshold;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The width from which the words stand in one block beside the way to what 333 is.
const WIDE: f32 = 700.0;
/// Seconds the picture takes to go over to this node's own prayers.
const OVER: f32 = 1.5;
/// Seconds of looking for others after which the picture looks slower.
const LONG_LOOK: f32 = 120.0;
/// Letters of a word the user gave a name that fit beside its light.
const CALLED: usize = 14;

/// The figure of 333 places of the look last drawn, worked out once for each look.
static FIGURE: Mutex<Option<(&'static Look, Arc<Seats>)>> = Mutex::new(None);

fn figure(look: &'static Look) -> Arc<Seats> {
    let mut kept = FIGURE.lock().unwrap_or_else(PoisonError::into_inner);
    match &*kept {
        Some((of, seats)) if *of == look => seats.clone(),
        _ => kept.insert((look, Arc::new(Seats::new(&look.three, FEW)))).1.clone(),
    }
}

/// The ground of the picture.
pub const fn ground(t: &Tokens) -> Color32 {
    match &t.look.picture {
        Picture::Lights(l) => paint::lamp(l, t.dark).ground,
        Picture::Pillars(_) => t.ground,
    }
}

/// What was pressed in the picture.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pick {
    /// A believer's light (none: this node's).
    Light(Option<String>),
    /// The place of one of this node's prayers.
    Prayer(usize),
}

/// What the first screen keeps between frames.
#[derive(Default)]
pub struct Scene {
    graph: Graph,
    /// A figure of more places being worked out.
    coming: Option<(usize, Receiver<Seats>)>,
    /// How far the picture went over to this node's own prayers; none before the first frame.
    mine: Option<f32>,
    picked: Option<Pick>,
    /// When the last frame was, and since when others are looked for.
    before: f64,
    looking: Option<f64>,
    /// How tall the words were, and what they were then: the window's width and
    /// whether they spoke of prayers.
    words: f32,
    spoke: (f32, bool),
    /// Whether what 333 is stands open.
    about: bool,
    /// How far the ground of the pillars is turned by hand, and leans after the pointer.
    turned: (f32, f32),
    lean: f32,
    /// The look the figure is of.
    of: Option<&'static Look>,
}

/// Where the parts of the picture are.
struct Place {
    /// The middle of the figure, and its height.
    middle: Pos2,
    tall: f32,
    /// The top of the switch.
    switch: f32,
}

impl Place {
    /// The parts in `area`: the figure as large as it can be with room around it
    /// for those who have not prayed yet.
    fn of(area: Rect, ratio: f32, wide: bool) -> Self {
        let under = if wide { 74.0 } else { 92.0 };
        let (above, below) = (0.24, 0.13);
        let tall = (area.width() * if wide { 0.66 } else { 0.84 } / ratio).min((area.height() - under) / (1.0 + above + below)).max(90.0);
        let spare = (area.height() - under - tall * (1.0 + above + below)).max(0.0);
        let middle = pos2(area.center().x, area.top() + spare * 0.55 + tall * (above + 0.5));
        Self { middle: middle.round(), tall, switch: middle.y + tall * (0.5 + below) }
    }
}

impl Scene {
    /// Sees to it that the figure has a place for each of `people`.
    fn seat(&mut self, ctx: &egui::Context, look: &'static Look, people: usize) {
        if self.of != Some(look) {
            // Another look has another 3: all go to their places in it.
            self.of = Some(look);
            (self.coming, self.words, self.turned) = (None, 0.0, (0.0, 0.0));
            self.graph.sit(figure(look));
            paint::forget(ctx);
        }
        if let Some((_, done)) = &self.coming
            && let Ok(seats) = done.try_recv()
        {
            self.graph.sit(Arc::new(seats));
            self.coming = None;
        }
        let want = Seats::count_for(people, self.graph.seats.at.len());
        if want == self.graph.seats.at.len() || self.coming.as_ref().is_some_and(|(n, _)| *n == want) {
            return;
        }
        if want == FEW {
            self.graph.sit(figure(look));
            self.coming = None;
            return;
        }
        let (tell, done) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tell.send(Seats::new(&look.three, want));
            ctx.request_repaint();
        });
        self.coming = Some((want, done));
    }

    /// Moves the picture on, or puts it away where a plugin took it: how many nodes it
    /// shows, and how many of them have not prayed yet.
    fn shown(&mut self, ui: &Ui, cx: &Cx<'_>, stage: &Stage, drawn: bool) -> (usize, usize) {
        if !drawn {
            self.graph = Graph::default();
            return (0, 0);
        }
        self.step(ui, cx, stage);
        let (known, prayed) = self.graph.counts();
        (known + 1, known - prayed)
    }

    /// Moves the picture on to now and asks for the next frame when it needs one.
    fn step(&mut self, ui: &Ui, cx: &Cx<'_>, stage: &Stage) {
        let now = ui.input(|i| i.time);
        #[allow(clippy::cast_possible_truncation, reason = "a frame's time")]
        let gone = ((now - self.before) as f32).clamp(0.0, 0.06);
        self.before = now;
        let still = motion::less();
        self.graph.motion = cx.t.look.motion();
        if let Some(s) = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running) {
            let people = s.names.iter().filter(|n| n.own || n.believer || n.praying || n.took).count();
            self.seat(ui.ctx(), cx.t.look, people);
            // A figure with too few places waits for the one on its way.
            if people <= self.graph.seats.at.len() {
                self.graph.take(&Shown { names: &s.names, epoch: s.epoch, connected: stage.connected(), on: stage.sends(), still });
            }
            if self.graph.standing() <= graph::WORDED {
                for c in &mut self.graph.others {
                    c.word = called(cx, &c.id);
                }
            }
        } else {
            self.seat(ui.ctx(), cx.t.look, 1);
            let none = cx.snap.status.as_ref().map(|s| s.names.clone()).unwrap_or_default();
            self.graph.quiet(&none, stage.sends(), still);
        }
        let moving = self.graph.step(gone, still);
        let to = f32::from(u8::from(*cx.mine));
        let over = self.mine.unwrap_or(to);
        let next = if still { to } else { over + (to - over).clamp(-gone / OVER, gone / OVER) };
        self.mine = Some(next);
        self.looking = stage.seeking().then(|| self.looking.unwrap_or(now));
        let looks = self.looking.filter(|_| !still);
        if moving || (next - to).abs() > 1e-4 {
            ui.ctx().request_repaint();
        } else if let Some(since) = looks {
            let slow = now - since > f64::from(LONG_LOOK);
            ui.ctx().request_repaint_after(Duration::from_millis(if slow { 125 } else { 33 }));
        } else if self.graph.wanders() && next < 0.5 && !still {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
}

/// The hand on the picture: pulls a light, or picks one. What it points at.
fn touch(ui: &Ui, cx: &Cx<'_>, scene: &mut Scene, area: Rect, place: &Place, prayers: usize) -> (egui::Response, Option<Pick>) {
    let own = figure(cx.t.look);
    let r = ui.interact(area, Id::unique("picture"), Sense::click_and_drag());
    let id = Id::unique("picture-held");
    let at = |p: Pos2| (p - place.middle) / place.tall;
    let mine = *cx.mine;
    let slack = (scene.graph.seats.gap * 0.62).max(11.0 / place.tall);
    let under = |scene: &Scene, p: Pos2| -> Option<Pick> {
        if !mine {
            return scene.graph.hit(at(p), slack).map(Pick::Light);
        }
        let near = own.at.iter().enumerate().take(prayers).map(|(i, s)| (i, (*s - at(p)).length())).min_by(|a, b| a.1.total_cmp(&b.1));
        near.filter(|(_, d)| *d < own.gap * 0.62).map(|(i, _)| Pick::Prayer(i))
    };
    let pull = matches!(&cx.t.look.picture, Picture::Lights(l) if l.pull);
    if let (true, true, Some(p)) = (pull, r.drag_started(), r.interact_pointer_pos()) {
        let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
        if let Some(Pick::Light(hit)) = under(scene, from) {
            scene.graph.hold(Some((hit.clone(), at(p))));
            scene.picked = None;
            ui.data_mut(|d| d.insert_temp(id, hit));
        }
    } else if !r.dragged() {
        scene.graph.hold(None);
    } else if let (true, Some(p), Some(hit)) = (scene.graph.held(), r.interact_pointer_pos(), ui.data(|d| d.get_temp::<Option<String>>(id))) {
        scene.graph.hold(Some((hit, at(p))));
    }
    let pointed = r.hover_pos().filter(|_| !scene.graph.held()).and_then(|p| under(scene, p));
    if scene.graph.held() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if pointed.is_some() {
        ui.ctx().set_cursor_icon(if mine || !pull { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Grab });
    }
    if r.clicked() {
        r.request_focus();
        let hit = r.interact_pointer_pos().and_then(|p| under(scene, p));
        // Pressing this node's light sends its prayer again, to look at.
        if hit == Some(Pick::Light(None)) && !motion::less() {
            scene.graph.again();
        }
        scene.picked = if scene.picked == hit { None } else { hit };
    }
    keys(ui, scene, &r, mine, prayers);
    (r, pointed)
}

/// Whether the picture was reached with the mouse: it takes the arrow keys then too, but
/// the frame that shows where the keys go is for who came with them.
fn by_hand() -> Id {
    Id::unique("picture-by-hand")
}

/// Whether the frame around the picture shows.
fn framed(ui: &Ui, r: &egui::Response, scene: &Scene) -> bool {
    r.has_focus() && scene.picked.is_none() && !ui.data(|d| d.get_temp(by_hand())).unwrap_or(false)
}

/// The arrow keys go from light to light, Escape lets go.
fn keys(ui: &Ui, scene: &mut Scene, r: &egui::Response, mine: bool, prayers: usize) {
    if r.clicked() || ui.input(|i| i.key_pressed(Key::Tab)) {
        ui.data_mut(|d| d.insert_temp(by_hand(), r.clicked()));
    }
    if matches!(scene.picked, Some(Pick::Prayer(_))) != mine {
        scene.picked = None;
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        (scene.picked, scene.about) = (None, false);
    }
    if !r.has_focus() {
        return;
    }
    ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
    let (back, on) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
    if !back && !on {
        return;
    }
    let step = |at: usize, of: usize| if back { at.checked_sub(1).unwrap_or(of - 1) } else { (at + 1) % of };
    if mine {
        if prayers > 0 {
            let at = if let Some(Pick::Prayer(i)) = scene.picked { step(i, prayers) } else { prayers - 1 };
            scene.picked = Some(Pick::Prayer(at));
        }
        return;
    }
    let others = &scene.graph.others;
    let at = match &scene.picked {
        Some(Pick::Light(Some(id))) => others.iter().position(|c| c.id == *id).map_or(0, |i| i + 1),
        Some(_) => 0,
        None => others.len(),
    };
    let next = step(at, others.len() + 1);
    scene.picked = Some(Pick::Light(next.checked_sub(1).and_then(|i| others.get(i)).map(|c| c.id.clone())));
}

/// Where the thing picked is drawn.
fn whereabouts(scene: &Scene, brush: &Brush<'_>, pick: &Pick) -> Option<Pos2> {
    match pick {
        Pick::Light(id) => scene.graph.light(id.as_deref()).map(|c| brush.place(c.at)),
        Pick::Prayer(i) => figure(brush.t.look).at.get(*i).map(|s| brush.place(*s)),
    }
}

/// What the card of a light says: its name or time, then a line each.
fn facts(cx: &Cx<'_>, pick: &Pick, r: &Record) -> Option<(String, Vec<String>)> {
    let lang = cx.lang;
    let s = cx.snap.status.as_ref();
    let now = s.map_or_else(n333_run_std::unix_now, |s| s.now);
    match pick {
        Pick::Prayer(i) => {
            let p = r.shown(PRAYERS).get(*i).copied()?;
            let who = match p.nodes {
                0 => String::new(),
                1 => tr(lang, "home.took_one").to_string(),
                n => say(lang, "home.took", &[&count(lang, n)]),
            };
            Some((clock::when(lang, p.at, now), vec![who]))
        }
        Pick::Light(id) => {
            let s = s?;
            let n = s.names.iter().find(|n| id.as_ref().map_or(n.own, |id| n.id == *id))?;
            let mut lines = Vec::new();
            if id.is_some() {
                if n.mine && cx.letters.view().called(&n.id).is_some() {
                    lines.push(tr(lang, "nodes.mine").to_string());
                }
                if let Some(was) = super::me::was(cx, n) {
                    lines.push(was);
                }
                lines.push(tr(lang, if n.praying { "home.has_prayed" } else { "home.not_yet" }).to_string());
                if n.took {
                    lines.push(tr(lang, "home.took_mine").to_string());
                }
                // The round it was first seen in is counted, and may have begun a moment ago.
                lines.push(match n.seen.saturating_sub(1) {
                    0 => tr(lang, "home.known_new").to_string(),
                    before => say(lang, "home.known_for", &[&rough(lang, before.saturating_mul(s.net).max(1))]),
                });
            }
            lines.push(of_rounds(lang, n));
            Some((n.id.clone(), lines))
        }
    }
}

/// How often `n` prayed of the rounds this node knows of: three of three is not three
/// of the last 333.
pub(in crate::screen) fn of_rounds(lang: crate::catalog::Lang, n: &crate::status::Name) -> String {
    let rounds = n.seen.clamp(1, 333).max(n.present);
    if rounds == n.present {
        return if rounds == 1 { tr(lang, "home.rounds.first").into() } else { say(lang, "home.rounds.all", &[&count(lang, rounds)]) };
    }
    say(lang, "home.rounds", &[&count(lang, rounds), &count(lang, n.present)])
}

/// What another believer is called beside its light: the word the user gave it, that
/// it is a node of the user's own, or a believer.
fn called(cx: &Cx<'_>, id: &str) -> String {
    if let Some(word) = cx.letters.view().called(id) {
        let mut short: String = word.chars().take(CALLED).collect();
        if short.len() < word.len() {
            short.push('…');
        }
        return short;
    }
    let mine = cx.snap.status.as_ref().is_some_and(|s| s.names.iter().any(|n| n.mine && n.id == id));
    tr(cx.lang, if mine { "nodes.mine" } else { "home.believer" }).into()
}

/// The card of a light beside it: read while it is pointed at, and with its name
/// to copy once it is pressed.
fn card(ui: &Ui, cx: &Cx<'_>, at: Pos2, pick: &Pick, r: &Record, pinned: bool) {
    let Some((head, lines)) = facts(cx, pick, r) else { return };
    let (lang, t) = (cx.lang, cx.t);
    let wide = 284.0;
    let room = ui.ctx().content_rect().shrink(10.0);
    let id = Id::unique("light-card");
    let tall = ui.ctx().memory(|m| m.area_rect(id)).map_or(120.0, |r| r.height());
    let x = if at.x + 22.0 + wide <= room.right() {
        at.x + 22.0
    } else if at.x - 22.0 - wide >= room.left() {
        at.x - 22.0 - wide
    } else {
        room.center().x - wide / 2.0
    };
    let beside = x > at.x || x + wide < at.x;
    let y = if beside { at.y - tall / 2.0 } else { at.y + 22.0 };
    let corner = pos2(x, y.clamp(room.top(), (room.bottom() - tall).max(room.top())));
    egui::Area::new(id).order(Layer::Foreground).fixed_pos(corner).interactable(pinned).show(ui.ctx(), |ui| {
        widgets::boxed(ui, &t, t.look.card, [t.surface, t.edge_strong], egui::Margin::symmetric(16, 12), false, |ui| {
            ui.set_width(wide - 34.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            match pick {
                Pick::Light(who) => {
                    let title = who.as_deref().map_or_else(|| tr(lang, "home.me").into(), |id| called(cx, id));
                    let left = |ui: &mut Ui| drop(widgets::line(ui, RichText::new(title).family(strong()).size(t.look.text).color(t.ink)));
                    if pinned {
                        widgets::row(ui, t.look.control_sm, left, |ui| copy(ui, &t, &head, (tr(lang, "home.copy"), tr(lang, "copied"))));
                    } else {
                        left(ui);
                    }
                    let name = if pinned { head } else { short(&head) };
                    ui.add(Label::new(RichText::new(name).family(FontFamily::Monospace).size(t.look.meta).color(t.seal_ink)).wrap().selectable(false));
                    ui.add_space(3.0);
                }
                Pick::Prayer(_) => drop(widgets::line(ui, RichText::new(head).family(strong()).size(t.look.text).color(t.ink))),
            }
            for l in lines.iter().filter(|l| !l.is_empty()) {
                note(ui, RichText::new(l).size(t.look.label).color(t.dim));
            }
        });
    });
}

/// A name shortened in its middle.
pub(crate) fn short(name: &str) -> String {
    n333_wire::name_short(name)
}

/// How far `others` are few: up to eight are drawn large, from fifty on none are.
fn few(others: usize) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a few lights")]
    let more = others.saturating_sub(graph::WORDED) as f32;
    (1.0 - more / 40.0).max(0.0)
}

/// Whose prayers the picture shows: two words in one pill, the light of the
/// picked one gliding to the other.
fn whose(ui: &mut Ui, cx: &mut Cx<'_>, lights: &Lights) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let names = [tr(lang, "home.everyone"), tr(lang, "home.mine")];
    let words = names.map(|n| ui.painter().layout_no_wrap(n.into(), FontId::new(t.look.label, medium()), Color32::PLACEHOLDER));
    let word = words.iter().map(|g| g.size().x).fold(0.0, f32::max);
    // A narrow window leaves the page's margins free on both sides.
    let one = (word.max(68.0) + 34.0).min(ui.ctx().content_rect().width() / 2.0 - 19.0).max(word + 12.0);
    let (tray, _) = ui.allocate_exact_size(vec2(one * 2.0 + 6.0, 38.0), Sense::hover());
    let p = ui.painter().clone();
    let lamp = paint::lamp(lights, t.dark);
    let (out, within) = (t.look.end(19), t.look.end(16));
    out.fill(&p, tray, lamp.tray);
    let time = if motion::less() { 0.0 } else { 0.22 };
    let over = ui.ctx().animate_bool_with_time_and_easing(Id::unique("whose-at"), *cx.mine, time, egui::emath::easing::cubic_in_out);
    let pill = Rect::from_min_size(tray.min + vec2(3.0 + one * over, 3.0), vec2(one, 32.0));
    within.fill(&p, pill, lamp.pill);
    if lamp.pill_line.a() > 0 {
        within.line(&p, pill, Stroke::new(t.look.line, lamp.pill_line), StrokeKind::Inside);
    }
    let mut changed = false;
    for (i, (name, g)) in names.iter().zip(words).enumerate() {
        let mine = i == 1;
        let rect = Rect::from_min_size(tray.min + vec2(if mine { 3.0 + one } else { 3.0 }, 3.0), vec2(one, 32.0));
        let here = *cx.mine == mine;
        let r = ui.interact(rect, Id::unique(("whose", i)), Sense::click());
        let ink = match (here, r.hovered()) {
            (true, _) => lamp.pill_ink,
            (false, true) => t.ink,
            (false, false) => t.dim,
        };
        p.galley(rect.center() - g.size() / 2.0, g, ink);
        if r.has_focus() {
            within.line(&p, rect, Stroke::new(2.0, t.ring), StrokeKind::Outside);
        }
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, here, *name));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !here {
            *cx.mine = mine;
            changed = true;
        }
    }
    changed
}

/// Seconds others have been looked for, while they are.
fn searched(scene: &Scene) -> Option<f32> {
    #[allow(clippy::cast_possible_truncation, reason = "seconds of an animation")]
    scene.looking.filter(|_| !motion::less()).map(|since| (scene.before - since) as f32)
}

/// The picture in `area`, with the switch and what a light is under it.
fn picture(ui: &mut Ui, cx: &mut Cx<'_>, scene: &mut Scene, lights: &'static Lights, area: Rect, r: &Record, words: &Words) {
    let (lang, t, wide) = (cx.lang, cx.t, area.width() >= WIDE);
    let place = Place::of(area, t.look.three.ratio(), wide);
    let own = figure(t.look);
    let room = vec2(area.width() / 2.0 - 4.0, (place.middle.y - area.top()).min(place.tall * 1.05)) / place.tall;
    scene.graph.fit(room);
    let prayers = r.shown(PRAYERS).len();
    let hand = Rect::from_min_max(area.min, pos2(area.right(), place.switch - 4.0));
    let (response, pointed) = touch(ui, cx, scene, hand, &place, prayers);
    let (glow, ground) = paint::textures(ui.ctx(), &t);
    // Its light falls on the ways beside it too.
    let p = ui.painter().with_clip_rect(ui.clip_rect().with_min_x(ui.ctx().content_rect().left()));
    let mut brush = Brush {
        p: &p,
        t: Tokens { ground: self::ground(&t), ..t },
        lang,
        lights,
        lamp: paint::lamp(lights, t.dark),
        within: ui.clip_rect(),
        motion: lights.motion,
        middle: place.middle,
        tall: place.tall,
        mine: scene.mine.unwrap_or_default(),
        search: searched(scene),
        wide,
        few: few(scene.graph.counts().0),
        pointed: None,
        glow: glow.id(),
        ground: ground.id(),
    };
    let shown = scene.picked.clone().or(pointed);
    brush.pointed = shown.as_ref().and_then(|p| whereabouts(scene, &brush, p));
    brush.draw(&scene.graph, &own, prayers);
    if framed(ui, &response, scene) {
        t.look.card.line(&p, hand.shrink(3.0), Stroke::new(1.0, t.ring.gamma_multiply(0.5)), StrokeKind::Inside);
    }
    if let (Some(pick), Some(at), false) = (&shown, brush.pointed, scene.graph.held()) {
        card(ui, cx, at, pick, r, scene.picked.is_some());
    }
    let spoken =
        shown.as_ref().and_then(|p| facts(cx, p, r)).map_or_else(|| format!("{}. {}", words.title, words.legend), |(a, b)| format!("{a}. {}", b.join(". ")));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &spoken));

    let under = Rect::from_min_max(pos2(area.left(), place.switch), area.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(under).layout(Layout::top_down(Align::Center)));
    ui.spacing_mut().item_spacing.y = 0.0;
    if whose(&mut ui, cx, lights) {
        scene.picked = None;
    }
    if !words.legend.is_empty() {
        ui.add_space(11.0);
        widgets::clear(&mut ui, &t, |ui| ui.add(Label::new(RichText::new(&words.legend).size(t.look.label).color(t.dim)).wrap().selectable(false)));
    }
}

/// The figure with nobody in it but this computer's own place, lit by `light` and
/// looking around itself for as long as `search`, over the first step or before it,  where the window has room for both: what the first screen shows from the first prayer on.
fn waiting(ui: &mut Ui, cx: &mut Cx<'_>, lights: &'static Lights, light: f32, search: Option<f64>) {
    let t = cx.t;
    let whole = ui.available_width();
    let seen = ui.clip_rect();
    let ratio = t.look.three.ratio();
    let (middle, tall) = if let Some(left) = super::first::seat(ui, &t) {
        let room = left - seen.left();
        // The words begin where the figure does.
        ui.add_space(((seen.height() - 640.0) * 0.4).clamp(0.0, 160.0));
        (pos2(seen.left() + room / 2.0, seen.center().y), (room * 0.68 / ratio).min(seen.height() * 0.42))
    } else if whole >= 640.0 && seen.height() >= 700.0 {
        let tall = 136.0;
        ui.add_space(20.0);
        let (area, _) = ui.allocate_exact_size(vec2(whole, tall + 32.0), Sense::hover());
        // Over the first letters of the title under it.
        (area.left_center() + vec2(tall * ratio / 2.0, 0.0), tall)
    } else {
        return;
    };
    if !cx.has("picture") {
        return;
    }
    let own = figure(t.look);
    let scene = &mut *cx.scene;
    if scene.of != Some(t.look) {
        scene.of = Some(t.look);
        scene.graph.sit(own.clone());
        paint::forget(ui.ctx());
    }
    scene.graph.me.light = light;
    let (glow, ground) = paint::textures(ui.ctx(), &t);
    let p = ui.painter().clone();
    #[allow(clippy::cast_possible_truncation, reason = "seconds for a picture that goes round")]
    let brush = Brush {
        p: &p,
        t: Tokens { ground: self::ground(&t), ..t },
        lang: cx.lang,
        lights,
        lamp: paint::lamp(lights, t.dark),
        within: ui.clip_rect(),
        motion: lights.motion,
        middle,
        tall,
        mine: 0.0,
        search: search.filter(|_| !motion::less()).map(|s| s as f32),
        wide: true,
        few: 1.0,
        pointed: None,
        glow: glow.id(),
        ground: ground.id(),
    };
    brush.draw(&scene.graph, &own, 0);
}

/// A line of words `tall` high after a small light.
fn after_light(ui: &mut Ui, round: bool, colour: Color32, tall: f32, words: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let r = 5.0;
        let (rect, _) = ui.allocate_exact_size(vec2(2.0 * r + 10.0, tall), Sense::hover());
        let at = pos2(rect.left() + r, rect.center().y);
        if round {
            ui.painter().circle_filled(at, r, colour);
        } else {
            ui.painter().rect_filled(Rect::from_center_size(at, vec2(8.0, 8.0)), 0.0, colour);
        }
        ui.vertical(words);
    });
}

/// The words under the picture, and what to press.
fn words_and_presses(ui: &mut Ui, cx: &mut Cx<'_>, words: &Words, wide: bool) {
    let t = cx.t;
    widgets::clear(ui, &t, |ui| said(ui, cx, words, wide));
}

fn said(ui: &mut Ui, cx: &mut Cx<'_>, words: &Words, wide: bool) {
    let (lang, t) = (cx.lang, cx.t);
    ui.spacing_mut().item_spacing.y = 0.0;
    if let Some((name, why)) = &words.notice {
        after_light(ui, t.look.round, t.dot_wait, 26.0, |ui| {
            note(ui, RichText::new(name).family(strong()).size(t.look.section).line_height(Some(26.0)).color(t.ink));
        });
        note(ui, RichText::new(why).size(15.0).line_height(Some(23.0)).color(t.ink));
        ui.add_space(if wide { 18.0 } else { 14.0 });
    }
    let quote = match &t.look.picture {
        Picture::Lights(l) => paint::lamp(l, t.dark).quote,
        Picture::Pillars(_) => t.seal_ink,
    };
    let [large, small] = t.look.sentence;
    let tall = (if wide { large } else { small } * 1.32).round();
    let title = |ui: &mut Ui| drop(note(ui, RichText::new(&words.title).family(strong()).size(if wide { large } else { small }).color(t.ink)));
    match words.alarm {
        Some(bad) => after_light(ui, t.look.round, if bad { t.dot_bad } else { t.dot_wait }, tall, title),
        None => title(ui),
    }
    if words.prayer {
        ui.add_space(6.0);
        note(ui, RichText::new(tr(lang, "home.prayer")).family(medium()).size(if wide { 18.0 } else { 16.0 }).color(quote));
    }
    if !words.facts.is_empty() {
        ui.add_space(if wide { 16.0 } else { 14.0 });
        facts_row(ui, cx, &words.facts, wide);
        ui.add_space(4.0);
    }
    for (i, l) in words.lines.iter().enumerate() {
        ui.add_space(if i == 0 { 10.0 } else { 3.0 });
        note(ui, RichText::new(l).size(15.0).line_height(Some(23.0)).color(t.dim));
    }
    way_line(ui, cx, words);
    ending(ui, cx, words);
    presses(ui, cx, words);
}

/// The way picked before, with the way to change it beside it.
fn way_line(ui: &mut Ui, cx: &Cx<'_>, words: &Words) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(way) = words.way {
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.add(Label::new(RichText::new(way).size(t.look.label).color(t.dim)).wrap().selectable(false));
            if widgets::word_link(ui, &t, tr(lang, "home.way.change")).clicked() {
                way::seek(ui);
            }
        });
    }
}

/// What to press, and under it what the button pressed last does or came to.
fn presses(ui: &mut Ui, cx: &mut Cx<'_>, words: &Words) {
    let (lang, t) = (cx.lang, cx.t);
    let letters = super::letters::came(cx);
    if words.presses.is_empty() && letters.is_none() {
        return;
    }
    let (tried, doing) = tried(ui, words);
    ui.add_space(16.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tokens::GAP, tokens::GAP);
        if let Some(said) = letters
            && button(ui, &t, &said, words.presses.is_empty(), true).clicked()
        {
            super::pages::go(ui, cx, super::pages::Page::Letters);
        }
        for (i, press) in words.presses.iter().enumerate() {
            let name = match press {
                Press::Do(name, _) | Press::Ways(name) => name,
                Press::Value(_) => "home.mend",
            };
            if button(ui, &t, tr(lang, name), i == 0 && !words.waits, !doing).clicked() {
                pressed(ui, cx, press);
            }
        }
    });
    if let Some(name) = tried {
        ui.add_space(12.0);
        if doing {
            widgets::stand(ui, &t, Work::Running, tr(lang, name), "", "");
        } else {
            let why = cx.snap.problem.as_deref().map(|w| crate::catalog::from_nano(lang, w)).unwrap_or_default();
            widgets::stand(ui, &t, Work::Failed, tr(lang, "home.try.failed"), &why, "");
        }
    }
}

/// How this node stands: beside each other where there is room, else under each other
/// with their names in a column.
fn facts_row(ui: &mut Ui, cx: &Cx<'_>, facts: &[(&str, String)], wide: bool) {
    let t = cx.t;
    let name = |text: &str| RichText::new(text).size(t.look.label).color(t.dim);
    let value = |text: &str| RichText::new(text).family(medium()).size(t.look.text).color(t.ink);
    if wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(36.0, 2.0);
            for (n, v) in facts {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(Label::new(name(n)).extend().selectable(false));
                    ui.add(Label::new(value(v)).extend().selectable(false));
                });
            }
        });
        return;
    }
    let column = facts.iter().map(|(n, _)| widgets::text_width(ui, n, t.look.label, egui::FontFamily::Proportional)).fold(0.0, f32::max) + 16.0;
    for (n, v) in facts {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (place, _) = ui.allocate_exact_size(vec2(column, 24.0), Sense::hover());
            // On its own, so that the value begins where the column ends and not the word.
            let at = UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center));
            ui.new_child(at).add(Label::new(name(n)).selectable(false));
            ui.add(Label::new(value(v)).wrap().selectable(false));
        });
    }
}

/// That prayers made ahead end soon, with the page that makes more; gone once it is
/// closed or more were made.
fn ending(ui: &mut Ui, cx: &mut Cx<'_>, words: &Words) {
    let Some((title, body)) = &words.ending else { return };
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(16.0);
    let (mut open, mut close) = (false, false);
    widgets::panel(ui, &t, |ui| {
        close = widgets::row(
            ui,
            t.look.control_sm + 4.0,
            |ui| drop(widgets::line(ui, RichText::new(title).family(strong()).size(t.look.text).color(t.ink))),
            |ui| widgets::icon_button(ui, &t, "x", tr(lang, "home.close")).clicked(),
        );
        note(ui, RichText::new(body).size(t.look.label).color(t.dim));
        ui.add_space(10.0);
        open = button(ui, &t, tr(lang, "apart.open"), false, true).clicked();
    });
    if close {
        ui.data_mut(|d| d.insert_temp(closed_id(), title.clone()));
    }
    if open {
        super::pages::go(ui, cx, super::pages::Page::Apart);
    }
}

fn closed_id() -> Id {
    Id::unique("ending-closed")
}

/// How long an order may take to show in what the node does, and how long what came of
/// one that did nothing is told, in seconds.
const TAKEN: f64 = 3.0;
const TOLD: f64 = 30.0;

/// The button pressed last with when that was.
type Tried = (&'static str, f64);

fn tried_id() -> Id {
    Id::unique("home-tried")
}

/// What the button pressed here last does, and whether it still does it. None once the
/// node goes on: what the node does is said in the title then.
fn tried(ui: &Ui, words: &Words) -> (Option<&'static str>, bool) {
    let Some((name, since)) = ui.data(|d| d.get_temp::<Tried>(tried_id())) else { return (None, false) };
    let gone = ui.input(|i| i.time) - since;
    let doing = gone < TAKEN || (words.seeks && gone < 5.0 * TOLD);
    // A title that already says what the node does is not said again under it.
    if !doing && (gone > TAKEN + TOLD || words.facts.len() > 2) {
        ui.data_mut(|d| d.remove::<Tried>(tried_id()));
        return (None, false);
    }
    ui.ctx().request_repaint_after(Duration::from_millis(500));
    if words.seeks { (None, false) } else { (Some(name), doing) }
}

fn pressed(ui: &Ui, cx: &mut Cx<'_>, press: &Press) {
    match press {
        Press::Do(name, order) => {
            let doing = match *name {
                "way.tor_on" => "home.try.tor",
                "home.on" => "home.try.on",
                _ => "home.try.again",
            };
            let now = ui.input(|i| i.time);
            ui.data_mut(|d| d.insert_temp::<Tried>(tried_id(), (doing, now)));
            cx.orders.extend(again(order));
        }
        Press::Ways(_) => way::seek(ui),
        Press::Value(key) => super::settings::value(ui, cx, key),
    }
}

/// The orders the first screen gives, made anew for the press.
fn again(order: &crate::link::Order) -> Option<crate::link::Order> {
    use crate::link::Order;
    match order {
        Order::Start => Some(Order::Start),
        Order::Restart => Some(Order::Restart),
        Order::Way(p) => Some(Order::Way(p.clone())),
        _ => None,
    }
}

/// What a newcomer asks, and the answers.
const ABOUT: [(&str, &str); 5] = [
    ("home.q.what", "home.a.what"),
    ("home.q.prayer", "home.a.prayer"),
    ("home.q.believer", "home.a.believer"),
    ("home.q.window", "home.a.window"),
    ("home.q.off", "home.a.off"),
];

/// The answers, over the picture; anything pressed beside them closes them.
fn about(ui: &Ui, cx: &Cx<'_>, scene: &mut Scene, button: &egui::Response) {
    // Over a button at the foot of the window, under one at its top.
    let over = button.rect.center().y > ui.ctx().content_rect().center().y;
    let (lang, t) = (cx.lang, cx.t);
    let room = ui.ctx().content_rect().shrink(12.0);
    let wide = room.width().min(430.0);
    let id = Id::unique("what-333-is");
    let shown = egui::Area::new(id)
        .order(Layer::Foreground)
        .pivot(if over { egui::Align2::RIGHT_BOTTOM } else { egui::Align2::RIGHT_TOP })
        .fixed_pos(pos2(button.rect.right().max(room.left() + wide).min(room.right()), if over { button.rect.top() - 8.0 } else { button.rect.bottom() + 8.0 }))
        .constrain_to(room)
        .show(ui.ctx(), |ui| {
            widgets::boxed(ui, &t, t.look.card, [t.surface, t.edge_strong], egui::Margin::symmetric(22, 18), false, |ui| {
                ui.set_width(wide - 46.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (q, a)) in ABOUT.iter().enumerate() {
                    ui.add_space(if i == 0 { 0.0 } else { 14.0 });
                    note(ui, RichText::new(tr(lang, q)).family(strong()).size(t.look.text).color(t.ink));
                    ui.add_space(2.0);
                    note(ui, RichText::new(tr(lang, a)).size(t.look.label).line_height(Some(21.0)).color(t.dim));
                }
                ui.add_space(12.0);
                if quiet_button(ui, &t, tr(lang, "manual.title")).clicked() {
                    super::manual::go(ui.ctx(), None, 0);
                }
            });
        });
    if super::manual::reading(ui.ctx()) || ui.input(|i| i.pointer.any_click()) && !shown.response.contains_pointer() && !button.contains_pointer() {
        scene.about = false;
    }
}

/// The button that asks what 333 is was drawn: opens and closes the answers.
fn what_is(ui: &mut Ui, cx: &Cx<'_>) -> Option<egui::Response> {
    (!chrome::asks(ui, cx)).then(|| quiet_button(ui, &cx.t, tr(cx.lang, "home.what")))
}

pub(super) fn again_press(ui: &Ui, cx: &Cx<'_>, scene: &mut Scene, ask: &egui::Response) {
    if ask.clicked() {
        scene.about = !scene.about;
        // One thing at a time stands over the picture.
        scene.picked = None;
    } else if scene.about {
        about(ui, cx, scene, ask);
    }
}

/// Where the node of `cx` stands, `status` what it says while it runs.
pub(super) fn stage_of(ui: &Ui, cx: &Cx<'_>, status: Option<&crate::status::Status>) -> Stage {
    let stage = Stage::of(&cx.snap.node, status, cx.snap.has_identity, stage::waited(ui, status));
    // How long it has been on its way is told from its start, on whatever page that was.
    stage::seeking(ui, &stage);
    stage
}

/// The words under the picture, across a window `whole` wide; what opens the answers
/// about the picture, where it is there.
fn under(ui: &mut Ui, cx: &mut Cx<'_>, words: &Words, (wide, whole): (bool, f32)) -> Option<egui::Response> {
    if wide {
        let row = ui.cursor().min;
        let side = 128.0;
        let words_at = Layout::top_down(Align::Min);
        ui.allocate_ui_with_layout(vec2((whole - side).min(860.0), 0.0), words_at, |ui| words_and_presses(ui, cx, words, true));
        let end = ui.cursor().top();
        let corner = Rect::from_min_max(pos2(row.x, end - cx.t.look.control_sm), pos2(row.x + whole, end));
        let what = |ui: &mut Ui| what_is(ui, cx);
        ui.scope_builder(UiBuilder::new().max_rect(corner).layout(Layout::right_to_left(Align::Center)), what).inner
    } else {
        words_and_presses(ui, cx, words, false);
        ui.add_space(10.0);
        ui.horizontal(|ui| what_is(ui, cx)).inner
    }
}

/// The first screen, in the window under the header.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let mut scene = std::mem::take(cx.scene);
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == Node::Running);
    let stage = stage_of(ui, cx, status);
    let epoch = cx.snap.status.as_ref().map_or_else(|| cx.snap.epoch_by_clock(), |s| s.epoch);
    let record = Record::of(&cx.snap.prayers, epoch);
    let wide = ui.available_width() >= WIDE;
    // Without it none of its lights are placed, and nothing moves.
    let drawn = cx.has("picture");
    let shown = scene.shown(ui, cx, &stage, drawn);
    let mut words = Words::of(cx, &stage, &record, *cx.mine && drawn, shown, wide);
    words.patient(cx.lang, &stage, stage::seeking(ui, &stage));
    words.seeks = stage.seeking();
    if words.alarm.is_none() {
        let closed = ui.data(|d| d.get_temp::<String>(closed_id()));
        words.ending = super::apart::soon(ui, cx).filter(|(title, _)| closed.as_ref() != Some(title));
    }
    let lights = match &cx.t.look.picture {
        _ if !drawn => None,
        Picture::Lights(l) => Some(l),
        Picture::Pillars(look) => {
            stand::show(ui, cx, &mut scene, look, &record, &words);
            *cx.scene = scene;
            return;
        }
    };
    // The words take what they need and the picture the rest; a window too small for both scrolls.
    let room = ui.clip_rect().height();
    let (foot, least) = if wide { (44.0, 300.0) } else { (20.0, 264.0) };
    let tall = (room - scene.words - foot).max(least);
    let whole = ui.max_rect().width();
    if let Some(lights) = lights {
        let (area, _) = ui.allocate_exact_size(vec2(whole, tall), Sense::hover());
        picture(ui, cx, &mut scene, lights, area, &record, &words);
    } else {
        // Words alone stand in the middle, a little up as the eye takes it.
        ui.add_space(((room - scene.words - foot) * 0.4).max(18.0));
    }
    let from = ui.cursor().top();
    ui.add_space(if wide && words.notice.is_none() { 4.0 } else { 14.0 });
    let pressed = under(ui, cx, &words, (wide, whole));
    if let Some(pressed) = pressed {
        again_press(ui, cx, &mut scene, &pressed);
    }
    let took = ui.cursor().top() - from;
    stand::keep(ui, &mut scene, whole, &words, took);
    *cx.scene = scene;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::look::standard;

    #[test]
    fn a_long_name_keeps_its_ends() {
        assert_eq!(short("333a07c4b1e95d2f86a0c3b7e418fd59"), "333a07c4b1e9…fd59");
        assert_eq!(short("333333333a07c4b1e95d2f86a0c3b7e4"), "333333333a07c4b…b7e4");
        assert_eq!(short("abc"), "abc");
    }

    #[test]
    fn the_figure_fits_with_room_around_it() {
        for (w, h, wide) in [(1100.0, 560.0, true), (1100.0, 300.0, true), (400.0, 420.0, false), (690.0, 264.0, false), (2400.0, 900.0, true)] {
            let area = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let p = Place::of(area, standard().three.ratio(), wide);
            assert!(p.middle.y - p.tall / 2.0 > 8.0 && p.tall * standard().three.ratio() < w - 20.0 && p.switch < h - 60.0, "{w}x{h}: {} {}", p.tall, p.switch);
        }
    }
}
