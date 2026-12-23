//! The places of the figure 333. Each 3 is the 3 of the window's own typeface,
//! IBM Plex Sans KR Bold, and its places are spread evenly inside its outline: a
//! row along the edge, straight at the ends of the stroke, and the rest where
//! each has the same room as its neighbours. Any number of places can be asked
//! for, so 333 people and a hundred thousand make the same 3, coarser or finer.

use egui::{Vec2, vec2};
use std::collections::VecDeque;

/// The outline of the 3 of IBM Plex Sans KR Bold (SIL Open Font License 1.1), as
/// the font holds it: points in font units from the top left, `false` for the
/// control point of a curve.
const OUTLINE: [(f32, f32, bool); 56] = [
    (246.0, 288.0, true),
    (302.0, 288.0, false),
    (353.0, 245.0, false),
    (353.0, 213.0, true),
    (353.0, 206.0, true),
    (353.0, 168.0, false),
    (304.0, 122.0, false),
    (259.0, 122.0, true),
    (217.0, 122.0, false),
    (143.0, 165.0, false),
    (117.0, 205.0, true),
    (23.0, 117.0, true),
    (43.0, 91.0, false),
    (89.0, 48.0, false),
    (147.0, 17.0, false),
    (219.0, 0.0, false),
    (264.0, 0.0, true),
    (320.0, 0.0, false),
    (411.0, 26.0, false),
    (476.0, 75.0, false),
    (511.0, 143.0, false),
    (511.0, 185.0, true),
    (511.0, 218.0, false),
    (490.0, 272.0, false),
    (453.0, 312.0, false),
    (405.0, 337.0, false),
    (378.0, 342.0, true),
    (378.0, 348.0, true),
    (409.0, 354.0, false),
    (462.0, 381.0, false),
    (501.0, 423.0, false),
    (523.0, 480.0, false),
    (523.0, 516.0, true),
    (523.0, 563.0, false),
    (485.0, 639.0, false),
    (415.0, 693.0, false),
    (317.0, 722.0, false),
    (258.0, 722.0, true),
    (205.0, 722.0, false),
    (123.0, 700.0, false),
    (62.0, 663.0, false),
    (17.0, 615.0, false),
    (0.0, 588.0, true),
    (111.0, 502.0, true),
    (134.0, 545.0, false),
    (201.0, 600.0, false),
    (258.0, 600.0, true),
    (309.0, 600.0, false),
    (366.0, 549.0, false),
    (366.0, 505.0, true),
    (366.0, 499.0, true),
    (366.0, 456.0, false),
    (301.0, 413.0, false),
    (244.0, 413.0, true),
    (181.0, 413.0, true),
    (181.0, 288.0, true),
];
/// The size of the outline, and how wide a 3 is for its height.
const SIZE: Vec2 = vec2(523.0, 722.0);
pub(super) const WIDE: f32 = SIZE.x / SIZE.y;
/// The room between two 3s for their height.
const BETWEEN: f32 = 0.12;
/// How wide the whole figure is for its height.
pub(super) const RATIO: f32 = 3.0 * WIDE + 2.0 * BETWEEN;
/// Up to this many are the 333 places the figure has when few pray.
pub(super) const FEW: usize = 333;

/// The places of the whole figure, its height 1, from its middle.
#[derive(Clone, Debug, Default)]
pub(super) struct Seats {
    /// The first 3's, then the second's, then the third's, each in the order the 3 is written.
    pub(super) at: Vec<Vec2>,
    /// The room between two neighbours.
    pub(super) gap: f32,
    /// The place at the joint of the middle 3.
    pub(super) mine: usize,
}

/// The outline as points along it, its height 1, around its middle.
fn outline() -> Vec<Vec2> {
    let point = |i: usize| OUTLINE.get(i % OUTLINE.len()).copied().unwrap_or_default();
    let place = |x: f32, y: f32| (vec2(x, y) - SIZE / 2.0) / SIZE.y;
    let mut out: Vec<Vec2> = Vec::new();
    for i in 0..OUTLINE.len() {
        let (a, b, c) = (point(i + OUTLINE.len() - 1), point(i), point(i + 1));
        let (p, q, r) = (place(a.0, a.1), place(b.0, b.1), place(c.0, c.1));
        if b.2 {
            out.push(q);
            continue;
        }
        let from = if a.2 { p } else { (p + q) / 2.0 };
        let to = if c.2 { r } else { (q + r) / 2.0 };
        for k in 1..=8_u8 {
            let t = f32::from(k) / 8.0;
            out.push(from * (1.0 - t) * (1.0 - t) + q * 2.0 * t * (1.0 - t) + to * t * t);
        }
    }
    out.dedup_by(|a, b| (*a - *b).length_sq() < 1e-10);
    out
}

/// The sides of a closed line.
fn sides(line: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    line.iter().copied().zip(line.iter().copied().cycle().skip(1))
}

/// How far `p` is from the closed line.
fn from_line(p: Vec2, line: &[Vec2]) -> f32 {
    sides(line)
        .map(|(a, b)| {
            let ab = b - a;
            let k = ((p - a).dot(ab) / ab.length_sq().max(1e-12)).clamp(0.0, 1.0);
            (p - a - ab * k).length_sq()
        })
        .fold(f32::MAX, f32::min)
        .sqrt()
}

/// Whether `p` is inside the closed line.
fn inside(p: Vec2, line: &[Vec2]) -> bool {
    sides(line).filter(|(a, b)| (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x).count() % 2 == 1
}

/// The line `deep` inside `line`, as points close to each other.
fn inner(line: &[Vec2], deep: f32) -> Vec<Vec2> {
    let step = deep / 12.0;
    let mut out = Vec::new();
    for (a, b) in sides(line) {
        let way = (b - a).normalized();
        let side = vec2(-way.y, way.x) * deep;
        let n = ((b - a).length() / step).ceil().max(1.0);
        let mut k = 0.0;
        while k < n {
            let on = a + (b - a) * ((k + 0.5) / n);
            for p in [on + side, on - side] {
                if inside(p, line) && from_line(p, line) > deep - step * 0.15 {
                    out.push(p);
                }
            }
            k += 1.0;
        }
    }
    out
}

/// Places every `gap` along the closed line `line`, one at each of its corners.
fn along(line: &[Vec2], gap: f32) -> Vec<Vec2> {
    let n = line.len();
    let at = |i: usize| line.get(i % n).copied().unwrap_or_default();
    let reach = |i: usize, forward: bool| {
        // The point a third of a gap away.
        let (from, mut j) = (at(i), i + if forward { 0 } else { n });
        for _ in 0..n {
            j = if forward { j + 1 } else { j - 1 };
            if (at(j) - from).length() > gap * 0.4 {
                break;
            }
        }
        (at(j) - from).normalized()
    };
    // How straight the line goes on at each point: a corner is where it is least.
    let straight: Vec<f32> = (0..n).map(|i| -reach(i, true).dot(reach(i, false))).collect();
    let near = |i: usize, j: usize| (at(i) - at(j)).length() < gap * 0.7;
    let turn = |i: usize| straight.get(i % n).copied().unwrap_or(1.0);
    let mut corners: Vec<usize> = Vec::new();
    for i in (0..n).filter(|i| turn(*i) < 0.72) {
        let best = (0..n).filter(|j| near(i, *j)).min_by(|a, b| turn(*a).total_cmp(&turn(*b)));
        if best == Some(i) {
            corners.push(i);
        }
    }
    if corners.is_empty() {
        corners.push(0);
    }
    let mut out = Vec::new();
    for (k, from) in corners.iter().enumerate() {
        let to = corners.get(k + 1).copied().unwrap_or_else(|| corners.first().copied().unwrap_or(0) + n);
        let long: f32 = (*from..to).map(|i| (at(i + 1) - at(i)).length()).sum();
        let parts = (long / gap).round().max(1.0);
        let every = long / parts;
        let (mut gone, mut next) = (0.0, 0.0);
        for i in *from..to {
            if gone >= next - every * 1e-3 && next < long - every * 0.5 {
                out.push(at(i));
                next += every;
            }
            gone += (at(i + 1) - at(i)).length();
        }
    }
    out
}

/// Points looked up by where they are.
struct Near {
    cell: f32,
    wide: usize,
    cells: Vec<Vec<usize>>,
}

impl Near {
    fn cell_of(cell: f32, wide: usize, p: Vec2) -> (usize, usize) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a cell of the grid over the figure")]
        let of = |v: f32| (((v + 0.7) / cell).max(0.0) as usize).min(wide - 1);
        (of(p.x), of(p.y))
    }

    fn new(points: &[Vec2], cell: f32) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the cells across the figure")]
        let wide = (1.4 / cell).ceil().max(1.0) as usize;
        let mut cells = vec![Vec::new(); wide * wide];
        for (i, p) in points.iter().enumerate() {
            let (x, y) = Self::cell_of(cell, wide, *p);
            if let Some(c) = cells.get_mut(y * wide + x) {
                c.push(i);
            }
        }
        Self { cell, wide, cells }
    }

    /// The point next to `p` other than `but`, with how far it is (squared).
    fn next(&self, points: &[Vec2], p: Vec2, but: Option<usize>) -> Option<(usize, f32)> {
        let (x, y) = Self::cell_of(self.cell, self.wide, p);
        for reach in 1..self.wide.max(2) {
            let mut best: Option<(usize, f32)> = None;
            for v in y.saturating_sub(reach)..=(y + reach).min(self.wide - 1) {
                for u in x.saturating_sub(reach)..=(x + reach).min(self.wide - 1) {
                    for i in self.cells.get(v * self.wide + u).into_iter().flatten().filter(|i| but != Some(**i)) {
                        let d = points.get(*i).map_or(f32::MAX, |q| (*q - p).length_sq());
                        if best.is_none_or(|(_, b)| d < b) {
                            best = Some((*i, d));
                        }
                    }
                }
            }
            #[allow(clippy::cast_precision_loss, reason = "cells looked through")]
            if best.is_some_and(|(_, d)| d.sqrt() <= self.cell * reach as f32) {
                return best;
            }
        }
        None
    }
}

/// `n` places in a 3 with a row along its edge at `gap`; none when the row alone is more.
fn spread(line: &[Vec2], ground: &[Vec2], n: usize, gap: f32, deep: f32, turns: usize) -> Option<Vec<Vec2>> {
    let mut at = along(&inner(line, deep), gap);
    let fixed = at.len();
    if fixed > n || fixed == 0 {
        return None;
    }
    // The rest begin as far from everyone as they can.
    let mut far: Vec<f32> = {
        let near = Near::new(&at, gap);
        ground.iter().map(|g| near.next(&at, *g, None).map_or(0.0, |(_, d)| d)).collect()
    };
    if n - fixed <= 1500 {
        while at.len() < n {
            let i = far.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i)?;
            let p = *ground.get(i)?;
            at.push(p);
            for (f, g) in far.iter_mut().zip(ground) {
                *f = f.min((*g - p).length_sq());
            }
        }
    } else {
        let free: Vec<Vec2> = ground.iter().zip(&far).filter(|(_, f)| f.sqrt() > gap * 0.6).map(|(g, _)| *g).collect();
        let want = n - fixed;
        at.extend((0..want).filter_map(|i| free.get((i * free.len() + free.len() / 2) / want)));
    }
    for _ in 0..turns {
        let near = Near::new(&at, gap);
        let mut sum = vec![(Vec2::ZERO, 0.0_f32); at.len()];
        for g in ground {
            if let Some(s) = near.next(&at, *g, None).and_then(|(i, _)| sum.get_mut(i)) {
                *s = (s.0 + *g, s.1 + 1.0);
            }
        }
        for (p, (s, k)) in at.iter_mut().zip(sum).skip(fixed) {
            if k > 0.0 {
                *p = s / k;
            }
        }
    }
    Some(at)
}

/// The places in the order the 3 is written, from the end of its upper stroke.
fn written(at: Vec<Vec2>, gap: f32) -> Vec<Vec2> {
    let start = at.iter().enumerate().min_by(|a, b| (*a.1 - vec2(-0.33, -0.34)).length_sq().total_cmp(&(*b.1 - vec2(-0.33, -0.34)).length_sq()));
    let Some((start, _)) = start else { return at };
    let mut way = vec![f32::MAX; at.len()];
    let mut next = VecDeque::from([start]);
    if let Some(w) = way.get_mut(start) {
        *w = 0.0;
    }
    let cells = Near::new(&at, gap * 1.8);
    while let Some(i) = next.pop_front() {
        let (Some(p), Some(w)) = (at.get(i).copied(), way.get(i).copied()) else { continue };
        let (x, y) = Near::cell_of(cells.cell, cells.wide, p);
        for v in y.saturating_sub(1)..=(y + 1).min(cells.wide - 1) {
            for u in x.saturating_sub(1)..=(x + 1).min(cells.wide - 1) {
                for j in cells.cells.get(v * cells.wide + u).into_iter().flatten() {
                    let far = at.get(*j).map_or(f32::MAX, |q| (*q - p).length());
                    if far < gap * 1.75
                        && let Some(to) = way.get_mut(*j).filter(|to| w + far < **to - 1e-6)
                    {
                        *to = w + far;
                        next.push_back(*j);
                    }
                }
            }
        }
    }
    let mut order: Vec<(f32, Vec2)> = way.into_iter().zip(at).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    order.into_iter().map(|(_, p)| p).collect()
}

/// `n` places in one 3, its height 1, around its middle, and the room between them.
#[allow(clippy::cast_precision_loss, reason = "counts of places")]
fn three(n: usize) -> (Vec<Vec2>, f32) {
    let line = outline();
    let area = sides(&line).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f32>().abs() / 2.0;
    let even = (area / n as f32 / 0.87).sqrt();
    // The ground the places share, as points.
    let per = if n <= 200 {
        90.0
    } else if n <= 2000 {
        30.0
    } else {
        14.0
    };
    let step = (area / n as f32 / per).sqrt();
    let mut ground = Vec::new();
    let mut y = -0.5 + step / 2.0;
    while y < 0.5 {
        let mut x = -WIDE / 2.0 + step / 2.0;
        while x < WIDE / 2.0 {
            if inside(vec2(x, y), &line) {
                ground.push(vec2(x, y));
            }
            x += step;
        }
        y += step;
    }
    // Of the ways tried, the 333 places are the most even with this row along the edge.
    let (k, deep, turns) = if n <= 200 { (0.99, 0.40, 60) } else { (0.96, 0.44, if n <= 2000 { 30 } else { 14 }) };
    let gap = even * k;
    let at = spread(&line, &ground, n, gap, gap * deep, turns).unwrap_or_default();
    (written(at, gap), gap)
}

impl Seats {
    /// The figure for `people`: 333 places up to that many, and past it about as
    /// many as there are people, a fiftieth more at a time. It stays with the
    /// `now` places it has while they are nearly right, so one more person does
    /// not move everyone.
    pub(super) fn count_for(people: usize, now: usize) -> usize {
        let mut each = FEW / 3;
        while each * 3 < people {
            each += (each / 50).max(1);
        }
        let want = each * 3;
        if want > FEW && now >= people && now <= want + want / 16 { now } else { want }
    }

    /// The figure of `count` places, a third of them in each 3.
    pub(super) fn new(count: usize) -> Self {
        let (one, gap) = three((count / 3).max(1));
        let step = vec2(WIDE + BETWEEN, 0.0);
        let at: Vec<Vec2> = [-1.0, 0.0, 1.0].iter().flat_map(|k| one.iter().map(move |p| *p + step * *k)).collect();
        let joint = vec2(0.13, -0.015);
        let mine = at.iter().enumerate().min_by(|a, b| (*a.1 - joint).length_sq().total_cmp(&(*b.1 - joint).length_sq())).map_or(0, |(i, _)| i);
        Self { at, gap, mine }
    }
}
