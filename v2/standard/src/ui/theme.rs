//! Which theme applies, and the toolkit's defaults set to it.

use super::fonts::strong;
use super::tokens::{self, Tokens};
use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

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
}

/// The colours for `theme` now: the desktop's choice when it says one, else
/// light, as the 333 site.
#[must_use]
pub fn tokens_for(ctx: &Context, theme: Theme) -> Tokens {
    let dark = match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => ctx.system_theme().is_some_and(|t| t == egui::Theme::Dark),
    };
    if dark { tokens::dark() } else { tokens::light() }
}

/// Sets the toolkit's text sizes, spacing and colours.
pub fn apply(ctx: &Context, t: &Tokens) {
    ctx.global_style_mut(|style| {
        use TextStyle::{Body, Button, Heading, Monospace, Small};
        style.text_styles = [
            (Small, FontId::new(tokens::META, FontFamily::Proportional)),
            (Body, FontId::new(tokens::TEXT, FontFamily::Proportional)),
            (Button, FontId::new(tokens::TEXT, strong())),
            (Heading, FontId::new(tokens::HERO, strong())),
            (Monospace, FontId::new(tokens::META, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(tokens::GAP, tokens::GAP);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = tokens::CONTROL;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 6.0;
        style.animation_time = 0.12;
        let v = &mut style.visuals;
        *v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = t.ground;
        v.window_fill = t.ground;
        v.window_stroke = Stroke::new(1.0, t.edge_strong);
        v.window_shadow = egui::epaint::Shadow::NONE;
        v.popup_shadow = egui::epaint::Shadow::NONE;
        v.extreme_bg_color = t.raised;
        v.faint_bg_color = t.raised;
        v.override_text_color = Some(t.ink);
        v.weak_text_color = Some(t.dim);
        v.selection.bg_fill = t.seal.gamma_multiply(0.3);
        v.selection.stroke = Stroke::new(1.0, t.ink);
        v.text_cursor.stroke = Stroke::new(1.5, t.seal);
        v.hyperlink_color = t.seal_ink;
        let round = CornerRadius::same(tokens::RADIUS_CONTROL);
        let sets = [
            (&mut v.widgets.noninteractive, Color32::TRANSPARENT, t.edge),
            (&mut v.widgets.inactive, t.raised, t.edge_strong),
            (&mut v.widgets.hovered, t.raised, t.faint),
            (&mut v.widgets.active, t.raised, t.ink),
            (&mut v.widgets.open, t.raised, t.ink),
        ];
        for (set, fill, line) in sets {
            set.bg_fill = fill;
            set.weak_bg_fill = fill;
            set.bg_stroke = Stroke::new(1.0, line);
            set.fg_stroke = Stroke::new(1.0, t.ink);
            set.corner_radius = round;
            set.expansion = 0.0;
        }
    });
}
