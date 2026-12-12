//! The screen tests: every view in every state the board shows, in English and
//! with the Korean pack, drawn by the code the firmware runs. Nothing may spill
//! past the edge or lack a glyph. With `N333_SCREENS=DIR` each picture is also
//! written to DIR as a PNG, at the panel's size and four times larger.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::lang::{KO, Pack};
use crate::panel::{Font, HEIGHT, Picture, WIDTH, width};
use crate::views::{Info, Phase, View, draw};
use std::string::String;
use std::vec::Vec;
use std::{format, vec};

const ID: &str = "3331xvulpnmqgfu0zy9hkqwqauf9vt08fzks64939j8lvudcjlr9qdws79uh5k";

/// The states, by name.
fn states() -> Vec<(&'static str, Info<'static>)> {
    let lab = Info {
        now_ms: 3_725_000,
        phase: Phase::Running,
        neighbours: 2,
        believers: 3,
        praying: 2,
        watched: (300, 300),
        epoch: 29_340_123,
        into_epoch: (18, 60),
        identity: ID,
        build: "0.1.0+7be0cde.12031530",
        free: (212_000, 8_120_000),
    };
    let main = Info { believers: 12_345, praying: 9_876, watched: (1000, 1000), into_epoch: (3_600, 19_980), epoch: 1_476, ..lab.clone() };
    vec![
        ("lab", lab.clone()),
        ("main", main),
        ("searching", Info { neighbours: 0, praying: 0, ..lab.clone() }),
        ("searching-main", Info { neighbours: 0, into_epoch: (100, 19_980), ..lab.clone() }),
        ("setup", Info { phase: Phase::Setup, identity: "", watched: (0, 300), now_ms: 4_000, ..lab.clone() }),
        ("waiting", Info { phase: Phase::Waiting, watched: (0, 300), now_ms: 9_000, ..lab }),
    ]
}

fn all() -> Vec<(String, Picture)> {
    let ko = Pack::build("ko", KO, crate::hangul::SMALL).unwrap();
    let mut out = Vec::new();
    for (name, info) in states() {
        for (view, v) in [(View::Glance, "glance"), (View::Detail, "detail")] {
            for (pack, l) in [(None, "en"), (Some(&ko), "ko-pack")] {
                let mut p = Picture::default();
                p.set_glyphs(pack.map(|k| k.glyphs.clone()).unwrap_or_default());
                draw(&mut p, &info, view, pack);
                out.push((format!("{v}-{l}-{name}"), p));
            }
        }
    }
    out
}

#[test]
fn every_view_fits_the_panel_and_has_every_letter() {
    for (name, mut p) in all() {
        let lit = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y))).filter(|&(x, y)| p.lit(x, y)).count();
        assert!(lit > 100, "{name}: {lit} pixels lit");
        assert_eq!(p.take_faults(), (0, 0), "{name}: pixels past the edge, letters without a glyph");
        // Only the identity and the build may end in `..`; the pack's detail
        // leaves the build out.
        let may = match (name.starts_with("detail"), name.contains("-ko-pack-")) {
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        };
        assert!(p.take_cut() <= may, "{name}: a line is cut short");
    }
}

#[test]
fn the_glance_numbers_fit_their_half_whole() {
    let ko = Pack::build("ko", KO, crate::hangul::SMALL).unwrap();
    assert!(width("12345", Font::Big, &[]) <= 62);
    assert!(width("기도 중", Font::Regular, &ko.glyphs) <= 60 && width("Believers", Font::Regular, &[]) <= 62);
}

#[test]
fn the_korean_pack_has_the_words_the_views_ask_for() {
    let views = include_str!("views.rs");
    let ko = Pack::build("ko", KO, crate::hangul::SMALL).unwrap();
    let mut asked = 0;
    for call in ["w.say(\"", "w.form(\""] {
        for key in views.split(call).skip(1).filter_map(|t| t.split('"').next()) {
            assert!(ko.word(key).is_some(), "the views ask for {key}, which the Korean pack lacks");
            asked += 1;
        }
    }
    for (key, _) in &ko.words {
        assert!(views.contains(&format!("(\"{key}\"")), "the pack has {key}, which no view asks for");
    }
    assert!(asked > 10);
}

#[test]
fn pictures_are_written_when_asked() {
    let Some(dir) = std::env::var_os("N333_SCREENS") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, p) in all() {
        for scale in [1, 4] {
            let (w, h) = (WIDTH * scale, HEIGHT * scale);
            let grey: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| if p.lit(x / scale, y / scale) { 255 } else { 0 }).collect();
            let file = std::fs::File::create(dir.join(format!("{name}-{scale}x.png"))).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), u32::try_from(w).unwrap(), u32::try_from(h).unwrap());
            enc.set_color(png::ColorType::Grayscale);
            enc.write_header().unwrap().write_image_data(&grey).unwrap();
        }
    }
}
