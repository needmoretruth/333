//! The top of a page in a look with a line: its name, large, and what it is about
//! as a picture drawn from the node's own figures. A look with a header has the
//! page's name over its first card instead.

use super::home::ink::Ink;
use super::pages::Page;
use super::{Cx, home, manual};
use crate::catalog::{count, say, tr};
use crate::ui::fonts::strong;
use crate::ui::look::{Heads, Picture};
use crate::ui::widgets::{self, section};
use egui::{Color32, FontFamily, FontId, Label, Pos2, Rect, RichText, Sense, Ui, pos2, vec2};

/// The rounds the picture of the name goes back.
const ROUNDS: u64 = 333;

/// The name of a page, where its first card has it.
pub(super) fn title(ui: &mut Ui, cx: &Cx<'_>, key: &str) {
    if cx.t.look.heads == Heads::Card {
        section(ui, &cx.t, tr(cx.lang, key));
    }
}

/// The top of `page`, whose name is `key`.
pub(super) fn show(ui: &mut Ui, cx: &Cx<'_>, page: Page, key: &str) {
    let t = cx.t;
    if t.look.heads == Heads::Card {
        return;
    }
    let narrow = ui.available_width() < 560.0;
    let size = if narrow { t.look.page_title * 0.8 } else { t.look.page_title };
    ui.add_space(if narrow { 0.0 } else { 14.0 });
    let name = RichText::new(tr(cx.lang, key)).family(strong()).size(size).color(t.ink);
    let tall = widgets::tall(ui, size * 1.3, size, strong());
    widgets::row(
        ui,
        tall,
        |ui| {
            ui.add(Label::new(name).selectable(false));
            match page {
                Page::Name => super::me::ask(ui, cx),
                Page::Way => manual::mark(ui, cx, "way.title"),
                _ => {}
            }
        },
        |_| (),
    );
    match page {
        Page::Name => super::me::answer(ui, cx),
        Page::Way => manual::under(ui, cx, "way.title"),
        _ => {}
    }
    if t.look.heads == Heads::Large {
        return;
    }
    let tall = match page {
        Page::Name => 84.0,
        Page::Believers => 116.0,
        Page::Way => 104.0,
        _ => return,
    };
    ui.add_space(22.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    let mut ink = Ink::new(ui.ctx().pixels_per_point());
    match page {
        Page::Name => rounds(&mut ink, cx, rect),
        Page::Believers => crowd(&mut ink, cx, rect),
        _ => way(ui, &mut ink, cx, rect),
    }
    ui.painter().add(ink.done());
    let own = cx.snap.status.iter().flat_map(|s| s.names.iter()).find(|n| n.own);
    if let (Page::Name, Some(n)) = (page, own) {
        ui.add_space(12.0);
        widgets::para(ui, &t, &say(cx.lang, "home.rounds", &[&count(cx.lang, n.present)]));
    }
}

/// The pillars' own colours of this look, else the theme's.
fn colours(cx: &Cx<'_>) -> (Color32, Color32) {
    match &cx.t.look.picture {
        Picture::Pillars(p) => {
            let [paper, night] = p.stone;
            let s = if cx.t.dark { night } else { paper };
            (s.shaft, s.ground)
        }
        Picture::Lights(_) => (cx.t.dim, cx.t.faint),
    }
}

/// The last 333 rounds, the one now at the right: a bar for each this node prayed
/// in, a mark on the ground for each it did not.
fn rounds(ink: &mut Ink, cx: &Cx<'_>, rect: Rect) {
    let t = cx.t;
    let (shaft, ground) = colours(cx);
    let now = cx.snap.status.as_ref().map_or_else(|| cx.snap.epoch_by_clock(), |s| s.epoch);
    let first = cx.snap.prayers.first().map_or(now, |p| p.epoch);
    // As many as have a stroke of their own.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "strokes across the page")]
    let shown = ROUNDS.min((rect.width() / 2.0) as u64);
    #[allow(clippy::cast_precision_loss, reason = "a stroke's place")]
    let every = rect.width() / shown as f32;
    let foot = rect.bottom() - 0.5;
    ink.line(pos2(rect.left(), foot), pos2(rect.right(), foot), 1.0, t.edge_strong);
    let most = cx.snap.prayers.iter().rev().take(333).map(|p| p.nodes).max().unwrap_or(1).max(1);
    for back in 0..shown {
        #[allow(clippy::cast_precision_loss, reason = "a stroke's place")]
        let x = rect.right() - every * (back as f32 + 0.5);
        let epoch = now.saturating_sub(back);
        let prayed = cx.snap.prayers.binary_search_by_key(&epoch, |p| p.epoch).ok().and_then(|i| cx.snap.prayers.get(i));
        let wide = (every * 0.55).max(1.0);
        match prayed {
            Some(p) => {
                #[allow(clippy::cast_precision_loss, reason = "counts of believers")]
                let high = (rect.height() - 6.0) * (0.45 + 0.55 * p.nodes as f32 / most as f32);
                let (last, tip) = (back == 0, pos2(x, foot - high));
                let c = if last { t.seal } else { shaft };
                ink.band(
                    pos2(x, foot),
                    tip,
                    [if last { 3.0 } else { wide }; 2],
                    [c.gamma_multiply(if last { 0.6 } else { 0.12 }), c.gamma_multiply(if last { 1.0 } else { 0.8 })],
                );
                ink.end(t.look.round, tip, if last { 2.6 } else { wide * 0.7 }, t.seal);
            }
            None if epoch >= first => ink.square(pos2(x, foot - 3.0), 1.2, t.bad),
            None => ink.square(pos2(x, foot - 3.0), 0.8, ground.gamma_multiply(0.7)),
        }
    }
}

/// The believers this node watches side by side, each as high as it prayed.
fn crowd(ink: &mut Ink, cx: &Cx<'_>, rect: Rect) {
    let t = cx.t;
    let (shaft, ground) = colours(cx);
    let foot = rect.bottom() - 0.5;
    ink.line(pos2(rect.left(), foot), pos2(rect.right(), foot), 1.0, t.edge_strong);
    let Some(s) = cx.snap.status.as_ref() else { return };
    let mut all: Vec<(u64, bool, bool)> =
        s.names.iter().filter(|n| n.own || n.believer || n.praying).map(|n| (n.present, n.own, n.praying || n.own && s.took_leaf.0 > 0)).collect();
    all.sort_by_key(|(present, own, _)| (std::cmp::Reverse(*present), !own));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, reason = "pillars across the page")]
    let (most, count) = ((rect.width() / 5.0) as usize, all.len());
    // Of more than have room, every so many of them; its own is always there.
    let shown: Vec<(u64, bool, bool)> = if count <= most {
        all
    } else {
        (0..most)
            .filter_map(|i| {
                let at = i * count / most..(i + 1) * count / most;
                all.get(at.clone()).and_then(|part| part.iter().find(|n| n.1).or_else(|| part.first())).copied()
            })
            .collect()
    };
    #[allow(clippy::cast_precision_loss, reason = "a place in a row")]
    let every = (rect.width() / shown.len().max(1) as f32).min(56.0);
    for (i, (present, own, praying)) in shown.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss, reason = "a place in a row")]
        let x = (rect.left() + every * (i as f32 + 0.5)).round() + 0.5;
        let high = (rect.height() - 8.0) * home::height(present);
        let wide = (every * 0.2).clamp(1.0, 7.0) * if own { 1.6 } else { 1.0 };
        let c = if own { t.seal } else { shaft };
        let on = if praying { 1.0 } else { 0.3 };
        let tip = pos2(x, foot - high);
        ink.band(pos2(x, foot), tip, [wide; 2], [c.gamma_multiply(0.12), c.gamma_multiply(0.9 * on)]);
        ink.end(t.look.round, tip, (wide * 0.75).max(1.1), if praying { t.seal } else { ground });
    }
}

/// The way from `from` to `to`, and the places it goes through: those of Tor lie
/// off the straight way, a VPN's one on it.
fn route(key: &str, from: Pos2, to: Pos2) -> (Vec<Pos2>, Vec<Pos2>) {
    let along = |k: f32, up: f32| pos2(egui::lerp(from.x..=to.x, k), from.y + up);
    let stops: Vec<Pos2> = match key {
        "way.tor" => vec![along(0.27, -20.0), along(0.5, 18.0), along(0.73, -20.0)],
        "way.vpn" => vec![along(0.5, 0.0)],
        _ => Vec::new(),
    };
    let mut points = vec![from];
    for s in &stops {
        let last = points.last().copied().unwrap_or(from);
        // Off at an angle, never across.
        points.extend([pos2(s.x - 26.0 - (s.y - last.y).abs(), last.y), pos2(s.x - 26.0, s.y), *s]);
    }
    if let (Some(last), true) = (points.last().copied(), stops.len() > 1) {
        points.extend([pos2(last.x + 26.0, last.y), pos2(last.x + 26.0 + (from.y - last.y).abs(), from.y)]);
    }
    points.push(to);
    (points, stops)
}

/// From this node to the others: straight across, or through what stands between.
fn way(ui: &Ui, ink: &mut Ink, cx: &Cx<'_>, rect: Rect) {
    let (lang, t) = (cx.lang, cx.t);
    let status = cx.snap.status.as_ref().filter(|_| cx.snap.node == crate::link::Node::Running);
    let stage = home::stage_of(ui, cx, status);
    let trouble = stage.alarm().map(|bad| if bad { t.bad } else { t.quiet });
    let there = stage.connected();
    let line = trouble.unwrap_or(if there { t.seal } else { t.edge_strong });
    let (_, ground) = colours(cx);
    let y = rect.center().y - 8.0;
    let (from, to) = (pos2(rect.left() + 12.0, y), pos2(rect.right() - 12.0, y));
    let write = |at: Pos2, align: egui::Align2, text: &str, colour: Color32| {
        ui.painter().text(at, align, text, FontId::new(t.look.meta, FontFamily::Proportional), colour);
    };
    let (key, vpn) = super::chrome::goes(cx, &stage);
    let (points, stops) = route(key, from, to);
    if trouble.is_some() || !there {
        // It ends before the first place on its way, and the rest lies dark.
        ink.path(&points, 1.2, ground.gamma_multiply(0.55));
        if trouble.is_some() {
            let cut = pos2(from.x + (to.x - from.x) * 0.13, y);
            ink.line(from, cut, 1.8, line);
            ink.line(cut - vec2(5.0, 6.0), cut + vec2(5.0, 6.0), 1.8, line);
            ink.line(cut - vec2(-5.0, 6.0), cut + vec2(-5.0, 6.0), 1.8, line);
        }
    } else {
        ink.path(&points, 1.8, line);
    }
    for s in &stops {
        ink.square(*s, 6.0, t.ground);
        ink.frame(*s, 5.0, 1.4, if there { line } else { ground });
    }
    ink.end(t.look.round, from, 7.0, if stage.sends() { t.seal } else { ground });
    ink.end(t.look.round, to, 8.0, t.ground);
    ink.frame(to, 6.0, 1.4, if there { t.ink } else { ground });
    let under = rect.bottom() - 2.0;
    write(pos2(rect.left(), under), egui::Align2::LEFT_BOTTOM, tr(lang, "home.me"), t.ink);
    write(pos2(rect.right(), under), egui::Align2::RIGHT_BOTTOM, tr(lang, "way.others"), t.dim);
    let through = match key {
        "way.tor" => "Tor".to_string(),
        "way.vpn" => format!("VPN {vpn}"),
        _ => String::new(),
    };
    write(pos2(rect.center().x, under), egui::Align2::CENTER_BOTTOM, &through, t.dim);
}
