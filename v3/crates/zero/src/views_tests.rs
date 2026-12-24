//! The screen tests: every view in every state the board shows, in English and
//! with the Korean pack, drawn by the code the firmware runs. Nothing may spill
//! past the edge or lack a glyph. With `N333_SCREENS=DIR` each picture is also
//! written to DIR as a PNG, at the panel's size and four times larger.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::lang::{KO, Pack};
use crate::panel::{HEIGHT, Picture, WIDTH};
use crate::views::{Info, Pc, Phase, View, draw};
use std::string::String;
use std::vec::Vec;
use std::{format, vec};

const ID: &str = "333333a07c4b1e95d2f86a0c3b7e418fd59260ab1c7e83f4d06b952ea8c1f73d";

/// The states, by name.
fn states() -> Vec<(&'static str, Info<'static>)> {
    let lab = Info {
        now_ms: 3_720_000,
        phase: Phase::Running,
        pc: Pc::Talking,
        wifi: None,
        neighbours: 2,
        believers: 3,
        praying: 2,
        watched: (300, 300),
        epoch: 29_340_123,
        into_epoch: (18, 60),
        identity: ID,
        threes: 6,
        build: "0.333.0",
        free: (212_000, 8_120_000),
    };
    let main = Info {
        believers: 12_345,
        praying: 9_876,
        neighbours: 8,
        watched: (1000, 1000),
        into_epoch: (13_600, 19_980),
        epoch: 1_476,
        wifi: Some(true),
        pc: Pc::Away,
        ..lab.clone()
    };
    let first = Info { phase: Phase::Setup, identity: "", watched: (0, 300), now_ms: 4_000, ..lab.clone() };
    let waiting = Info { phase: Phase::Waiting, watched: (0, 300), now_ms: 9_000, ..lab.clone() };
    vec![
        ("lab", lab.clone()),
        ("main", main.clone()),
        ("many", Info { believers: 123_456, praying: 98_765, threes: 12, build: "0.1.0+7be0cde.12031530", ..main.clone() }),
        ("fresh", Info { into_epoch: (1, 19_980), ..main.clone() }),
        ("searching", Info { neighbours: 0, praying: 0, ..lab.clone() }),
        ("wifi-down", Info { wifi: Some(false), ..main }),
        ("unplugged", Info { pc: Pc::Away, ..lab.clone() }),
        ("pc-idle", Info { pc: Pc::Plugged, ..lab.clone() }),
        ("setup", first.clone()),
        ("setup-pc-idle", Info { pc: Pc::Plugged, ..first.clone() }),
        ("setup-away", Info { pc: Pc::Away, ..first }),
        ("waiting", waiting.clone()),
        ("waiting-away", Info { pc: Pc::Away, ..waiting.clone() }),
        ("waiting-wifi", Info { wifi: Some(false), ..waiting.clone() }),
        ("waiting-time", Info { wifi: Some(true), ..waiting }),
        ("writing", Info { phase: Phase::Writing, ..lab }),
    ]
}

/// Every state in every view, language, line and page.
fn all() -> Vec<(String, Picture)> {
    let ko = Pack::build("ko", KO, crate::hangul::SMALL).unwrap();
    let mut out = Vec::new();
    for (name, info) in states() {
        // The glance has three lines in turn, the detail four pages.
        for (view, v, step, turns) in [(View::Glance, "glance", 4_000, 3), (View::Detail, "detail", 5_000, 4)] {
            for (pack, l) in [(None, "en"), (Some(&ko), "ko-pack")] {
                for turn in 0..turns {
                    let mut p = Picture::default();
                    p.set_glyphs(pack.map(|k| k.glyphs.clone()).unwrap_or_default());
                    draw(&mut p, &Info { now_ms: info.now_ms + turn * step, ..info.clone() }, view, pack);
                    out.push((format!("{v}-{l}-{name}-{turn}"), p));
                }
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
        // Only a developer's long build name may end in `..`.
        let may = u32::from(name.starts_with("detail") && name.contains("-many-"));
        assert!(p.take_cut() <= may, "{name}: a line is cut short");
    }
}

#[test]
fn the_flames_move_and_the_candles_burn_down() {
    let (_, info) = states().swap_remove(0);
    let at = |now_ms: u64, into: u64| {
        let mut p = Picture::default();
        draw(&mut p, &Info { now_ms, into_epoch: (into, 60), ..info.clone() }, View::Glance, None);
        p
    };
    let art = |p: &Picture| (0..42).flat_map(|y| (0..40).map(move |x| (x, y))).map(|(x, y)| p.lit(x, y)).collect::<Vec<_>>();
    assert_ne!(art(&at(0, 10)), art(&at(130, 10)));
    let lit = |p: &Picture| art(p).iter().filter(|on| **on).count();
    assert!(lit(&at(0, 5)) > lit(&at(0, 55)) + 200);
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

/// The glance as it moves: ten pictures one after the other, then ten through
/// a round.
fn film() -> Vec<(String, Picture)> {
    let (_, info) = states().swap_remove(0);
    let at = |name: String, now_ms: u64, into: u64| {
        let mut p = Picture::default();
        draw(&mut p, &Info { now_ms, into_epoch: (into, 60), ..info.clone() }, View::Glance, None);
        (name, p)
    };
    let flames = (0..10).map(|i| at(format!("film-flames-{i}"), i * 130, 18));
    flames.chain((0..10).map(|i| at(format!("film-round-{i}"), 0, i * 6 + 5))).collect()
}

#[test]
fn pictures_are_written_when_asked() {
    let Some(dir) = std::env::var_os("N333_SCREENS") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, p) in all().into_iter().chain(film()) {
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
