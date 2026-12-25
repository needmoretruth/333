//! The header's lockup, as the sites' header draws it (`~/nmt/ui`, `chrome.mjs`):
//! the N, a hairline, 333's candles and 333's name. The three are the shared
//! design's own SVG files (`v3/standard/assets/`, written by `ui build`), turned
//! into pixels once for each size the window shows them at. The catalogue's
//! icons come the same way, from its sprite (`parts/icons.svg`).

use super::tokens::Tokens;
use egui::{Color32, ColorImage, Context, Id, Painter, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2};
use resvg::{tiny_skia, usvg};

/// The N, the NMT ecosystem's mark (`brand/n.svg`).
const N: &str = include_str!("../../assets/n.svg");
/// 333's candles (`brand/logos/three.svg`).
const CANDLES: &str = include_str!("../../assets/three.svg");
/// 333's name, drawn (`brand/logos/three/name-en.svg`), in the text colour.
const NAME: &str = include_str!("../../assets/name.svg");
/// The catalogue's icons, one `<symbol>` each (`parts/icons.svg`).
const ICONS: &str = include_str!("../../assets/icons.svg");

/// The icon `name` of the catalogue as an SVG of its own, or none if the
/// sprite lacks it.
fn icon_svg(name: &str) -> Option<String> {
    let open = format!("<symbol id=\"{name}\" ");
    let at = ICONS.find(&open)? + open.len();
    let rest = ICONS.get(at..)?;
    let (attrs, inner) = rest.split_once('>')?;
    let inner = inner.split_once("</symbol>")?.0;
    Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" {attrs}>{inner}</svg>"))
}

/// The catalogue's icon `name`, `size` points square, in `ink`.
pub fn icon(ui: &mut Ui, name: &str, size: f32, ink: Color32) {
    if let Some(svg) = icon_svg(name) {
        logo(ui, &format!("icon-{name}"), &svg, size, ink, false);
    } else {
        ui.allocate_exact_size(vec2(size, size), Sense::hover());
    }
}

/// The pixels of `svg`, `height` points tall at the screen's scale, with its
/// `currentColor` as `ink`; cut to what it draws when `tight`, else its whole
/// canvas (the name keeps the room its letters stand in); kept for the next frame.
fn texture(ctx: &Context, key: &str, svg: &str, height: f32, ink: Color32, tight: bool) -> Option<TextureHandle> {
    let scale = ctx.pixels_per_point();
    let id = Id::unique(("logo", key, (height * scale).round() as u32, ink.to_array()));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let [r, g, b, _] = ink.to_array();
    let text = svg.replace("currentColor", &format!("#{r:02x}{g:02x}{b:02x}"));
    let tree = usvg::Tree::from_str(&text, &usvg::Options::default()).ok()?;
    let bounds = if tight { tree.root().abs_bounding_box()? } else { tiny_skia::Rect::from_xywh(0.0, 0.0, tree.size().width(), tree.size().height())? };
    let k = height * scale / bounds.height();
    let (w, h) = ((bounds.width() * k).ceil() as u32, (height * scale).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    let at = tiny_skia::Transform::from_translate(-bounds.x(), -bounds.y()).post_scale(k, k);
    resvg::render(&tree, at, &mut pixmap.as_mut());
    // tiny-skia keeps premultiplied pixels, as egui takes them.
    let image = ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data());
    let handle = ctx.load_texture(format!("logo-{key}"), image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// One logo `height` tall, laid out in `ui`.
fn logo(ui: &mut Ui, key: &str, svg: &str, height: f32, ink: Color32, tight: bool) {
    let Some(tex) = texture(ui.ctx(), key, svg, height, ink, tight) else { return };
    let [w, h] = tex.size();
    let size = vec2(height * w as f32 / h as f32, height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// 333's candles, `height` tall around `at`, for a picture.
pub fn candles(p: &Painter, at: Pos2, height: f32, ink: Color32) {
    let Some(tex) = texture(p.ctx(), "candles", CANDLES, height, ink, true) else { return };
    let [w, h] = tex.size();
    let rect = Rect::from_center_size(at, vec2(height * w as f32 / h as f32, height));
    p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// Which mark of the [`lockup`] was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The N: its maker's site, as on every NMT site.
    Maker,
    /// The candles and the name: home.
    Three,
}

/// How wide the whole [`lockup`] is.
pub const LOCKUP: f32 = 104.0;

/// The lockup as the sites' header draws it on a phone, measured there: the N
/// 26 tall, a hairline, the candles 25 tall from 18 px after the N, the name.
/// Each mark is a button of its own: `maker` names the N's, `name` the other's.
pub fn lockup(ui: &mut Ui, t: &Tokens, maker: &str, name: &str) -> Option<Mark> {
    let start = ui.cursor().min;
    // Without the room for the name the candles stand for it, rather than half a name.
    let named = ui.available_width() >= LOCKUP;
    ui.spacing_mut().item_spacing.x = 0.0;
    logo(ui, "n", N, 26.0, t.ink, true);
    ui.add_space(8.0);
    let (line, _) = ui.allocate_exact_size(vec2(1.0, 24.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, t.edge_strong);
    ui.add_space(8.0);
    logo(ui, "candles", CANDLES, 25.0, t.ink, true);
    if named {
        ui.add_space(8.0);
        logo(ui, "name", NAME, 26.0, t.ink, false);
    }
    // As high as anything that is pressed, around the line in its middle.
    let tall = line.center().y - 22.0..=line.center().y + 22.0;
    let mut press = |mark: Mark, x: std::ops::RangeInclusive<f32>, label: &str| {
        let r = ui.interact(Rect::from_x_y_ranges(x, tall.clone()), Id::unique(("lockup", mark == Mark::Maker)), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(if mark == Mark::Maker { egui::Role::Link } else { egui::Role::Button }, true, label));
        let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
        let r = if mark == Mark::Maker { r.on_hover_text(label) } else { r };
        r.clicked().then_some(mark)
    };
    let end = ui.cursor().min.x;
    // The N is narrow, so its button takes the room before it too.
    press(Mark::Maker, start.x - 10.0..=line.left(), maker).or(press(Mark::Three, line.right()..=end, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icons_come_from_the_catalogue() {
        let warn = icon_svg("triangle-alert").unwrap_or_default();
        assert!(warn.starts_with("<svg ") && warn.contains("viewBox=\"0 0 24 24\"") && warn.ends_with("</svg>"), "{warn}");
        assert!(usvg::Tree::from_str(&warn, &usvg::Options::default()).is_ok());
        assert_eq!(icon_svg("no-such-icon"), None);
    }
}
