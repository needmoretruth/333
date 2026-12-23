//! A second look: a quiet instrument in cold dark or cold paper, one orange
//! line through it. The 333 lies on the ground and each believer is a pillar of
//! light on it; corners are cut, rows hang on a line, and the connection is said
//! across the top of every page.

use super::look::{Chrome, Colours, Corner, Faces, Fill, Hold, Look, Motion, Picture, Pillars, Stone, Three, View};
use egui::{Color32, vec2};

/// An opaque colour from its hex.
const fn c(hex: u32) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

const fn rgb(hex: u32) -> Color32 {
    let [r, g, b, _] = c(hex);
    Color32::from_rgb(r, g, b)
}

const LIGHT: Colours = &[
    ("page", c(0x00e3_e8e8)),
    ("surface-raised", c(0x00ee_f2f2)),
    ("fill", c(0x00d5_dddd)),
    ("fill-strong", c(0x00c2_cdce)),
    ("edge", c(0x00bf_cacb)),
    ("edge-strong", c(0x0097_a8ab)),
    ("edge-control", c(0x0066_7a7e)),
    ("fg-strong", c(0x0010_191c)),
    ("fg-muted", c(0x0043_5458)),
    ("fg-hint", c(0x0054_666a)),
    ("inverse-fg", c(0x00e3_e8e8)),
    ("n-face-flat", c(0x00c7_4a08)),
    ("n-face-edge", c(0x00a8_3d05)),
    ("mark-text", c(0x00ae_3f05)),
    ("n-face-ink", c(0x00ff_ffff)),
    ("n-face-tint", [199, 74, 8, 60]),
    ("ring", c(0x0010_191c)),
    ("selected", c(0x00b9_c6c8)),
    ("edge-picked", c(0x0066_7a7e)),
    ("n-yellow-ink", c(0x0077_5200)),
    ("n-yellow-soft", c(0x00f0_e4bd)),
    ("n-yellow-line", c(0x00c9_a94a)),
    ("n-red-ink", c(0x00ab_1f16)),
    ("n-red-soft", c(0x00f3_d5d0)),
    ("facet-1", c(0x00f0_8a4a)),
    ("facet-2", c(0x00d9_5c18)),
    ("facet-3", c(0x00c7_4a08)),
    ("facet-4", c(0x00a8_3d05)),
    ("facet-5", c(0x0085_3004)),
    ("n-green", c(0x0021_7d5b)),
    ("n-yellow", c(0x00b8_8300)),
    ("n-red", c(0x00d0_2b1f)),
];

const DARK: Colours = &[
    ("page", c(0x000a_1013)),
    ("surface-raised", c(0x0010_1a1e)),
    ("fill", c(0x0016_2329)),
    ("fill-strong", c(0x0022_3238)),
    ("edge", c(0x001e_2c32)),
    ("edge-strong", c(0x003a_4e55)),
    ("edge-control", c(0x0062_7c83)),
    ("fg-strong", c(0x00e4_ecec)),
    ("fg-muted", c(0x009b_adb0)),
    ("fg-hint", c(0x007f_9296)),
    ("inverse-fg", c(0x000a_1013)),
    ("n-face-flat", c(0x00ff_9a4d)),
    ("n-face-edge", c(0x00ff_9a4d)),
    ("mark-text", c(0x00ff_a45c)),
    ("n-face-ink", c(0x000a_1013)),
    ("n-face-tint", [255, 154, 77, 70]),
    ("ring", c(0x00ff_d9b0)),
    ("selected", c(0x0022_3238)),
    ("edge-picked", c(0x0062_7c83)),
    ("n-yellow-ink", c(0x00f0_c255)),
    ("n-yellow-soft", c(0x0021_1d10)),
    ("n-yellow-line", c(0x005e_4e1e)),
    ("n-red-ink", c(0x00ff_8376)),
    ("n-red-soft", c(0x002c_1514)),
    ("facet-1", c(0x00ff_d0a0)),
    ("facet-2", c(0x00ff_b373)),
    ("facet-3", c(0x00ff_9a4d)),
    ("facet-4", c(0x00e6_7c2e)),
    ("facet-5", c(0x00a8_551a)),
    ("n-green", c(0x006f_c9a0)),
    ("n-yellow", c(0x00e8_b33c)),
    ("n-red", c(0x00ff_5a48)),
];

/// The outline of the 3 of Chakra Petch Bold (SIL Open Font License 1.1), a little
/// narrower so that three of them stand together as one figure.
const CHAKRA_THREE: [(f32, f32, bool); 29] = [
    (0.0, 592.0, true),
    (0.0, 482.0, true),
    (116.9, 482.0, true),
    (116.9, 551.0, true),
    (145.3, 584.0, true),
    (300.0, 584.0, true),
    (328.3, 551.0, true),
    (328.3, 438.0, true),
    (300.8, 406.0, true),
    (128.9, 406.0, true),
    (128.9, 290.0, true),
    (300.8, 290.0, true),
    (328.3, 258.0, true),
    (328.3, 149.0, true),
    (300.0, 116.0, true),
    (150.4, 116.0, true),
    (122.0, 149.0, true),
    (122.0, 218.0, true),
    (5.2, 218.0, true),
    (5.2, 108.0, true),
    (98.0, 0.0, true),
    (352.4, 0.0, true),
    (445.2, 108.0, true),
    (445.2, 298.0, true),
    (401.4, 348.0, true),
    (445.2, 399.0, true),
    (445.2, 592.0, true),
    (352.4, 700.0, true),
    (92.8, 700.0, true),
];

/// The look.
pub static ANON: Look = Look {
    word: "anon",
    colours: [LIGHT, DARK],
    // Nothing floats: what lies over something else has an edge.
    shadows: [&[], &[]],
    shares: [&[], &[]],
    faces: Faces {
        text: &["chakra", "orbit", "text", "hangul"],
        medium: &["chakra", "orbit", "text", "hangul"],
        strong: &["chakra", "orbit", "text", "hangul"],
        mono: &["plex-mono", "chakra", "orbit", "text", "hangul"],
    },
    text: 16.0,
    label: 14.5,
    meta: 13.5,
    section: 20.0,
    figure: 40.0,
    hero: 30.0,
    page_title: 34.0,
    row: 60.0,
    control: 44.0,
    control_sm: 36.0,
    header: 48.0,
    gap_card: 44.0,
    card_x: 22,
    page_width: 680.0,
    card: Corner::Cut(14),
    knob: Corner::Cut(9),
    small: Corner::Cut(6),
    round: false,
    hold: Hold::Rail,
    fill: Fill::Flat,
    chrome: Chrome::Line,
    three: Three { outline: &CHAKRA_THREE, size: vec2(445.2, 700.0), between: 0.121 },
    picture: Picture::Pillars(Pillars {
        motion: Motion { flight: 1.0, after: 0.1, arrival: 1.4, spring: 52.0, still: 7.0, stands: true },
        stone: [
            Stone { shaft: rgb(0x0017_343b), tip: rgb(0x00c7_4a08), mine: rgb(0x00c7_4a08), heart: rgb(0x00c7_4a08), ground: rgb(0x004b_5c60) },
            Stone { shaft: rgb(0x009f_c4c9), tip: rgb(0x00ff_c48a), mine: rgb(0x00ff_9a4d), heart: rgb(0x00ff_f0dd), ground: rgb(0x008f_a0a3) },
        ],
        wide: View { yaw: -0.36, pitch: 0.80, far: 2.75 },
        narrow: View { yaw: -0.86, pitch: 0.86, far: 3.1 },
        few: 0.62,
        many: 0.15,
        title: [34.0, 25.0],
    }),
    words: &[
        ("home.light", "pillar.light"),
        ("home.light_mine", "pillar.light_mine"),
        ("home.late", "pillar.late"),
        ("home.late_one", "pillar.late_one"),
        ("home.sample", "pillar.sample"),
    ],
};
