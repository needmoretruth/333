//! How the lights are drawn: soft discs with a glow of their own, the threads to
//! the believers who took this node's prayer with the prayer going along them,
//! and the seats still empty. Everyone's prayers and this node's own are one
//! picture: going over to the other, each light moves to where the other has one.

use super::graph::{Graph, Light, WORDED, chance};
use super::seats::Seats;
use crate::catalog::{Lang, tr};
use crate::ui::fonts::medium;
use crate::ui::look::{Lamp, Lights, Motion, Picture};
use crate::ui::tokens::Tokens;
use egui::epaint::Mesh;
use egui::{Color32, FontFamily, FontId, Id, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, TextureOptions, Vec2, pos2, vec2};

/// The seats of a figure of 333, all lit: how many prayers it shows.
pub(super) const PRAYERS: usize = 333;

/// What a frame is drawn with.
pub(super) struct Brush<'a> {
    pub(super) p: &'a Painter,
    pub(super) t: Tokens,
    pub(super) lang: Lang,
    pub(super) lights: &'static Lights,
    /// Its colours in the theme now.
    pub(super) lamp: Lamp,
    /// The room the words of the picture keep to.
    pub(super) within: Rect,
    pub(super) motion: Motion,
    /// The middle of the figure and its height, in points.
    pub(super) middle: Pos2,
    pub(super) tall: f32,
    /// How far the picture went over to this node's own prayers.
    pub(super) mine: f32,
    /// Where the search for others is, in seconds, while there is one.
    pub(super) search: Option<f32>,
    /// Whether the window has room for words beside the figure.
    pub(super) wide: bool,
    /// How far there are few lights, drawn large (0 to 1).
    pub(super) few: f32,
    /// The light pointed at.
    pub(super) pointed: Option<Pos2>,
    pub(super) glow: TextureId,
    pub(super) ground: TextureId,
}

/// A colour let through by `share`.
pub(super) fn thin(c: Color32, share: f32) -> Color32 {
    c.gamma_multiply(share.clamp(0.0, 1.0))
}

/// Slow away, quick between, slow in.
pub(super) fn eased(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A light's fall-off as a texture, `side` pixels wide. With `noise` the steps
/// between two shades are broken up, so a wide faint one shows no rings.
fn fall_off(side: usize, noise: bool, colour: [f32; 3]) -> egui::ColorImage {
    let mut pixels = Vec::with_capacity(side * side);
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "pixels and shades of a small picture")]
    for i in 0..side * side {
        let half = side as f32 / 2.0;
        let (x, y) = ((i % side) as f32 + 0.5 - half, (i / side) as f32 + 0.5 - half);
        let d = (x.hypot(y) / half).min(1.0);
        let v = (1.0 - d).powi(2) * (1.0 - d * d) * 0.55 + (1.0 - d * d).max(0.0).powi(7) * 0.45;
        let shade = |k: u32, share: f32| (v * share * 255.0 + if noise && v > 0.0 { chance(i, 31 + k) } else { 0.5 }) as u8;
        let [r, g, b] = colour;
        pixels.push(Color32::from_rgba_premultiplied(shade(0, r), shade(1, g), shade(2, b), if noise { 0 } else { shade(3, 1.0) }));
    }
    egui::ColorImage::new([side, side], pixels)
}

/// The colours of `lights` in the light theme or the dark one.
pub(super) const fn lamp(lights: &Lights, dark: bool) -> Lamp {
    let [paper, night] = lights.lamps;
    if dark { night } else { paper }
}

/// Forgets the pictures of the last look.
pub(super) fn forget(ctx: &egui::Context) {
    for dark in [false, true] {
        ctx.data_mut(|d| d.remove::<(TextureHandle, TextureHandle)>(Id::unique(("home-lights", dark))));
    }
}

/// The two pictures the lights are drawn from, made once for a look.
pub(super) fn textures(ctx: &egui::Context, t: &Tokens) -> (TextureHandle, TextureHandle) {
    let id = Id::unique(("home-lights", t.dark));
    if let Some(known) = ctx.data(|d| d.get_temp::<(TextureHandle, TextureHandle)>(id)) {
        return known;
    }
    let glow = ctx.load_texture("light", fall_off(128, false, [1.0; 3]), TextureOptions::LINEAR);
    // The warmth the figure stands in: light on the dark ground.
    let ground = ctx.load_texture(
        "ground",
        fall_off(640, true, if let Picture::Lights(l) = &t.look.picture { lamp(l, t.dark).haze } else { [0.0; 3] }),
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, (glow.clone(), ground.clone())));
    (glow, ground)
}

/// A square of a texture around `at`.
pub(super) fn quad(mesh: &mut Mesh, at: Pos2, radius: f32, colour: Color32) {
    mesh.add_rect_with_uv(Rect::from_center_size(at, Vec2::splat(radius * 2.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), colour);
}

/// What a frame puts down: the glows under the discs.
struct Sheet {
    glows: Mesh,
    discs: Vec<Shape>,
}

/// How a light is drawn: its middle, its radius, how far it is on, how hot, its own shade (0 to 1), how much of it is there.
struct Spot {
    at: Pos2,
    radius: f32,
    light: f32,
    hot: f32,
    shade: f32,
    there: f32,
    /// How far it stands alone, its glow wider (0 to 1).
    alone: f32,
}

impl Brush<'_> {
    pub(super) fn place(&self, at: Vec2) -> Pos2 {
        self.middle + at * self.tall
    }

    /// The colour of a light that is on, from the deep orange to the bright one.
    fn warm(&self, shade: f32) -> Color32 {
        let [deep, bright] = self.lamp.warm;
        deep.lerp_to_gamma(bright, shade)
    }

    /// The white heart of a light, or on paper its deepest orange.
    fn heart(&self) -> Color32 {
        self.lamp.heart
    }

    /// A glow's colour: light added to the dark ground, a tint on paper.
    fn shine(&self, c: Color32, share: f32) -> Color32 {
        let c = thin(c, share * self.lights.glow);
        if self.t.night { Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), 0) } else { c }
    }

    /// A light, a circle or a square.
    fn disc(&self, at: Pos2, radius: f32, colour: Color32) -> Shape {
        if self.lights.round {
            Shape::circle_filled(at, radius, colour)
        } else {
            Shape::rect_filled(Rect::from_center_size(at, Vec2::splat(radius * 1.8)), 0.0, colour)
        }
    }

    /// The line around a light.
    fn ring(&self, at: Pos2, radius: f32, line: Stroke) -> Shape {
        if self.lights.round {
            Shape::circle_stroke(at, radius, line)
        } else {
            Shape::rect_stroke(Rect::from_center_size(at, Vec2::splat(radius * 1.8)), 0.0, line, egui::StrokeKind::Middle)
        }
    }

    /// The radius of a light of `seats`, larger while there are few.
    fn radius(&self, seats: &Seats) -> f32 {
        seats.gap * self.tall * (0.27 + 0.13 * self.few) * self.lights.size
    }

    fn spot(&self, sheet: &mut Sheet, s: &Spot) {
        let Spot { at, radius, light, hot, shade, there, alone } = *s;
        let on = (light * there).clamp(0.0, 1.0);
        let warm = self.warm(shade).lerp_to_gamma(self.heart(), hot * 0.75);
        if on > 0.01 {
            let wide = radius * (4.4 + 2.6 * hot + 3.4 * alone);
            let glow = self.warm(shade).lerp_to_gamma(self.warm(1.0), hot);
            quad(&mut sheet.glows, at, wide, self.shine(glow, on * (if self.t.night { 0.38 + 0.3 * alone } else { 0.3 } + 0.4 * hot)));
        }
        let dim = self.lamp.dim;
        let c = dim.lerp_to_gamma(warm, light);
        let small = 0.62 + 0.38 * light + 0.25 * hot;
        sheet.discs.push(self.disc(at, (radius * small).max(if light < 0.5 { 0.9 } else { 0.6 }), thin(c, there * (0.72 + 0.28 * light))));
    }

    /// The empty seats.
    fn seats(&self, sheet: &mut Sheet, seats: &Seats, there: f32, lit: impl Fn(usize) -> bool) {
        if there < 0.02 {
            return;
        }
        let ink = self.lamp.seat;
        let c = thin(ink, self.lamp.seats * there);
        let r = (seats.gap * self.tall * 0.17).max(0.55);
        for (_, s) in seats.at.iter().enumerate().filter(|(i, _)| !lit(*i)) {
            sheet.discs.push(self.disc(self.place(*s), r, c));
        }
        let Some(time) = self.search else { return };
        // The search: thin rings go out from this node and fade. A light is a prayer that
        // came, so nothing of the figure lights up while others are being looked for.
        let me = self.place(seats.at.get(seats.mine).copied().unwrap_or_default());
        for behind in [0.0, 0.5] {
            let gone = time * 0.3 - behind;
            if gone > 0.0 {
                let gone = gone.fract();
                let k = (gone * 8.0).min(1.0) * (1.0 - gone).powi(2);
                let line = Stroke::new(1.25, thin(ink, k * there * if self.t.night { 0.6 } else { 0.5 }));
                sheet.discs.push(Shape::circle_stroke(me, self.tall * (0.08 + 1.1 * gone), line));
            }
        }
    }

    /// The thread from this node's light to `c`, and the prayer going along it.
    fn thread(&self, sheet: &mut Sheet, me: Pos2, c: &Light, few: bool, there: f32) {
        let Some(gone) = c.flown(&self.motion) else { return };
        let b = self.place(c.at);
        let side = if c.at.x + c.at.y * 0.3 > 0.0 { -0.13 } else { 0.13 };
        let bend = pos2((me.x + b.x) / 2.0 + (b.y - me.y) * side, (me.y + b.y) / 2.0 - (b.x - me.x) * side);
        let on = |k: f32| {
            let (u, v) = (1.0 - k, k);
            pos2(u * u * me.x + 2.0 * u * v * bend.x + v * v * b.x, u * u * me.y + 2.0 * u * v * bend.y + v * v * b.y)
        };
        let head = eased(gone);
        let strong = there * if few { 0.72 } else { 0.4 } + if self.t.night { 0.0 } else { 0.12 * there };
        let steps = 28_u8;
        let ink = self.warm(if self.t.night { 0.55 } else { 0.1 });
        for i in 0..steps {
            let (k, l) = (f32::from(i) / f32::from(steps), f32::from(i + 1) / f32::from(steps));
            if k >= head {
                break;
            }
            // It thins out toward the one who took the prayer, and flares where the prayer is.
            let near = if gone < 1.0 { (1.0 - (head - k) * 3.2).max(0.0) } else { 0.0 };
            let c = thin(ink, (strong * (1.0 - 0.5 * k)).max(near * there));
            sheet.discs.push(Shape::line_segment([on(k), on(l.min(head))], Stroke::new(if few { 1.4 } else { 1.1 } + near, c)));
        }
        if gone < 1.0 {
            quad(&mut sheet.glows, on(head), 26.0, self.shine(self.warm(0.8), 0.95 * there));
            sheet.discs.push(self.disc(on(head), 3.4, thin(self.heart(), there)));
        }
    }

    /// Words in one line under or over a light.
    fn words(&self, text: &str, at: Pos2, size: f32, family: FontFamily, ink: Color32) {
        if ink.a() < 4 {
            return;
        }
        let g = self.p.layout_no_wrap(text.into(), FontId::new(size, family), ink);
        let room = self.within.shrink(8.0);
        let left = (at.x - g.size().x / 2.0).min(room.right() - g.size().x).max(room.left());
        let corner = pos2(left.round(), at.y.round());
        // The seats behind the words step back.
        self.p.rect_filled(Rect::from_min_size(corner, g.size()).expand2(vec2(5.0, 0.0)), 6.0, thin(self.t.ground, 0.72 * f32::from(ink.a()) / 255.0));
        self.p.galley(corner, g, ink);
    }

    /// The whole picture: `prayers` of this node, the last of them now.
    pub(super) fn draw(&self, graph: &Graph, own: &Seats, prayers: usize) {
        let (others, _) = graph.counts();
        let few = others <= WORDED;
        let radius = self.radius(&graph.seats);
        let all = 1.0 - self.mine;
        let mut sheet = Sheet { glows: Mesh::with_texture(self.glow), discs: Vec::with_capacity(graph.seats.at.len() * 2) };
        if self.lamp.haze.iter().any(|h| *h > 0.0) {
            let mut ground = Mesh::with_texture(self.ground);
            quad(&mut ground, self.middle, self.tall * 2.25, Color32::WHITE);
            self.p.add(ground);
        }
        let shared = graph.seats.at.len() == own.at.len();
        // Seats both pictures have stay; others give way.
        self.seats(&mut sheet, &graph.seats, if shared { 1.0 } else { eased(1.0 - self.mine * 2.0) }, |i| self.mine > 0.5 && shared && i < prayers);
        if !shared {
            self.seats(&mut sheet, own, eased(self.mine * 2.0 - 1.0), |i| i < prayers);
        }
        let me = self.place(graph.me.at);
        for c in graph.others.iter().filter(|c| c.took) {
            self.thread(&mut sheet, me, c, few, eased(1.0 - self.mine * 2.5));
        }
        self.crowd(&mut sheet, graph, own, radius);
        self.own_prayers(&mut sheet, own, prayers);
        self.this_node(&mut sheet, graph, own, prayers, radius);
        self.p.add(sheet.glows);
        self.p.extend(sheet.discs);
        if few && all > 0.6 {
            self.captions(graph, radius, eased(all * 2.5 - 1.5));
        }
    }

    /// The others' lights, on their way to where this node's prayers are as far
    /// as the picture went over.
    fn crowd(&self, sheet: &mut Sheet, graph: &Graph, own: &Seats, radius: f32) {
        for c in &graph.others {
            let i = c.seat_in(own, graph);
            #[allow(clippy::cast_precision_loss, reason = "a place in a row")]
            let late = i as f32 / PRAYERS as f32;
            let k = eased(self.mine * 1.7 - 0.7 * late);
            if k >= 0.999 {
                continue;
            }
            let to = own.at.get(i).copied().unwrap_or_default();
            let at = self.place(c.at + (to - c.at) * k);
            let glad = c.arrival(&self.motion).map_or(0.0, |a| (1.0 - a) * 0.8);
            let hot = c.flash.powi(2).max(glad);
            if self.pointed.is_some_and(|p| (p - self.place(c.at)).length_sq() < 1.0) {
                sheet.discs.push(self.ring(at, radius + 5.0, Stroke::new(1.4, thin(self.warm(0.6), 1.0 - k))));
            }
            // A light that flies draws a tail.
            let fast = c.speed.length();
            if fast > 0.12 && c.light > 0.2 {
                let tail = self.place(c.at - c.speed * 0.09);
                for n in 1..=5_u8 {
                    let f = f32::from(n) / 6.0;
                    quad(&mut sheet.glows, at + (tail - at) * f, radius * (3.0 - 2.0 * f), self.shine(self.warm(0.5), 0.4 * (1.0 - f) * c.light));
                }
            }
            let there = if c.is_gone() { c.light } else { 1.0 } * (1.0 - k);
            self.spot(sheet, &Spot { at, radius, light: c.light, hot, shade: chance(c.turn(), 9), there, alone: self.few });
        }
    }

    /// This node's own prayers along the strokes, the older the deeper.
    fn own_prayers(&self, sheet: &mut Sheet, own: &Seats, prayers: usize) {
        if self.mine < 0.02 {
            return;
        }
        let radius = own.gap * self.tall * 0.27 * self.lights.size;
        #[allow(clippy::cast_precision_loss, reason = "places in a row")]
        for (i, s) in own.at.iter().enumerate().take(prayers.saturating_sub(1)) {
            let k = eased(self.mine * 1.7 - 0.7 * i as f32 / PRAYERS as f32);
            if k < 0.01 {
                continue;
            }
            let new = 1.0 - (prayers - 1 - i) as f32 / prayers.max(2) as f32;
            let at = self.place(*s);
            if self.pointed.is_some_and(|p| (p - at).length_sq() < 1.0) {
                sheet.discs.push(self.ring(at, radius + 4.0, Stroke::new(1.4, self.warm(0.8))));
            }
            self.spot(sheet, &Spot { at, radius, light: 0.6 + 0.4 * new, hot: 0.0, shade: new.powi(2), there: k, alone: 0.0 });
        }
    }

    /// This node's light; among its own prayers it is the newest.
    fn this_node(&self, sheet: &mut Sheet, graph: &Graph, own: &Seats, prayers: usize, radius: f32) {
        let to = prayers.checked_sub(1).and_then(|i| own.at.get(i)).copied();
        let k = eased(self.mine);
        let at = self.place(to.map_or(graph.me.at, |to| graph.me.at + (to - graph.me.at) * k));
        let there = if to.is_none() { 1.0 - k } else { 1.0 };
        let r = (radius * 1.25).max(4.5) * (1.0 - 0.22 * k);
        let on = if to.is_some() { graph.me.light.max(k) } else { graph.me.light };
        let wide = r.mul_add(5.0, 30.0);
        quad(&mut sheet.glows, at, wide, self.shine(self.warm(0.9), on * there * if self.t.night { 0.85 } else { 0.4 }));
        let off = self.lamp.off;
        sheet.discs.push(self.disc(at, r, thin(off.lerp_to_gamma(self.heart(), on), there)));
        sheet.discs.push(self.ring(at, r + 4.6, Stroke::new(1.5, thin(off.lerp_to_gamma(self.warm(0.75), on), there * (0.55 + 0.4 * on)))));
    }

    /// Who is who, while there is room to say it.
    fn captions(&self, graph: &Graph, radius: f32, there: f32) {
        let (t, lang) = (&self.t, self.lang);
        let me = self.place(graph.me.at);
        self.words(tr(lang, "home.me"), me - vec2(0.0, (radius * 1.25).max(4.5) + 31.0), t.look.text, medium(), thin(t.ink, there));
        for c in graph.others.iter().filter(|c| !c.is_gone()) {
            // Without room for them the line under the picture says who waits.
            let there = if self.wide { there } else { there * c.light };
            let at = self.place(c.at) + vec2(0.0, radius + 8.0);
            self.words(tr(lang, "home.believer"), at, t.look.meta, FontFamily::Proportional, thin(t.dim, there * (0.6 + 0.4 * c.light)));
            let late = if self.wide { (1.0 - c.light * 2.0).max(0.0) } else { 0.0 };
            if late > 0.05 {
                self.words(tr(lang, "home.not_yet"), at + vec2(0.0, 19.0), t.look.meta, FontFamily::Proportional, thin(t.faint, there * late));
            }
        }
    }
}
