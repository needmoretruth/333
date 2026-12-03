//! Colours and sizes: the 333 site's black and white (site/assets/site.css), with
//! one colour each for in touch, waiting and wrong, and the depth values the
//! NMT products share (a ground lit from above, shaded faces, soft shadows).

use egui::Color32;

/// Body text.
pub const TEXT: f32 = 14.0;
/// Second lines, labels of figures, state words.
pub const META: f32 = 13.0;
/// Section names.
pub const SECTION: f32 = 13.0;
/// Figures in the status card.
pub const FIGURE: f32 = 20.0;
/// The state line at the top.
pub const HERO: f32 = 22.0;
/// The 333 mark.
pub const MARK: f32 = 24.0;
/// A row with a switch.
pub const ROW: f32 = 40.0;
/// Buttons and fields.
pub const CONTROL: f32 = 34.0;
/// The header.
pub const HEADER: f32 = 52.0;
/// Space between rows of a card and around small things.
pub const GAP: f32 = 8.0;
/// Space between cards.
pub const GAP_CARD: f32 = 16.0;
/// The margin of the page.
pub const PAGE: i8 = 16;
/// The inner margin of a card, left and right.
pub const CARD_X: i8 = 16;
/// Corner radius of cards.
pub const RADIUS_CARD: u8 = 12;
/// Corner radius of buttons and fields.
pub const RADIUS_CONTROL: u8 = 8;
/// How long the ring around the state light grows when the state changes.
pub const RING_SECONDS: f64 = 0.9;
/// The widest the page grows; a wider window keeps it centred.
pub const PAGE_WIDTH: f32 = 560.0;

/// One theme's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    /// Whether this is the dark theme.
    pub dark: bool,
    /// Behind everything: the middle of the light from above.
    pub ground: Color32,
    /// The ground where the light falls, at the top.
    pub ground_top: Color32,
    /// The ground furthest from the light.
    pub ground_low: Color32,
    /// The top of a card's face.
    pub face_top: Color32,
    /// The bottom of a card's face.
    pub face_low: Color32,
    /// The edge of a card.
    pub border: Color32,
    /// The light line along a card's top edge.
    pub highlight: Color32,
    /// The shadow under a card.
    pub shadow: Color32,
    /// Fields and the tray of the language switch.
    pub raised: Color32,
    /// Hairlines.
    pub edge: Color32,
    /// Outlines of controls.
    pub edge_strong: Color32,
    /// Text.
    pub ink: Color32,
    /// The mark and the strongest words.
    pub ink_strong: Color32,
    /// Second lines.
    pub dim: Color32,
    /// Labels of figures, what is unavailable.
    pub faint: Color32,
    /// In touch, running.
    pub ok: Color32,
    /// Starting, waiting.
    pub quiet: Color32,
    /// Lost, failed.
    pub bad: Color32,
    /// A warning to read before going on (Tor where it is blocked).
    pub warn: Color32,
    /// A link that opens the browser.
    pub link: Color32,
    /// A switch that is on, and the main button.
    pub on: Color32,
    /// The knob of a switch that is on, and the main button's text.
    pub on_ink: Color32,
    /// The main button's face, top and bottom.
    pub main_top: Color32,
    /// See `main_top`.
    pub main_low: Color32,
}

/// The dark theme (the site's default).
pub const DARK: Tokens = Tokens {
    dark: true,
    ground: Color32::from_rgb(0x0e, 0x10, 0x14),
    ground_top: Color32::from_rgb(0x1a, 0x1e, 0x27),
    ground_low: Color32::from_rgb(0x0a, 0x0c, 0x10),
    face_top: Color32::from_rgb(0x18, 0x1c, 0x23),
    face_low: Color32::from_rgb(0x13, 0x16, 0x1c),
    border: Color32::from_rgba_unmultiplied_const(255, 255, 255, 18),
    highlight: Color32::from_rgba_unmultiplied_const(255, 255, 255, 16),
    shadow: Color32::from_rgba_unmultiplied_const(0, 0, 0, 150),
    raised: Color32::from_rgb(0x1d, 0x20, 0x27),
    edge: Color32::from_rgb(0x22, 0x24, 0x28),
    edge_strong: Color32::from_rgb(0x37, 0x39, 0x3d),
    ink: Color32::from_rgb(0xec, 0xed, 0xef),
    ink_strong: Color32::from_rgb(0xff, 0xff, 0xff),
    dim: Color32::from_rgb(0xa3, 0xa7, 0xaf),
    faint: Color32::from_rgb(0x8e, 0x92, 0x9a),
    ok: Color32::from_rgb(0x3f, 0xcf, 0x8e),
    quiet: Color32::from_rgb(0xe8, 0xa3, 0x3d),
    bad: Color32::from_rgb(0xef, 0x5b, 0x5b),
    warn: Color32::from_rgb(0xe8, 0xa3, 0x3d),
    link: Color32::from_rgb(0x8a, 0xb4, 0xf8),
    on: Color32::from_rgb(0xec, 0xed, 0xef),
    on_ink: Color32::from_rgb(0x0b, 0x0c, 0x0f),
    main_top: Color32::from_rgb(0xff, 0xff, 0xff),
    main_low: Color32::from_rgb(0xd9, 0xdd, 0xe4),
};

/// The light theme.
pub const LIGHT: Tokens = Tokens {
    dark: false,
    ground: Color32::from_rgb(0xf4, 0xf5, 0xf7),
    ground_top: Color32::from_rgb(0xff, 0xff, 0xff),
    ground_low: Color32::from_rgb(0xec, 0xee, 0xf2),
    face_top: Color32::from_rgb(0xff, 0xff, 0xff),
    face_low: Color32::from_rgb(0xfa, 0xfb, 0xfc),
    border: Color32::from_rgba_unmultiplied_const(14, 16, 20, 22),
    highlight: Color32::from_rgba_unmultiplied_const(255, 255, 255, 255),
    shadow: Color32::from_rgba_unmultiplied_const(14, 16, 20, 40),
    raised: Color32::from_rgb(0xf1, 0xf2, 0xf4),
    edge: Color32::from_rgb(0xe3, 0xe4, 0xe6),
    edge_strong: Color32::from_rgb(0xc6, 0xc8, 0xcb),
    ink: Color32::from_rgb(0x12, 0x13, 0x16),
    ink_strong: Color32::from_rgb(0x00, 0x00, 0x00),
    dim: Color32::from_rgb(0x4a, 0x4f, 0x57),
    faint: Color32::from_rgb(0x5c, 0x61, 0x69),
    ok: Color32::from_rgb(0x12, 0x98, 0x5a),
    quiet: Color32::from_rgb(0xa8, 0x6a, 0x06),
    bad: Color32::from_rgb(0xc9, 0x34, 0x34),
    warn: Color32::from_rgb(0xa8, 0x6a, 0x06),
    link: Color32::from_rgb(0x1a, 0x5f, 0xb4),
    on: Color32::from_rgb(0x12, 0x13, 0x16),
    on_ink: Color32::from_rgb(0xff, 0xff, 0xff),
    main_top: Color32::from_rgb(0x2a, 0x2f, 0x38),
    main_low: Color32::from_rgb(0x0e, 0x10, 0x14),
};
