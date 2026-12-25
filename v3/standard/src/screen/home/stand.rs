//! The first screen of a look with pillars: the picture fills the window, what is
//! so stands below at the left and what a pillar is at the right. In
//! a narrow window the figure goes off into the distance over the words.

use super::pillars::{Board, Sight, most};
use super::record::Record;
use super::stage::Words;
use super::{Pick, Scene, again_press, card, facts, keys, paint, searched, what_is, words_and_presses};
use crate::catalog::tr;
use crate::motion;
use crate::screen::{Cx, chrome, pages};
use crate::ui::fonts::medium;
use crate::ui::look::{Picture, Pillars, View};
use crate::ui::widgets::{self, quiet_button};
use egui::{Align, FontId, Id, Label, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use n333_run_std::prayers::Prayer;

/// The room the ways down the left take from the picture.
const ASIDE: f32 = 128.0;
/// How far the ground turns after the pointer, and how far one can turn it by hand.
const LEAN: f32 = 0.05;
const TURN: (f32, f32) = (1.1, 0.42);

/// The hand on the picture: turns the ground, or picks a pillar. What it points at.
fn touch(ui: &Ui, cx: &Cx<'_>, scene: &mut Scene, area: Rect, board: &Board<'_>, record: &[Prayer]) -> (egui::Response, Option<Pick>) {
    let r = ui.interact(area, Id::unique("picture"), Sense::click_and_drag());
    let mine = *cx.mine;
    let under = |scene: &Scene, p| {
        if mine { board.hit_prayer(&super::figure(cx.t.look), record, p).map(Pick::Prayer) } else { board.hit(&scene.graph, p).map(Pick::Light) }
    };
    let turns = matches!(&cx.t.look.picture, Picture::Pillars(p) if p.turn);
    if turns && r.dragged() {
        let by = r.drag_delta();
        let (turn, tip) = scene.turned;
        scene.turned = ((turn + by.x * 0.004).clamp(-TURN.0, TURN.0), (tip + by.y * 0.003).clamp(-TURN.1, TURN.1));
        scene.picked = None;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if r.double_clicked() {
        scene.turned = (0.0, 0.0);
    }
    let pointed = r.hover_pos().filter(|_| !r.dragged()).and_then(|p| under(scene, p));
    if pointed.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if r.clicked() {
        r.request_focus();
        let hit = r.interact_pointer_pos().and_then(|p| under(scene, p));
        // Pressing this node's pillar sends its prayer again, to look at.
        if hit == Some(Pick::Light(None)) && !motion::less() {
            scene.graph.again();
        }
        scene.picked = if scene.picked == hit { None } else { hit };
    }
    keys(ui, scene, &r, mine, record.len());
    (r, pointed)
}

/// How far the ground leans after the pointer now; it follows a little behind.
fn lean(ui: &Ui, scene: &mut Scene, area: Rect) -> f32 {
    let at = ui.input(|i| i.pointer.hover_pos()).filter(|p| area.contains(*p) && !motion::less());
    let to = at.map_or(0.0, |p| (p.x - area.center().x) / area.width() * 2.0 * LEAN);
    let gone = ui.input(|i| i.stable_dt).min(0.05);
    scene.lean += (to - scene.lean) * (gone * 5.0).min(1.0);
    if (to - scene.lean).abs() > 6e-4 {
        ui.ctx().request_repaint();
    } else {
        scene.lean = to;
    }
    scene.lean
}

/// The picture: the figure in `room`, the hand on all of `area`.
fn picture(ui: &mut Ui, cx: &mut Cx<'_>, scene: &mut Scene, look: &Pillars, [area, room]: [Rect; 2], r: &Record, words: &Words) {
    let (t, wide) = (cx.t, pages::aside(ui.ctx()));
    let shown = r.shown(paint::PRAYERS);
    let own = super::figure(t.look);
    let [paper, night] = look.stone;
    let mine = scene.mine.unwrap_or_default();
    let time = if motion::less() { 0.0 } else { 0.6 };
    let high = ui.ctx().animate_value_with_time(Id::unique("pillars-high"), most(look, scene.graph.standing()), time);
    let own_high = look.many * 1.3;
    let from = if wide { look.wide } else { look.narrow };
    let view = View { yaw: from.yaw + scene.turned.0, pitch: from.pitch + scene.turned.1, far: from.far };
    let leaned = lean(ui, scene, area);
    let (glow, _) = paint::textures(ui.ctx(), &t);
    let p = ui.painter().clone();
    let search = searched(scene);
    let mut board = Board {
        p: &p,
        t,
        lang: cx.lang,
        stone: if t.dark { night } else { paper },
        motion: look.motion,
        sight: Sight::of(view, leaned, room, &scene.graph.seats, egui::lerp(high..=own_high, mine)),
        high,
        own_high,
        mine,
        search,
        wide,
        broken: ui.ctx().animate_bool_with_time(Id::unique("broken-off"), words.alarm.is_some() && words.notice.is_none(), time),
        bad: words.alarm != Some(false),
        runs: words.runs,
        pointed: None,
        glow: glow.id(),
        pixels: ui.ctx().pixels_per_point(),
        area,
    };
    let (response, pointed) = touch(ui, cx, scene, area, &board, shown);
    let pick = scene.picked.clone().or(pointed);
    board.pointed = pick.as_ref().and_then(|p| match p {
        Pick::Light(id) => scene.graph.light(id.as_deref()).map(|c| board.light(c)),
        Pick::Prayer(i) => board.prayer(&own, shown, *i),
    });
    board.draw(&scene.graph, &own, shown);
    if super::framed(ui, &response, scene) {
        t.look.card.line(&p, area.shrink(3.0), egui::Stroke::new(1.0, t.ring.gamma_multiply(0.5)), egui::StrokeKind::Inside);
    }
    if let (Some(pick), Some(at)) = (&pick, board.pointed) {
        card(ui, cx, at, pick, r, scene.picked.is_some());
    }
    let spoken =
        pick.as_ref().and_then(|p| facts(cx, p, r)).map_or_else(|| format!("{}. {}", words.title, words.legend), |(a, b)| format!("{a}. {}", b.join(". ")));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &spoken));
}

/// The figure with nobody in it but the place that waits, over the first step.
pub(in crate::screen) fn threshold(ui: &mut Ui, cx: &mut Cx<'_>, light: f32, search: Option<f64>) {
    let t = cx.t;
    let look = match &t.look.picture {
        Picture::Pillars(look) => look,
        Picture::Lights(lights) => {
            super::waiting(ui, cx, lights, light, search);
            return;
        }
    };
    let wide = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(wide, (wide * 0.4).min(220.0)), Sense::hover());
    let own = super::figure(t.look);
    if cx.scene.of != Some(t.look) {
        cx.scene.of = Some(t.look);
        cx.scene.graph.sit(own.clone());
        paint::forget(ui.ctx());
    }
    cx.scene.graph.me.light = 1.0;
    let [paper, night] = look.stone;
    let (glow, _) = paint::textures(ui.ctx(), &t);
    let board = Board {
        p: ui.painter(),
        t,
        lang: cx.lang,
        stone: if t.dark { night } else { paper },
        motion: look.motion,
        sight: Sight::of(look.wide, 0.0, rect.shrink2(vec2(4.0, 12.0)), &own, 0.0),
        high: look.few * 0.5,
        own_high: 0.0,
        mine: 0.0,
        search: None,
        wide: true,
        broken: 0.0,
        bad: false,
        runs: true,
        pointed: None,
        glow: glow.id(),
        pixels: ui.ctx().pixels_per_point(),
        area: rect,
    };
    board.draw(&cx.scene.graph, &own, &[]);
}

/// Whose prayers the picture shows, over it where the ways are not down its side:
/// two words, a line under the one that is on.
fn whose(ui: &mut Ui, cx: &mut Cx<'_>, scene: &mut Scene) {
    let (lang, t) = (cx.lang, cx.t);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 22.0;
        for (mine, key) in [(false, "home.everyone"), (true, "home.mine")] {
            let here = *cx.mine == mine;
            let g = ui.painter().layout_no_wrap(tr(lang, key).into(), FontId::new(t.look.label, medium()), if here { t.ink } else { t.dim });
            let (rect, r) = ui.allocate_exact_size(vec2(g.size().x, t.look.control), Sense::click());
            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, here, tr(lang, key)));
            let ink = if r.hovered() { t.ink } else { egui::Color32::PLACEHOLDER };
            let under = rect.center().y + g.size().y / 2.0 + 5.0;
            ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
            if here {
                ui.painter().hline(rect.x_range(), under, egui::Stroke::new(1.5, t.seal));
            }
            widgets::focus_ring(ui, rect, &r, &t, t.look.small);
            if r.clicked() && !here {
                *cx.mine = mine;
                scene.picked = None;
            }
        }
    });
}

/// The screen in a window with room beside the picture: what is so below at the
/// left, what a pillar is below at the right.
fn wide(ui: &mut Ui, cx: &mut Cx<'_>, scene: &mut Scene, look: &Pillars, r: &Record, words: &Words, clip: f32) {
    let whole = ui.max_rect().width();
    // Words too many for the window keep the picture its least height, and scroll.
    let (all, _) = ui.allocate_exact_size(vec2(whole, clip.max(scene.words + 34.0 + 300.0)), Sense::hover());
    let foot = all.bottom() - 34.0;
    let top = foot - scene.words;
    let wide = 344.0_f32.min(whole * 0.34);
    let legend = ui.painter().layout(words.legend.clone(), FontId::proportional(cx.t.look.meta), cx.t.dim, wide);
    let beside = chrome::strokes(ui, cx);
    let mut over = 0.0;
    if !beside {
        // No way down the left says whose prayers these are.
        let mut at = ui.new_child(UiBuilder::new().max_rect(all).layout(Layout::top_down(Align::Min)));
        whose(&mut at, cx, scene);
        over = at.min_rect().height();
    }
    let area = Rect::from_min_max(pos2(all.left() + if beside { ASIDE } else { 0.0 }, all.top() + over), pos2(all.right(), top - 6.0));
    // The near end of the figure is over the words, and under its far end is room for what a pillar is.
    let room = Rect::from_min_max(pos2(area.left() + 20.0, area.top() + if beside { 26.0 } else { 4.0 }), area.max);
    picture(ui, cx, scene, look, [area, room], r, words);
    // Without the line across the top, what 333 is is asked under what a pillar is.
    let below = if cx.t.look.connection { 0.0 } else { cx.t.look.control_sm + 6.0 };
    let at = pos2(all.right() - legend.size().x, foot - below - legend.size().y - 2.0).round();
    ui.painter().add(widgets::cleared(&cx.t, Rect::from_min_size(at, legend.size())));
    ui.painter().galley(at, legend, cx.t.dim);
    let place = Rect::from_min_max(pos2(all.left(), top), pos2(all.left() + (whole - wide - 32.0).min(760.0), all.bottom()));
    let mut say = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::top_down(Align::Min)));
    words_and_presses(&mut say, cx, words, true);
    let took = say.min_rect().height();
    keep(ui, scene, whole, words, took);
    if below > 0.0 {
        let corner = Rect::from_min_max(pos2(all.right() - wide, foot - cx.t.look.control_sm), pos2(all.right(), foot));
        let what = |ui: &mut Ui| quiet_button(ui, &cx.t, tr(cx.lang, "home.what"));
        let ask = ui.scope_builder(UiBuilder::new().max_rect(corner).layout(Layout::right_to_left(Align::Center)), what).inner;
        again_press(ui, cx, scene, &ask);
    }
}

/// The screen, in the window under the line of the connection.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, scene: &mut Scene, look: &Pillars, r: &Record, words: &Words) {
    let whole = ui.max_rect().width();
    let clip = ui.clip_rect().height();
    if pages::aside(ui.ctx()) {
        wide(ui, cx, scene, look, r, words, clip);
        return;
    }
    let foot = 18.0;
    let tall = (clip - scene.words - foot).max(250.0);
    let (area, _) = ui.allocate_exact_size(vec2(whole, tall), Sense::hover());
    let mut top = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::top_down(Align::Min)));
    whose(&mut top, cx, scene);
    let hand = Rect::from_min_max(pos2(area.left(), top.min_rect().bottom()), area.max);
    let room = Rect::from_min_max(pos2(area.left() + 6.0, hand.top() + 6.0), pos2(area.right() - 6.0, area.bottom() - 12.0));
    picture(ui, cx, scene, look, [hand, room], r, words);
    let from = ui.cursor().top();
    words_and_presses(ui, cx, words, false);
    if !words.legend.is_empty() {
        ui.add_space(10.0);
        widgets::clear(ui, &cx.t, |ui| ui.add(Label::new(RichText::new(&words.legend).size(cx.t.look.meta).color(cx.t.faint)).wrap().selectable(false)));
    }
    ui.add_space(4.0);
    let ask = ui.horizontal(|ui| {
        ui.add_space(-crate::ui::tokens::PAD_SM);
        what_is(ui, cx)
    });
    if let Some(ask) = ask.inner {
        again_press(ui, cx, scene, &ask);
    }
    let took = ui.cursor().top() - from;
    keep(ui, scene, whole, words, took);
}

/// The figure stays where it is while the words of a round come and go.
pub(super) fn keep(ui: &Ui, scene: &mut Scene, whole: f32, words: &Words, took: f32) {
    let spoke = (whole.round(), words.prayer);
    let took = if spoke == scene.spoke { took.max(scene.words) } else { took };
    scene.spoke = spoke;
    if (took - scene.words).abs() > 0.5 {
        scene.words = took;
        ui.ctx().request_repaint();
    }
}
