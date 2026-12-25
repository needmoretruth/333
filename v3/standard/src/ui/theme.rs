//! Which theme applies, and the toolkit's defaults set to it.

use super::fonts::{medium, strong};
use super::look::Look;
use super::tokens::{self, Tokens};
use egui::{Color32, Context, FontFamily, FontId, Stroke, TextStyle};

/// The theme the user chose, or the desktop's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Follow the desktop.
    System,
    /// Always dark.
    Dark,
    /// Always light.
    Light,
}

impl Theme {
    /// The theme named `word` (`system`, `dark`, `light`).
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        match word {
            "system" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    /// The word [`Self::of_word`] reads.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// The colours for `theme` now: the desktop's choice when it says one, else
/// light, as the NMT sites.
#[must_use]
pub fn tokens_for(ctx: &Context, look: &'static Look, theme: Theme) -> Tokens {
    let dark = match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => ctx.system_theme().is_some_and(|t| t == egui::Theme::Dark),
    };
    look.tokens(dark)
}

/// Sets the toolkit's text sizes, spacing and colours.
pub fn apply(ctx: &Context, t: &Tokens) {
    ctx.global_style_mut(|style| {
        use TextStyle::{Body, Button, Heading, Monospace, Small};
        style.text_styles = [
            (Small, FontId::new(t.look.meta, FontFamily::Proportional)),
            (Body, FontId::new(t.look.text, FontFamily::Proportional)),
            (Button, FontId::new(t.look.text, medium())),
            (Heading, FontId::new(t.look.hero, strong())),
            (Monospace, FontId::new(t.look.meta, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        style.spacing.button_padding = egui::vec2(f32::from(t.look.card_x), 10.0);
        style.spacing.interact_size.y = t.look.control;
        style.spacing.scroll.floating = true;
        // Seen without looking for it, and wide enough to take hold of.
        style.spacing.scroll.bar_width = 10.0;
        style.spacing.scroll.floating_width = 5.0;
        style.spacing.scroll.handle_min_length = 48.0;
        style.spacing.scroll.dormant_handle_opacity = 0.35;
        style.animation_time = tokens::DUR;
        let v = &mut style.visuals;
        *v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = t.ground;
        v.window_fill = t.surface;
        v.window_stroke = Stroke::new(1.0, t.edge);
        v.window_corner_radius = t.look.knob.radius();
        v.menu_corner_radius = t.look.knob.radius();
        v.window_shadow = egui::epaint::Shadow::NONE;
        v.popup_shadow = egui::epaint::Shadow::NONE;
        // Fields: the shared input's grey fill on the page.
        v.extreme_bg_color = t.raised;
        v.text_edit_bg_color = Some(t.raised);
        v.faint_bg_color = t.raised;
        v.override_text_color = Some(t.ink);
        v.weak_text_color = Some(t.dim);
        v.selection.bg_fill = t.seal_tint;
        // A field being typed in takes the shared ring.
        v.selection.stroke = Stroke::new(1.0, t.ring);
        v.text_cursor.stroke = Stroke::new(1.5, t.ink);
        v.hyperlink_color = t.seal_ink;
        controls(v, t);
    });
}

/// The controls egui draws itself (scroll bars, text fields): the shared
/// field's grey fill, its control edge, and the ring while in use.
fn controls(v: &mut egui::Visuals, t: &Tokens) {
    let round = t.look.knob.radius();
    let sets = [
        (&mut v.widgets.noninteractive, Color32::TRANSPARENT, t.edge),
        (&mut v.widgets.inactive, t.raised, t.control),
        (&mut v.widgets.hovered, t.raised_strong, t.control),
        (&mut v.widgets.active, t.raised_strong, t.ring),
        (&mut v.widgets.open, t.raised_strong, t.ring),
    ];
    for (set, fill, line) in sets {
        set.bg_fill = fill;
        set.weak_bg_fill = fill;
        set.bg_stroke = Stroke::new(1.0, line);
        set.fg_stroke = Stroke::new(1.0, t.ink);
        set.corner_radius = round;
        set.expansion = 0.0;
    }
}
