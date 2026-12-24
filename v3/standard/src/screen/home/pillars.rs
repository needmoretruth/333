//! The picture as pillars of light: the figure 333 lies on the ground and each
//! believer stands at a place of it, as high as it prayed in the last 333
//! rounds. A round ends and all sink into the ground from this node outward;
//! each prayer that arrives brings its pillar up again. The way of this node's
//! prayer runs along the ground to whoever took it.

use super::graph::{Graph, Light, WORDED, height};
use super::ink::{Ink, sharp};
use super::paint::{eased, quad, thin};
use super::seats::Seats;
use crate::catalog::{Lang, tr};
use crate::ui::look::{Motion, Pillars, Stone, View};
use crate::ui::tokens::Tokens;
use egui::epaint::{Mesh, Vertex};
use egui::{Color32, FontFamily, FontId, Painter, Pos2, Rect, TextureId, Vec2, pos2, vec2};
use n333_run_std::prayers::Prayer;

/// The ground seen from where one stands.
pub(super) struct Sight {
    turn: (f32, f32),
    tip: (f32, f32),
    far: f32,
    /// Points for a height of the figure one away, and where its middle is.
    scale: f32,
    middle: Pos2,
}

impl Sight {
    /// The figure of `seats` as large as it can be in `room` with pillars `high`,
    /// seen from `view` a little aside (`lean`).
    pub(super) fn of(view: View, lean: f32, room: Rect, seats: &Seats, high: f32) -> Self {
        let mut s = Self { turn: view.yaw.sin_cos(), tip: view.pitch.sin_cos(), far: view.far, scale: 1.0, middle: Pos2::ZERO };
        let mut around = Rect::NOTHING;
        for p in seats.lines.iter().flatten() {
            around.extend_with(s.at(*p, 0.0));
            around.extend_with(s.at(*p * 0.98, high));
        }
        if around.is_positive() {
            s.scale = (room.width() / around.width()).min(room.height() / around.height());
            s.middle = room.center() - around.center().to_vec2() * s.scale;
        }
        s.turn = (view.yaw + lean).sin_cos();
        s
    }

    /// How far the place `at` on the ground is. What stands there is as far all
    /// the way up, so a pillar is upright.
    fn away(&self, at: Vec2) -> f32 {
        let deep = -(at.x * self.turn.0 + at.y * self.turn.1);
        self.far + deep * self.tip.1
    }

    pub(super) fn at(&self, at: Vec2, up: f32) -> Pos2 {
        let across = at.x * self.turn.1 - at.y * self.turn.0;
        let deep = -(at.x * self.turn.0 + at.y * self.turn.1);
        let size = self.scale / self.away(at);
        self.middle + vec2(across, -(deep * self.tip.0 + up * self.tip.1)) * size
    }

    /// Points for a height of the figure at `at`.
    fn size(&self, at: Vec2) -> f32 {
        self.scale / self.away(at)
    }
}

/// How high the highest pillar is in a figure of `people`.
pub(super) fn most(of: &Pillars, people: usize) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "a count of people")]
    let crowd = ((people as f32 / WORDED as f32).max(1.0).ln() / (333.0_f32 / WORDED as f32).ln()).min(1.0);
    egui::lerp(of.few..=of.many, eased(crowd))
}

/// What a frame is drawn with.
pub(super) struct Board<'a> {
    pub(super) p: &'a Painter,
    pub(super) t: Tokens,
    pub(super) lang: Lang,
    pub(super) stone: Stone,
    pub(super) motion: Motion,
    pub(super) sight: Sight,
    /// How high the highest pillar of the believers is, and of this node's prayers.
    pub(super) high: f32,
    pub(super) own_high: f32,
    /// How far the picture went over to this node's own prayers.
    pub(super) mine: f32,
    /// Seconds others have been looked for, while they are.
    pub(super) search: Option<f32>,
    /// Whether each of a few can have its words.
    pub(super) wide: bool,
    /// How far the connection is broken, and whether something is to be done about it.
    pub(super) broken: f32,
    pub(super) bad: bool,
    /// Whether this node runs.
    pub(super) runs: bool,
    /// The tip pointed at.
    pub(super) pointed: Option<Pos2>,
    pub(super) glow: TextureId,
    pub(super) pixels: f32,
    /// Where the look for others is drawn: never through the words.
    pub(super) area: Rect,
}

/// The layers of a frame, from the ground up.
struct Sheet {
    /// How much of its glow each arrival keeps, so many at once do not burn out.
    calm: f32,
    pools: Mesh,
    rings: Ink,
    floor: Ink,
    up: Ink,
    glows: Mesh,
}

/// The way along the ground from `a` to `b`: along the figure's own directions, never across.
fn way(a: Vec2, b: Vec2) -> [Vec2; 5] {
    let (x, y) = (a.x + (b.x - a.x) * 0.4, a.y + (b.y - a.y) * 0.5);
    [a, vec2(x, a.y), vec2(x, y), vec2(b.x, y), b]
}

/// The part of `points` up to `share` of their length.
fn part(points: &[Vec2], share: f32) -> Vec<Vec2> {
    let steps = || points.iter().zip(points.iter().skip(1));
    let mut left = steps().map(|(a, b)| (*b - *a).length()).sum::<f32>() * share.clamp(0.0, 1.0);
    let mut out: Vec<Vec2> = points.first().copied().into_iter().collect();
    for (a, b) in steps() {
        let long = (*b - *a).length();
        if long >= left {
            out.push(*a + (*b - *a) * (left / long.max(1e-6)));
            break;
        }
        out.push(*b);
        left -= long;
    }
    out
}

impl Board<'_> {
    /// The tip of the pillar of `c`, of a figure whose highest is `high`.
    fn tip(&self, c: &Light) -> Pos2 {
        self.sight.at(c.at, c.high * self.high)
    }

    /// Where the thing picked is drawn: the tip of this node's prayer `i`.
    pub(super) fn prayer(&self, own: &Seats, record: &[Prayer], i: usize) -> Option<Pos2> {
        Some(self.sight.at(*own.at.get(i)?, self.prayed_high(record, i)))
    }

    pub(super) fn light(&self, c: &Light) -> Pos2 {
        self.tip(c)
    }

    /// How high the prayer `i` stands: by how many took it.
    fn prayed_high(&self, record: &[Prayer], i: usize) -> f32 {
        let most = record.iter().map(|p| p.nodes).max().unwrap_or(1).max(1);
        let nodes = record.get(i).map_or(0, |p| p.nodes);
        #[allow(clippy::cast_precision_loss, reason = "counts of believers")]
        let share = nodes as f32 / most as f32;
        self.own_high * (0.16 + 0.84 * share)
    }

    /// How far `p` is from the pillar between `foot` and `tip`.
    fn beside(p: Pos2, foot: Pos2, tip: Pos2) -> f32 {
        let up = tip - foot;
        let k = ((p - foot).dot(up) / up.length_sq().max(1e-6)).clamp(0.0, 1.0);
        (foot + up * k - p).length()
    }

    /// The light at `p`: `Some(None)` for this node's.
    pub(super) fn hit(&self, graph: &Graph, p: Pos2) -> Option<Option<String>> {
        let far = |c: &Light| Self::beside(p, self.sight.at(c.at, 0.0), self.tip(c));
        let slack = (graph.seats.gap * self.sight.size(Vec2::ZERO) * 0.6).clamp(5.0, 16.0);
        let near = graph.others.iter().filter(|c| !c.is_gone()).map(|c| (far(c), c)).min_by(|a, b| a.0.total_cmp(&b.0));
        let mine = far(&graph.me) / 1.5;
        match near {
            Some((d, c)) if d < mine && d <= slack => Some(Some(c.id.clone())),
            _ if mine <= slack => Some(None),
            _ => None,
        }
    }

    /// The prayer of this node at `p`.
    pub(super) fn hit_prayer(&self, own: &Seats, record: &[Prayer], p: Pos2) -> Option<usize> {
        let slack = (own.gap * self.sight.size(Vec2::ZERO) * 0.6).clamp(5.0, 16.0);
        let far = |i: usize, at: Vec2| Self::beside(p, self.sight.at(at, 0.0), self.sight.at(at, self.prayed_high(record, i)));
        let near = own.at.iter().enumerate().take(record.len()).map(|(i, at)| (i, far(i, *at))).min_by(|a, b| a.1.total_cmp(&b.1));
        near.filter(|(_, d)| *d <= slack).map(|(i, _)| i)
    }

    /// A glow's colour: light added to the dark, a tint on paper.
    fn shine(&self, c: Color32, share: f32) -> Color32 {
        let c = thin(c, share);
        if self.t.night { Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), 0) } else { c }
    }

    /// A pool of light lying on the ground around `at`, `reach` heights wide.
    fn pool(&self, mesh: &mut Mesh, at: Vec2, reach: f32, colour: Color32) {
        let first = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let pos = self.sight.at(at + vec2(x * 2.0 - 1.0, y * 2.0 - 1.0) * reach, 0.0);
            mesh.vertices.push(Vertex { pos, uv: pos2(x, y), color: colour });
        }
        mesh.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    /// A square on the ground around `at`, as a line.
    fn ring(&self, ink: &mut Ink, at: Vec2, reach: f32, width: f32, colour: Color32) {
        let c = |x: f32, y: f32| self.sight.at(at + vec2(x, y) * reach, 0.0);
        ink.path(&[c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0), c(-1.0, -1.0)], width, colour);
    }

    /// The whole picture; `record`: this node's prayers it shows, the last one now.
    pub(super) fn draw(&self, graph: &Graph, own: &Seats, record: &[Prayer]) {
        let few = graph.standing() <= WORDED;
        let mut sheet = Sheet {
            calm: 1.0,
            pools: Mesh::with_texture(self.glow),
            rings: Ink::new(self.pixels),
            floor: Ink::new(self.pixels),
            up: Ink::new(self.pixels),
            glows: Mesh::with_texture(self.glow),
        };
        self.ground(&mut sheet, graph, own, record, few);
        self.ways(&mut sheet, graph, few);
        self.stand(&mut sheet, graph, few);
        self.prayers(&mut sheet, own, record);
        if let Some(at) = self.pointed {
            sheet.up.frame(at, 9.0, 1.3, self.t.ink);
        }
        self.p.add(sheet.pools);
        self.p.with_clip_rect(self.area.intersect(self.p.clip_rect())).add(sheet.rings.done());
        self.p.add(sheet.floor.done());
        self.p.add(sheet.up.done());
        self.p.add(sheet.glows);
        self.words(graph, few);
    }

    /// Whose light falls on the ground around them, while they are few enough to tell apart.
    fn lamps(&self, graph: &Graph, few: bool) -> Vec<(Vec2, f32)> {
        if !few {
            return Vec::new();
        }
        graph.others.iter().chain([&graph.me]).map(|c| (c.at, (c.high * 1.6).min(1.0) * (1.0 - self.mine))).filter(|(_, l)| *l > 0.01).collect()
    }

    /// The figure on the ground: its outline, its places and what is under way there.
    fn ground(&self, sheet: &mut Sheet, graph: &Graph, own: &Seats, record: &[Prayer], few: bool) {
        let lamps = self.lamps(graph, few);
        let warmth = |at: Vec2| lamps.iter().map(|(l, high)| high * (-(*l - at).length_sq() / 0.075).exp()).sum::<f32>().min(1.0);
        let base = if self.runs { 0.62 } else { 0.4 };
        let trouble = if self.bad { self.t.bad } else { self.t.quiet };
        let line = self.stone.ground.lerp_to_gamma(trouble, self.broken * 0.9);
        for outline in &graph.seats.lines {
            let mut piece = 0_u32;
            for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
                let parts = ((*b - *a).length() / 0.055).ceil().max(1.0);
                let mut k = 0.0;
                while k < parts {
                    let (from, to) = (*a + (*b - *a) * (k / parts), *a + (*b - *a) * ((k + 1.0) / parts));
                    let hot = warmth((from + to) / 2.0) * (1.0 - self.broken);
                    // Broken off, every other piece of it is gone.
                    let there = if piece.is_multiple_of(2) { 1.0 } else { 1.0 - self.broken };
                    let ink = thin(line.lerp_to_gamma(self.stone.mine, hot * 0.9), there * (base + 0.38 * hot.max(self.broken)));
                    sheet.floor.line(self.sight.at(from, 0.0), self.sight.at(to, 0.0), 1.1 + 0.5 * hot, ink);
                    piece += 1;
                    k += 1.0;
                }
            }
        }
        let shared = graph.seats.at.len() == own.at.len();
        let kept = if shared { 1.0 } else { eased(1.0 - self.mine * 2.0) };
        self.places(sheet, &graph.seats, kept, |i| shared && self.mine > 0.5 && i < record.len(), &warmth);
        if !shared {
            self.places(sheet, own, eased(self.mine * 2.0 - 1.0), |i| i < record.len(), &warmth);
        }
        let Some(time) = self.search else { return };
        let me = graph.me.at;
        for behind in [0.0, 0.5] {
            let gone = time * 0.26 - behind;
            if gone > 0.0 {
                let gone = gone.fract();
                let k = (gone * 8.0).min(1.0) * (1.0 - gone).powf(1.4);
                self.ring(&mut sheet.rings, me, 0.05 + 1.25 * gone, 1.3, thin(self.stone.ground, k * 0.8));
            }
        }
    }

    /// The places of a figure where nobody stands: a mark on the ground each. The
    /// look for others lights them up as it passes.
    fn places(&self, sheet: &mut Sheet, seats: &Seats, there: f32, taken: impl Fn(usize) -> bool, warmth: &impl Fn(Vec2) -> f32) {
        if there < 0.02 {
            return;
        }
        let half = seats.gap * 0.11;
        let me = seats.at.get(seats.mine).copied().unwrap_or_default();
        for (_, s) in seats.at.iter().enumerate().filter(|(i, _)| !taken(*i)) {
            let hot = warmth(*s);
            let passed = self.search.map_or(0.0, |time| {
                let far = (*s - me).abs().max_elem();
                [0.0, 0.5].iter().map(|behind| time * 0.26 - behind).filter(|g| *g > 0.0).fold(0.0, |most: f32, g| {
                    let g = g.fract();
                    let front = 0.05 + 1.25 * g;
                    // It stays lit a little after the front went by.
                    let after = front - far;
                    most.max(if after > 0.0 { (-after / 0.16).exp() * (1.0 - g).powf(0.8) } else { 0.0 })
                })
            });
            let ink = self.stone.ground.lerp_to_gamma(self.stone.mine, hot);
            let share = there * (0.34 + 0.6 * hot + 0.6 * passed).min(1.0) * if self.runs { 1.0 } else { 0.7 };
            let c = |x: f32, y: f32| self.sight.at(*s + vec2(x, y) * (half * (1.0 + 0.5 * hot + 0.7 * passed)), 0.0);
            sheet.floor.face([c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)], [thin(ink, share); 4]);
        }
    }

    /// The ways of this node's prayer, along the ground, and the prayer going along them.
    fn ways(&self, sheet: &mut Sheet, graph: &Graph, few: bool) {
        let there = eased(1.0 - self.mine * 2.5);
        let me = graph.me.at;
        if self.broken > 0.02 && there > 0.0 {
            // Cut off on both sides.
            let trouble = if self.bad { self.t.bad } else { self.t.quiet };
            for side in [-1.0, 1.0] {
                let (from, to) = (self.sight.at(me + vec2(side * 0.05, 0.0), 0.0), self.sight.at(me + vec2(side * 0.3, 0.0), 0.0));
                sheet.floor.line(from, to, 1.6, thin(trouble, self.broken * there));
                let (up, down) = (self.sight.at(me + vec2(side * 0.3, -0.05), 0.0), self.sight.at(me + vec2(side * 0.3, 0.05), 0.0));
                sheet.floor.line(up, down, 1.6, thin(trouble, self.broken * there));
            }
        }
        if there < 0.01 {
            return;
        }
        for c in graph.others.iter().filter(|c| c.trail > 0.01) {
            let gone = c.flown(&self.motion).unwrap_or(1.0);
            let points = way(me, c.at);
            let went = part(&points, eased(gone));
            let ink = thin(self.stone.mine, there * c.trail * if few { 0.9 } else { 0.62 });
            let drawn: Vec<Pos2> = went.iter().map(|p| self.sight.at(*p, 0.0)).collect();
            sheet.floor.path(&drawn, if few { 1.5 } else { 1.0 }, ink);
            if few {
                for p in drawn.iter().skip(1).take(3).take(drawn.len().saturating_sub(2)) {
                    sheet.floor.square(*p, 3.4, thin(self.t.ground, there * c.trail));
                    sheet.floor.frame(*p, 3.0, 1.2, ink);
                }
            }
            if let (true, Some(head)) = (gone < 1.0, drawn.last()) {
                quad(&mut sheet.glows, *head, 30.0, self.shine(self.stone.mine, 0.85 * there));
                sheet.up.square(*head, 2.6, thin(self.stone.heart, there));
            }
        }
    }

    /// The pillars, the furthest first.
    fn stand(&self, sheet: &mut Sheet, graph: &Graph, few: bool) {
        let mut all: Vec<(f32, &Light, bool)> = graph.others.iter().map(|c| (self.sight.away(c.at), c, false)).collect();
        all.push((self.sight.away(graph.me.at), &graph.me, true));
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let last = graph.others.len().max(1);
        let arriving: f32 = graph.others.iter().map(|c| c.flash.powi(2)).sum();
        sheet.calm = (150.0 / arriving.max(150.0)).sqrt();
        for (_, c, me) in all {
            // Going over to its own prayers the others sink where they stand, one after another.
            #[allow(clippy::cast_precision_loss, reason = "a turn among the lights")]
            let late = (c.turn() % last) as f32 / last as f32;
            let there = 1.0 - eased(self.mine * 1.7 - 0.7 * late);
            if there < 0.004 {
                continue;
            }
            let high = c.high * self.high * there;
            if few {
                self.prism(sheet, c, me, high, there);
            } else {
                self.stem(sheet, graph, c, me, high, there);
            }
        }
    }

    /// One of a crowd: a thread of light with a bright end.
    fn stem(&self, sheet: &mut Sheet, graph: &Graph, c: &Light, me: bool, high: f32, there: f32) {
        let foot = sharp(self.sight.at(c.at, 0.0), self.pixels);
        let size = self.sight.size(c.at);
        let thick = (graph.seats.gap * size * 0.17).clamp(0.9, 3.0);
        if high < 0.004 {
            // Not prayed yet, a small light on the ground; this node's a square of its own.
            let (half, ink) = if me {
                (thick * 1.6, if self.runs { self.stone.mine } else { self.stone.ground })
            } else {
                (thick * 0.6, thin(self.stone.tip, 0.6 * (1.0 - c.light)))
            };
            sheet.up.square(foot, half, thin(ink, there));
            return;
        }
        let tip = pos2(foot.x, self.sight.at(c.at, high).y);
        let ours = me || c.took;
        let hot = c.flash.powi(2).max(c.arrival(&self.motion).map_or(0.0, |a| 1.0 - a));
        let ink = if ours { self.stone.mine } else { self.stone.shaft.lerp_to_gamma(self.stone.tip, hot * 0.7) };
        // Whoever stands further off is a little fainter.
        let near = 1.0 - 0.3 * ((self.sight.away(c.at) - self.sight.far) + 0.5).clamp(0.0, 1.0);
        let wide = thick
            * if me {
                2.6
            } else if c.took {
                1.5
            } else {
                1.0
            };
        sheet.up.band(foot, tip, [wide; 2], [thin(ink, if ours { 0.3 } else { 0.1 }), thin(ink, near * if ours { 1.0 } else { 0.86 })]);
        let head = if ours { self.stone.heart } else { self.stone.tip.lerp_to_gamma(self.stone.heart, hot) };
        // It goes out as it comes down to the ground.
        let lit = near * (c.high / height(0)).min(1.0);
        sheet.up.square(tip, wide * if ours { 0.85 } else { 0.72 + 0.6 * hot }, thin(head, lit));
        if ours || hot > 0.02 {
            let calm = sheet.calm;
            let reach = if me { 58.0 } else { 20.0 + 14.0 * hot };
            quad(
                &mut sheet.glows,
                tip,
                reach,
                self.shine(self.stone.mine, there * if ours { 0.55 } else { 0.0_f32 }.max(hot * 0.5 * calm) * if self.t.night { 1.0 } else { 0.7 }),
            );
        }
        if me {
            // Its own is found by the line that stands on it.
            sheet.up.line(tip - vec2(0.0, wide), tip - vec2(0.0, 40.0), 1.0, thin(self.t.ink, 0.7 * there));
        }
    }

    /// One of a few: a pillar with its faces, on the light it throws, and the line of
    /// the height all 333 rounds make over it.
    fn prism(&self, sheet: &mut Sheet, c: &Light, me: bool, high: f32, there: f32) {
        let on = if me { c.light } else { 1.0 };
        let ink = if me { self.stone.ground.lerp_to_gamma(self.stone.mine, on) } else { self.stone.shaft };
        let ink = if c.took { self.stone.mine } else { ink };
        let hot = c.flash.powi(2).max(c.arrival(&self.motion).map_or(0.0, |a| (1.0 - a) * 0.8));
        let half = if me { 0.027 } else { 0.021 };
        let foot = |x: f32, y: f32| self.sight.at(c.at + vec2(x, y) * half, 0.0);
        let shows = there * if c.is_gone() { c.light } else { 1.0 };
        // Its place, whether it prayed or not.
        let place = [foot(-1.0, -1.0), foot(1.0, -1.0), foot(1.0, 1.0), foot(-1.0, 1.0)];
        sheet.floor.face(place, [thin(self.t.ground, shows); 4]);
        let [a, b, d, e] = place;
        sheet.floor.path(&[a, b, d, e, a], 1.3, thin(ink, shows * 0.9));
        if self.runs && self.broken < 0.5 {
            self.scale(sheet, c, high, thin(self.stone.ground, 0.55 * shows * (1.0 - self.broken)));
        }
        if c.flash > 0.01 {
            let gone = 1.0 - c.flash;
            self.ring(&mut sheet.floor, c.at, half + 0.34 * gone, 1.4, thin(self.stone.mine, c.flash * c.flash * there));
        }
        if high < 0.004 {
            if me && self.runs {
                self.pool(&mut sheet.pools, c.at, 0.2, self.shine(self.stone.mine, 0.45 * on * there));
                sheet.up.face(place, [thin(self.stone.mine, 0.85 * on * shows); 4]);
            }
            return;
        }
        let top = |x: f32, y: f32| self.sight.at(c.at + vec2(x, y) * half, high);
        let (low, full) = (thin(ink, 0.10), thin(ink.lerp_to_gamma(self.stone.heart, 0.35 * hot), 0.96));
        let (dim, side) = (thin(ink, 0.05), thin(ink, 0.55));
        // The two faces towards the eye: the one along the line of writing, and the one at its end.
        let lean = if self.sight.turn.0 < 0.0 { -1.0 } else { 1.0 };
        sheet.up.face([foot(lean, 1.0), foot(lean, -1.0), top(lean, -1.0), top(lean, 1.0)], [dim, dim, side, side]);
        sheet.up.face([foot(-1.0, 1.0), foot(1.0, 1.0), top(1.0, 1.0), top(-1.0, 1.0)], [low, low, full, full]);
        for (x, y) in [(-1.0, 1.0), (1.0, 1.0), (lean, -1.0)] {
            sheet.up.band(foot(x, y), top(x, y), [1.0; 2], [thin(ink, 0.2), thin(self.stone.heart.lerp_to_gamma(ink, 0.5), 0.9)]);
        }
        sheet.up.face([top(-1.0, -1.0), top(1.0, -1.0), top(1.0, 1.0), top(-1.0, 1.0)], [thin(self.stone.heart, 1.0); 4]);
        sheet.up.path(&[top(-1.0, -1.0), top(1.0, -1.0), top(1.0, 1.0), top(-1.0, 1.0), top(-1.0, -1.0)], 1.0, self.stone.heart);
        let paper = if self.t.night { 1.0 } else { 0.62 };
        let tip = self.sight.at(c.at, high);
        quad(&mut sheet.glows, tip, if me { 92.0 } else { 60.0 } * (1.0 + 0.5 * hot), self.shine(self.stone.mine, (0.6 + 0.4 * hot) * paper * there));
        quad(&mut sheet.glows, tip, if me { 34.0 } else { 24.0 }, self.shine(self.stone.mine, 0.7 * paper * there));
        self.pool(
            &mut sheet.pools,
            c.at,
            0.34 + 0.16 * c.high,
            self.shine(self.stone.mine, (0.34 + 0.4 * hot) * paper * there * (high / self.high * 2.0).min(1.0)),
        );
    }

    /// The height every one of the last 333 rounds makes, with a stroke at each third.
    fn scale(&self, sheet: &mut Sheet, c: &Light, high: f32, ink: Color32) {
        let at = |share: f32| self.sight.at(c.at, share * self.high);
        sheet.up.line(self.sight.at(c.at, high), at(1.0), 1.0, ink);
        for n in [111, 222, 333] {
            let p = at(height(n));
            sheet.up.line(p - vec2(5.0, 0.0), p + vec2(5.0, 0.0), 1.0, ink);
        }
    }

    /// This node's own prayers along the strokes, as high as many took each; the
    /// last one bright.
    fn prayers(&self, sheet: &mut Sheet, own: &Seats, record: &[Prayer]) {
        if self.mine < 0.02 {
            return;
        }
        let mut all: Vec<(usize, Vec2)> = own.at.iter().copied().enumerate().take(record.len()).collect();
        all.sort_by(|a, b| self.sight.away(b.1).total_cmp(&self.sight.away(a.1)));
        #[allow(clippy::cast_precision_loss, reason = "a turn among the prayers")]
        for (i, at) in all {
            let k = eased(self.mine * 1.7 - 0.7 * i as f32 / record.len().max(1) as f32);
            if k < 0.01 {
                continue;
            }
            let last = i + 1 == record.len();
            let foot = sharp(self.sight.at(at, 0.0), self.pixels);
            let tip = pos2(foot.x, self.sight.at(at, self.prayed_high(record, i) * k).y);
            let thick = (own.gap * self.sight.size(at) * 0.13).clamp(1.2, 4.0) * if last { 1.7 } else { 1.0 };
            let ink = if last { self.stone.mine } else { self.stone.shaft.lerp_to_gamma(self.stone.mine, 0.55) };
            sheet.up.band(foot, tip, [thick; 2], [thin(ink, 0.1 * k), thin(ink, 0.9 * k)]);
            sheet.up.square(tip, thick * 0.75, thin(if last { self.stone.heart } else { self.stone.tip }, k));
            if last {
                quad(&mut sheet.glows, tip, 52.0, self.shine(self.stone.mine, 0.75 * k));
            }
        }
    }

    /// One line of words that begins at `at`, or ends there where it has no room.
    fn say(&self, text: &str, at: Pos2, size: f32, ink: Color32) {
        if ink.a() < 4 {
            return;
        }
        let g = self.p.layout_no_wrap(text.into(), FontId::new(size, FontFamily::Proportional), ink);
        let right = self.p.clip_rect().right() - 8.0;
        let left = if at.x + 14.0 + g.size().x < right { at.x + 14.0 } else { at.x - 14.0 - g.size().x };
        let corner = pos2(left.round(), (at.y - g.size().y / 2.0).round());
        // The pillars behind the words step back.
        self.p.rect_filled(Rect::from_min_size(corner, g.size()).expand2(vec2(4.0, 1.0)), 0.0, thin(self.t.ground, 0.8 * f32::from(ink.a()) / 255.0));
        self.p.galley(corner, g, ink);
    }

    /// Who is who.
    fn words(&self, graph: &Graph, few: bool) {
        let (t, lang) = (&self.t, self.lang);
        let there = eased((1.0 - self.mine) * 2.5 - 1.5);
        let me = self.tip(&graph.me);
        let up = if few || graph.me.high < 0.01 { 0.0 } else { 40.0 };
        self.say(tr(lang, "home.me"), me - vec2(if up > 0.0 { 8.0 } else { 0.0 }, up), t.look.text, thin(t.ink, there));
        if !few {
            return;
        }
        for c in graph.others.iter().filter(|c| !c.is_gone()) {
            let there = if self.wide { there } else { there * c.light };
            self.say(tr(lang, "home.believer"), self.tip(c), t.look.meta, thin(t.dim, there));
            let late = if self.wide { (1.0 - c.light * 2.0).max(0.0) } else { 0.0 };
            if late > 0.05 {
                self.say(tr(lang, "home.not_yet"), self.tip(c) + vec2(0.0, 19.0), t.look.meta, thin(t.faint, there * late));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::look::{Picture, file, standard};

    /// The pillars as they are where a look says no more of them.
    fn plain() -> Pillars {
        let Picture::Pillars(p) = file::of_text("format = 1\n[picture]\nkind = \"pillars\"\n").picture else { return Pillars::default() };
        p
    }

    #[test]
    fn the_figure_and_its_highest_pillars_are_in_the_room() {
        let look = &plain();
        let seats = Seats::new(&standard().three, 333);
        for (view, w, h) in [(look.wide, 900.0, 480.0), (look.wide, 1900.0, 700.0), (look.narrow, 400.0, 420.0), (look.narrow, 300.0, 264.0)] {
            let room = Rect::from_min_size(pos2(20.0, 30.0), vec2(w, h));
            let s = Sight::of(view, 0.0, room, &seats, look.few);
            for p in &seats.at {
                assert!(room.expand(1.0).contains(s.at(*p, 0.0)) && room.expand(1.0).contains(s.at(*p, look.few * 0.98)), "{w}x{h} {p:?}");
            }
            let up = s.at(vec2(0.2, 0.1), 0.3) - s.at(vec2(0.2, 0.1), 0.0);
            assert!(up.x.abs() < 0.01 && up.y < 0.0, "a pillar is upright");
        }
    }

    #[test]
    fn a_way_goes_along_the_figure_and_ends_where_it_leads() {
        let (a, b) = (vec2(0.1, 0.0), vec2(-0.7, 0.4));
        let points = way(a, b);
        assert!(points.iter().zip(points.iter().skip(1)).all(|(p, q)| (p.x - q.x).abs() < 1e-6 || (p.y - q.y).abs() < 1e-6));
        assert_eq!(part(&points, 0.0).last(), Some(&a));
        assert!(part(&points, 1.0).last().is_some_and(|p| (*p - b).length() < 1e-4));
    }

    #[test]
    fn a_crowd_stands_lower_than_a_few() {
        let look = &plain();
        assert!((most(look, 3) - look.few).abs() < 1e-6 && (most(look, 3000) - look.many).abs() < 1e-6);
        assert!(most(look, 40) < look.few && most(look, 40) > look.many);
    }
}
