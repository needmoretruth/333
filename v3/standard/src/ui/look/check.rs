//! Sees to it that a look can be read: ink that is too close to what it stands on
//! is moved toward black or white, no further than it needs.

use super::file::Note;
use super::{Look, Palette, Picture};
use crate::ui::look::file::hex;
use egui::Color32;

/// The least contrast of words (WCAG 2.2, 1.4.3), and of the ring of the keyboard (1.4.11).
const WORDS: f32 = 4.5;
const RING: f32 = 3.0;

/// How light a colour is to the eye.
pub(super) fn light(c: Color32) -> f32 {
    let part = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.039_28 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
}

/// How far apart two opaque colours are to the eye.
pub(super) fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `c` as it is seen on `ground`.
pub(super) fn on(ground: Color32, c: Color32) -> Color32 {
    ground.blend(c)
}

/// `ink` moved no further than it must be read on all of `grounds`; none where
/// neither black nor white can be.
fn readable(ink: Color32, grounds: &[Color32], least: f32) -> Option<Color32> {
    let fine = |c: Color32| grounds.iter().all(|g| contrast(c, *g) >= least);
    if fine(ink) {
        return Some(ink);
    }
    let to = |end: Color32| (1..=25_u8).map(move |n| (n, ink.lerp_to_gamma(end, f32::from(n) / 25.0))).find(|(_, c)| fine(*c));
    match (to(Color32::BLACK), to(Color32::WHITE)) {
        (Some((a, black)), Some((b, white))) => Some(if a <= b { black } else { white }),
        (black, white) => black.or(white).map(|(_, c)| c),
    }
}

/// Each ink of a page, and what it can stand on.
const INKS: [(&str, &[&str]); 7] = [
    ("text-soft", &["page", "card", "fill"]),
    ("text-faint", &["page", "card"]),
    ("accent-text", &["page", "card"]),
    ("wait-text", &["page", "card", "wait-fill"]),
    ("bad-text", &["page", "card", "bad-fill"]),
    ("text-inverse", &["text"]),
    ("on-accent", &["accent"]),
];

fn get(p: &Palette, name: &str) -> Color32 {
    p.colours.iter().find(|(n, _)| *n == name).map_or(Color32::BLACK, |(_, c)| *c)
}

fn put(p: &mut Palette, name: &str, colour: Color32) {
    if let Some((_, c)) = p.colours.iter_mut().find(|(n, _)| *n == name) {
        *c = colour;
    }
}

/// What `name` looks like where it lies: some are laid over the page and the card.
fn seen(p: &Palette, name: &str) -> Vec<Color32> {
    let c = get(p, name);
    if c.is_opaque() { vec![c] } else { vec![on(get(p, "page"), c), on(get(p, "card"), c)] }
}

/// Makes every word of `look` readable; `backs` are the darkest and the lightest
/// the pages' ground gets under its picture, in the light theme and the dark one.
pub(super) fn mend(look: &mut Look, backs: [Vec<Color32>; 2], notes: &mut Vec<Note>) {
    let flat = look.fill == super::Fill::Flat;
    let mut pictures = match &look.picture {
        Picture::Lights(l) => l.lamps.map(|l| vec![l.ground]),
        Picture::Pillars(_) => [Vec::new(), Vec::new()],
    };
    for (((p, theme), back), picture) in look.themes.iter_mut().zip(["light", "dark"]).zip(backs).zip(&mut pictures) {
        let mut bare = back;
        bare.push(get(p, "page"));
        bare.append(&mut picture.clone());
        page_first(p, theme, &bare, notes);
        for (ink, under) in INKS {
            let mut grounds: Vec<Color32> = under.iter().flat_map(|g| seen(p, g)).collect();
            if under.contains(&"page") {
                grounds.extend(&bare);
            }
            if ink == "on-accent" && !flat {
                let [_, b, c, d, _] = p.planes;
                grounds = vec![b, c, d];
            }
            // Of the planes one is as light as another is dark: the middle one counts then.
            let new = readable(get(p, ink), &grounds, WORDS).or_else(|| {
                if ink == "on-accent" {
                    return readable(get(p, ink), &[get(p, "accent")], WORDS);
                }
                // The page and the card can be read on by now: a ground of its own gives way.
                for own in under.iter().filter(|g| !matches!(**g, "page" | "card")) {
                    notes.push(Note::wrong("looks.ground", &[&format!("{theme}.{own}")]));
                    let page = get(p, "page");
                    put(p, own, page);
                }
                bare.push(get(p, "card"));
                readable(get(p, ink), &bare, WORDS)
            });
            change(p, theme, ink, new, notes);
        }
        let ring = readable(get(p, "focus"), &[get(p, "page"), get(p, "card")], RING);
        change(p, theme, "focus", ring, notes);
    }
    if let Picture::Lights(l) = &mut look.picture {
        for ((lamp, theme), page) in l.lamps.iter_mut().zip(["light", "dark"]).zip(&look.themes) {
            for (name, ink, ground) in [("quote", &mut lamp.quote, lamp.ground), ("pill-text", &mut lamp.pill_ink, on(on(lamp.ground, lamp.tray), lamp.pill))] {
                let new = readable(*ink, &[ground], WORDS).unwrap_or_else(|| get(page, "text"));
                if new != *ink {
                    notes.push(Note::wrong("looks.contrast", &[&format!("{theme}.picture.{name}"), &hex(new)]));
                    *ink = new;
                }
            }
        }
    }
}

/// The text itself: every ground it cannot be read on together with the page becomes the page's.
fn page_first(p: &mut Palette, theme: &str, bare: &[Color32], notes: &mut Vec<Note>) {
    let text = get(p, "text");
    let ink = readable(text, bare, WORDS).unwrap_or_else(|| if light(get(p, "page")) > 0.18 { Color32::BLACK } else { Color32::WHITE });
    let all: Vec<Color32> = bare.iter().copied().chain(["card", "fill", "fill-strong", "picked"].iter().flat_map(|g| seen(p, g))).collect();
    if let Some(both) = readable(text, &all, WORDS) {
        change(p, theme, "text", Some(both), notes);
        return;
    }
    change(p, theme, "text", Some(ink), notes);
    for ground in ["card", "fill", "fill-strong", "picked"] {
        if seen(p, ground).iter().any(|g| contrast(*g, ink) < WORDS) {
            notes.push(Note::wrong("looks.ground", &[&format!("{theme}.{ground}")]));
            let page = get(p, "page");
            put(p, ground, page);
        }
    }
}

fn change(p: &mut Palette, theme: &str, name: &str, new: Option<Color32>, notes: &mut Vec<Note>) {
    let Some(new) = new.filter(|c| *c != get(p, name)) else { return };
    notes.push(Note::wrong("looks.contrast", &[&format!("{theme}.{name}"), &hex(new)]));
    put(p, name, new);
}
