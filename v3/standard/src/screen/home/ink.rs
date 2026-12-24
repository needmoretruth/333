//! Lines and faces put into one mesh, their edges softened as the toolkit softens
//! its own: thousands of them cost one draw.

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Pos2, Vec2, pos2, vec2};

/// The mesh and how wide a softened edge is, in points.
pub(in crate::screen) struct Ink {
    mesh: Mesh,
    soft: f32,
}

impl Ink {
    pub(in crate::screen) fn new(pixels_per_point: f32) -> Self {
        Self { mesh: Mesh::default(), soft: 1.0 / pixels_per_point.max(0.5) }
    }

    pub(in crate::screen) fn done(self) -> Mesh {
        self.mesh
    }

    fn corner(&mut self, at: Pos2, colour: Color32) -> u32 {
        let i = u32::try_from(self.mesh.vertices.len()).unwrap_or(u32::MAX);
        self.mesh.vertices.push(Vertex { pos: at, uv: WHITE_UV, color: colour });
        i
    }

    /// A band from `a` to `b`, its width and colour at each end.
    pub(in crate::screen) fn band(&mut self, a: Pos2, b: Pos2, width: [f32; 2], colour: [Color32; 2]) {
        let way = b - a;
        if way.length_sq() < 1e-6 {
            return;
        }
        let side = way.normalized().rot90();
        let first = u32::try_from(self.mesh.vertices.len()).unwrap_or(u32::MAX);
        let [wide_a, wide_b] = width;
        let [ink_a, ink_b] = colour;
        // No wider than its softened edges it has no middle to draw: most of a crowd.
        let thin = wide_a.max(wide_b) <= self.soft;
        for (at, wide, ink) in [(a, wide_a, ink_a), (b, wide_b, ink_b)] {
            // Thinner than a pixel it is as wide as one, and fainter.
            let ink = ink.gamma_multiply((wide / self.soft).min(1.0));
            let core = (wide - self.soft).max(0.0) / 2.0;
            self.corner(at + side * (-core - self.soft), Color32::TRANSPARENT);
            self.corner(at - side * core, ink);
            if !thin {
                self.corner(at + side * core, ink);
            }
            self.corner(at + side * (core + self.soft), Color32::TRANSPARENT);
        }
        let across = if thin { 3 } else { 4 };
        for k in 0..across - 1 {
            let (p, q) = (first + k, first + k + across);
            self.mesh.indices.extend([p, p + 1, q, p + 1, q + 1, q]);
        }
    }

    /// The same all along.
    pub(in crate::screen) fn line(&mut self, a: Pos2, b: Pos2, width: f32, colour: Color32) {
        self.band(a, b, [width; 2], [colour; 2]);
    }

    /// Lines from point to point.
    pub(in crate::screen) fn path(&mut self, points: &[Pos2], width: f32, colour: Color32) {
        for (a, b) in points.iter().zip(points.iter().skip(1)) {
            self.line(*a, *b, width, colour);
        }
    }

    /// Four corners around, each its colour.
    pub(in crate::screen) fn face(&mut self, points: [Pos2; 4], colour: [Color32; 4]) {
        let first = u32::try_from(self.mesh.vertices.len()).unwrap_or(u32::MAX);
        for (p, c) in points.into_iter().zip(colour) {
            self.corner(p, c);
        }
        self.mesh.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    /// A filled square, `half` its side.
    pub(in crate::screen) fn square(&mut self, at: Pos2, half: f32, colour: Color32) {
        self.line(at - vec2(0.0, half), at + vec2(0.0, half), half * 2.0, colour);
    }

    /// The end of a stroke: a disc, or a square, `half` as wide.
    pub(in crate::screen) fn end(&mut self, round: bool, at: Pos2, half: f32, colour: Color32) {
        if !round {
            self.square(at, half, colour);
            return;
        }
        let mid = self.corner(at, colour);
        let core = (half - self.soft / 2.0).max(0.0);
        for k in 0..20_u8 {
            let way = Vec2::angled(f32::from(k) / 20.0 * std::f32::consts::TAU);
            self.corner(at + way * core, colour);
            self.corner(at + way * (core + self.soft), Color32::TRANSPARENT);
        }
        for k in 0..20_u32 {
            let (a, b) = (mid + 1 + k * 2, mid + 1 + (k + 1) % 20 * 2);
            self.mesh.indices.extend([mid, a, b, a, a + 1, b + 1, a, b + 1, b]);
        }
    }

    /// The outline of a square.
    pub(in crate::screen) fn frame(&mut self, at: Pos2, half: f32, width: f32, colour: Color32) {
        let c = |x: f32, y: f32| at + Vec2::new(x, y) * half;
        self.path(&[c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0), c(-1.0, -1.0)], width, colour);
    }
}

/// `at` on the pixels, so that a thin line down it is as sharp as its neighbours.
pub(in crate::screen) fn sharp(at: Pos2, pixels_per_point: f32) -> Pos2 {
    pos2(((at.x * pixels_per_point).floor() + 0.5) / pixels_per_point, at.y)
}
