//! The window's depth in black and white: a ground lit from above, cards with a
//! face that darkens downward, a fine light line along their top edge and a
//! soft shadow under them, and hairlines whose ends fade. The toolkit fills
//! with one colour only, so the shading is drawn as meshes whose corners carry
//! the colours.

use super::tokens::{self, Tokens};
use egui::epaint::{Mesh, Shadow};
use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, pos2};

/// The rows of a rounded rectangle's mesh: dense through the corners so their
/// curve holds, sparse along the straight sides.
fn rows(rect: Rect, radius: f32) -> Vec<f32> {
    const ARC: usize = 8;
    let mut ys = Vec::new();
    #[allow(clippy::cast_precision_loss, reason = "a few rows")]
    for i in 0..=ARC {
        let a = std::f32::consts::FRAC_PI_2 * (i as f32 / ARC as f32);
        ys.push(rect.top() + radius * (1.0 - a.sin()));
    }
    ys.reverse();
    let (top, bottom) = (rect.top() + radius, rect.bottom() - radius);
    let steps = ((bottom - top) / 24.0).ceil().max(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, reason = "a few rows")]
    for i in 1..steps as usize {
        ys.push(top + (bottom - top) * i as f32 / steps);
    }
    #[allow(clippy::cast_precision_loss, reason = "a few rows")]
    for i in 0..=ARC {
        let a = std::f32::consts::FRAC_PI_2 * (i as f32 / ARC as f32);
        ys.push(bottom + radius * a.sin());
    }
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    ys
}

/// How far the edge of a rectangle rounded by `radius` stands in at height `y`.
fn inset(rect: Rect, radius: f32, y: f32) -> f32 {
    let from_corner = if y < rect.top() + radius {
        rect.top() + radius - y
    } else if y > rect.bottom() - radius {
        y - (rect.bottom() - radius)
    } else {
        return 0.0;
    };
    radius - (radius * radius - from_corner.min(radius).powi(2)).max(0.0).sqrt()
}

/// A rounded rectangle whose colour at each point is `colour(point)`, smooth
/// between the points of a grid about 24 pixels apart.
pub fn shaded(rect: Rect, radius: f32, colour: impl Fn(Pos2) -> Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let ys = rows(rect, radius);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a few columns")]
    let columns = (rect.width() / 24.0).ceil().max(1.0) as u32;
    let mut last: Option<u32> = None;
    for y in ys {
        let edge = inset(rect, radius, y);
        let (left, right) = (rect.left() + edge, rect.right() - edge);
        let first = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
        for c in 0..=columns {
            #[allow(clippy::cast_precision_loss, reason = "a few columns")]
            let x = left + (right - left) * (c as f32 / columns as f32);
            let p = pos2(x, y);
            mesh.colored_vertex(p, colour(p));
        }
        if let Some(prev) = last {
            for c in 0..columns {
                let (a, b, d, e) = (prev + c, prev + c + 1, first + c, first + c + 1);
                mesh.add_triangle(a, b, d);
                mesh.add_triangle(b, e, d);
            }
        }
        last = Some(first);
    }
    mesh
}

/// The ground of the window: light from above its middle, as a radial gradient
/// 120 % of the width across and 80 % of the height down, from a tenth above
/// the top.
pub fn ground(rect: Rect, t: &Tokens) -> Shape {
    let centre = pos2(rect.center().x, rect.top() - rect.height() * 0.1);
    let (rx, ry) = (rect.width() * 1.2, rect.height() * 0.8);
    Shape::mesh(shaded(rect, 0.0, |p| {
        let d = (((p.x - centre.x) / rx).powi(2) + ((p.y - centre.y) / ry).powi(2)).sqrt();
        if d < 0.55 { t.ground_top.lerp_to_gamma(t.ground, d / 0.55) } else { t.ground.lerp_to_gamma(t.ground_low, ((d - 0.55) / 0.45).min(1.0)) }
    }))
}

/// A soft light of a meaning colour (in touch, lost) from `at` across a card.
#[derive(Clone, Copy, Debug)]
pub struct Glow {
    /// Where it shines from.
    pub at: Pos2,
    /// Its colour.
    pub colour: Color32,
    /// How strong it is at its middle, 0 to 1.
    pub strength: f32,
}

/// A card's surface under `rect`: shadow, the shaded face, the edge, and the
/// light line along the top.
#[must_use]
pub fn face(rect: Rect, t: &Tokens, glow: Option<Glow>) -> Vec<Shape> {
    let r = f32::from(tokens::RADIUS_CARD);
    let round = CornerRadius::same(tokens::RADIUS_CARD);
    let shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: t.shadow };
    let mut shapes = vec![Shape::Rect(shadow.as_shape(rect, round)), Shape::rect_filled(rect, round, t.face_low)];
    let (top, height) = (rect.top(), rect.height().max(1.0));
    let mesh = shaded(rect.shrink(0.5), r - 0.5, |p| {
        let base = t.face_top.lerp_to_gamma(t.face_low, (p.y - top) / height);
        match glow {
            Some(g) => {
                let d = (p.distance(g.at) / 280.0).min(1.0);
                base.lerp_to_gamma(g.colour, g.strength * (1.0 - d).powi(2))
            }
            None => base,
        }
    });
    shapes.push(Shape::mesh(mesh));
    shapes.push(Shape::rect_stroke(rect, round, Stroke::new(1.0, t.border), StrokeKind::Inside));
    shapes.push(fade_line(rect.left() + r * 0.5, rect.right() - r * 0.5, rect.top() + 1.5, t.highlight, r));
    shapes
}

/// A one-pixel line from `left` to `right` at `y` whose ends fade out over
/// `fade` pixels.
pub fn fade_line(left: f32, right: f32, y: f32, colour: Color32, fade: f32) -> Shape {
    let mut mesh = Mesh::default();
    let fade = fade.min((right - left) / 2.0);
    let xs = [left, left + fade, right - fade, right];
    let colours = [Color32::TRANSPARENT, colour, colour, Color32::TRANSPARENT];
    for (x, c) in xs.iter().zip(colours) {
        mesh.colored_vertex(pos2(*x, y - 0.5), c);
        mesh.colored_vertex(pos2(*x, y + 0.5), c);
    }
    for i in 0..3u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    Shape::mesh(mesh)
}

/// The shadow of something lifted off a card (the chosen segment, a knob).
pub fn lifted(rect: Rect, radius: u8, t: &Tokens) -> Shape {
    let shadow = Shadow { offset: [0, 1], blur: 4, spread: 0, color: t.shadow.gamma_multiply(0.6) };
    Shape::Rect(shadow.as_shape(rect, CornerRadius::same(radius)))
}
