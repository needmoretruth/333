//! The N's face, its lift, the cards' shadows and the page light, drawn as the
//! shared design draws them on the sites (`~/nmt/ui`, tokens `root.face`,
//! `shadow`, `glow`; `css/parts/controls.css`, `css/chrome.css`).
//!
//! The face fills the one thing the screen asks people to act on (the main
//! button, a picked choice, a switch that is on). It is never one flat orange:
//! three of the mark's planes cut at 118 degrees, its own light along the top
//! edge and an orange shadow under it. The planes are flat polygons: the rounded
//! box is a convex polygon, each plane is that polygon cut by a straight line.

use super::tokens::{self, Casts, Layer, Tokens};
use egui::epaint::{Mesh, Shadow, Vertex, WHITE_UV};
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// How the face stands: at rest, under the pointer, pressed, or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// At rest (`--n-face`).
    Rest,
    /// Under the pointer (`--n-face-hover`): each plane a third toward the lighter one.
    Hover,
    /// Pressed (`--n-face-press`): each plane a third toward the deeper one.
    Press,
    /// Cannot be pressed (`--n-face-off`): the planes faded into the page.
    Off,
}

/// The angle of the cuts, as the CSS gradient's (`118deg`).
const ANGLE: f32 = 118.0;
/// Where the first plane ends along the gradient line: `min(36px, 24%)` (`--n-face-cut`).
fn cut(length: f32) -> f32 {
    36.0_f32.min(0.24 * length)
}
/// Where the last plane starts: `max(100% - 44px, 72%)` (`--n-face-heel`).
fn heel(length: f32) -> f32 {
    (length - 44.0).max(0.72 * length)
}

/// `a` mixed with `share` of `b`, as CSS `color-mix(in srgb, a, b share)` on opaque colours.
fn mix(a: Color32, b: Color32, share: f32) -> Color32 {
    a.lerp_to_gamma(b, share)
}

/// The three planes' colours for `look`.
fn planes(t: &Tokens, look: Look) -> [Color32; 3] {
    let [f1, f2, f3, f4, f5] = t.facets;
    match look {
        Look::Rest => [f2, f3, f4],
        Look::Hover => [mix(f2, f1, 0.35), mix(f3, f2, 0.35), mix(f4, f3, 0.35)],
        Look::Press => [mix(f2, f3, 0.35), mix(f3, f4, 0.35), mix(f4, f5, 0.35)],
        // The planes a quarter strong over the page (26 % on paper, 24 % on the dark ground).
        Look::Off => {
            let strength = if t.dark { 0.24 } else { 0.26 };
            [mix(t.ground, f2, strength), mix(t.ground, f3, strength), mix(t.ground, f4, strength)]
        }
    }
}

/// The outline of a rounded box as a convex polygon, clockwise from the top left.
fn outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let steps = 8;
    let corners = [
        (pos2(rect.left() + r, rect.top() + r), 180.0_f32),
        (pos2(rect.right() - r, rect.top() + r), 270.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
    ];
    let mut points = Vec::with_capacity(4 * (steps + 1));
    for (c, start) in corners {
        for n in 0..=steps {
            let a = (start + 90.0 * n as f32 / steps as f32).to_radians();
            points.push(c + vec2(a.cos(), a.sin()) * r);
        }
    }
    points
}

/// The part of the convex polygon `poly` where `side(p)` is at most 0, as a polygon.
fn clip(poly: &[Pos2], side: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (sa, sb) = (side(a), side(b));
        if sa <= 0.0 {
            out.push(a);
        }
        if (sa <= 0.0) != (sb <= 0.0) {
            out.push(a + (b - a) * (sa / (sa - sb)));
        }
    }
    out
}

/// The N's face filling `rect` with corners of `radius`.
pub fn face(p: &Painter, rect: Rect, radius: f32, t: &Tokens, look: Look) {
    let [first, middle, last] = planes(t, look);
    let shape = outline(rect, radius);
    // The middle plane under the whole box, the outer planes over it: their seams
    // blend plane into plane, never into the page.
    p.add(Shape::convex_polygon(shape.clone(), middle, Stroke::NONE));
    let a = ANGLE.to_radians();
    let d = vec2(a.sin(), -a.cos());
    let length = rect.width() * d.x.abs() + rect.height() * d.y.abs();
    let start = rect.center() - d * (length / 2.0);
    let along = |q: Pos2| (q - start).dot(d);
    let (c, h) = (cut(length), heel(length));
    for (poly, colour) in [(clip(&shape, |q| along(q) - c), first), (clip(&shape, |q| h - along(q)), last)] {
        if poly.len() >= 3 {
            p.add(Shape::convex_polygon(poly, colour, Stroke::NONE));
        }
    }
}

/// The outer layers of the shadow `layers` under a box `rect` with corners of `radius`, as shapes.
#[must_use]
pub fn shadow_shapes(rect: Rect, radius: f32, layers: &[Layer]) -> Vec<Shape> {
    let mut out = Vec::new();
    for (inset, [x, y, blur, spread], [r, g, b, a]) in layers {
        if *inset {
            continue;
        }
        // A spread below zero shrinks the box the shadow is cast from. egui's
        // blur is the whole width of the fade; CSS fades over about twice its radius.
        let from = rect.expand(*spread);
        if from.width() <= 0.0 || from.height() <= 0.0 {
            continue;
        }
        let s = Shadow {
            offset: [*x as i8, *y as i8],
            blur: (blur * 2.0).clamp(0.0, 255.0) as u8,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(*r, *g, *b, *a),
        };
        out.push(s.as_shape(from, CornerRadius::same((radius + spread).max(0.0) as u8)).into());
    }
    out
}

/// The inset layers of `layers` that light a box from above (a hairline along
/// its top inner edge, following the corners).
pub fn light_on(p: &Painter, rect: Rect, radius: f32, layers: &[Layer]) {
    for (inset, [_, y, _, _], [r, g, b, a]) in layers {
        if !*inset || *y <= 0.0 {
            continue;
        }
        let colour = Color32::from_rgba_unmultiplied(*r, *g, *b, *a);
        let k = radius.min(rect.height() / 2.0);
        let inner = k - y / 2.0;
        let mut points = Vec::new();
        for n in 0..=6 {
            let angle = (225.0 + 45.0 * n as f32 / 6.0).to_radians();
            points.push(pos2(rect.left() + k, rect.top() + k) + vec2(angle.cos(), angle.sin()) * inner);
        }
        for n in 0..=6 {
            let angle = (270.0 + 45.0 * n as f32 / 6.0).to_radians();
            points.push(pos2(rect.right() - k, rect.top() + k) + vec2(angle.cos(), angle.sin()) * inner);
        }
        p.add(Shape::line(points, Stroke::new(*y, colour)));
    }
}

/// The face with its lift: the orange shadow under it, the planes, its light
/// along the top. Pressed, the lift shortens as the face meets the page; off,
/// it has none.
pub fn lifted_face(p: &Painter, rect: Rect, radius: f32, t: &Tokens, look: Look) {
    let lift = match look {
        Look::Off => &[][..],
        Look::Press => tokens::shadow(t, Casts::Pressed),
        Look::Rest | Look::Hover => tokens::shadow(t, Casts::Button),
    };
    p.extend(shadow_shapes(rect, radius, lift));
    face(p, rect, radius, t, look);
    light_on(p, rect, radius, lift);
}

/// The mark's light at the top left of the page (`.nmt-body::before`): two
/// radial washes of the deep and the light facet, fading out within the first
/// screen. `top` is the page's top left, `width` its width.
pub fn page_light(p: &Painter, top: Pos2, width: f32, t: &Tokens) {
    let height = 860.0_f32.min(p.clip_rect().height() * 1.1);
    let [core, wide] = tokens::page_light(t);
    let washes = [
        // ellipse 34% 52% at 2% 0%, the deep facet, gone at 72 %.
        (pos2(top.x + 0.02 * width, top.y), vec2(0.34 * width, 0.52 * height) * 0.72, t.facets[3], core),
        // ellipse 62% 78% at 0% 0%, the light facet, gone at 70 %.
        (top, vec2(0.62 * width, 0.78 * height) * 0.70, t.facets[1], wide),
    ];
    for (centre, radii, colour, share) in washes {
        if share <= 0.0 {
            continue;
        }
        let centre_colour = colour.gamma_multiply(share);
        let mut mesh = Mesh::default();
        mesh.vertices.push(Vertex { pos: centre, uv: WHITE_UV, color: centre_colour });
        let steps = 48_u32;
        for n in 0..=steps {
            let a = std::f32::consts::TAU * n as f32 / steps as f32;
            mesh.vertices.push(Vertex { pos: centre + vec2(a.cos() * radii.x, a.sin() * radii.y), uv: WHITE_UV, color: Color32::TRANSPARENT });
        }
        for n in 1..=steps {
            mesh.add_triangle(0, n, n + 1);
        }
        p.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::super::look::standard;
    use super::*;

    #[test]
    fn the_planes_cut_a_button_where_the_css_gradient_does() {
        // A 120 by 44 button: the gradient line is 120 sin 118 + 44 |cos 118|.
        let length = 120.0 * 118.0_f32.to_radians().sin() + 44.0 * 118.0_f32.to_radians().cos().abs();
        assert!((cut(length) - 0.24 * length).abs() < 1e-3 || (cut(length) - 36.0).abs() < 1e-3);
        assert!(heel(length) > cut(length));
        let shape = outline(Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 44.0)), 12.0);
        let left = clip(&shape, |q| q.x - 30.0);
        assert!(left.iter().all(|q| q.x <= 30.0 + 1e-3) && left.len() >= 3);
    }

    #[test]
    fn the_face_is_three_planes_and_never_one_flat_orange() {
        for t in [standard().tokens(false), standard().tokens(true)] {
            for look in [Look::Rest, Look::Hover, Look::Press, Look::Off] {
                let [a, b, c] = planes(&t, look);
                assert!(a != b && b != c, "{look:?}");
            }
        }
    }
}
