//! The settings everyone looks for first: the language, the theme, keeping 333 on,
//! and what it tells.

use super::super::pages::{self, Page};
use super::super::{Cx, letters, modules, parts, way};
use super::place;
use crate::catalog::{Lang, say, tr};
use crate::ui::theme::Theme;
use crate::ui::tokens;
use crate::ui::widgets::{self, Item, card, divider, segments};
use egui::{Id, Ui};

/// What a notice of a new letter says, by the word the module has for it.
const TELL: [(&str, &str); 4] = [("off", "letters.tell.off"), ("came", "letters.tell.came"), ("name", "letters.tell.name"), ("words", "letters.tell.words")];

pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(12.0);
    card(ui, &t, |ui| {
        place(ui, &t, "home.lang", |ui| {
            let name = tr(lang, "home.lang");
            if let Some(l) = Item::new(name).icon("languages").with(ui, &t, |ui| widgets::pick(ui, &t, name, &Lang::all(), lang)) {
                cx.new_lang = Some(l);
            }
        });
        divider(ui, &t);
        place(ui, &t, "theme", |ui| {
            let all = [(Theme::Light, tr(lang, "theme.light")), (Theme::Dark, tr(lang, "theme.dark")), (Theme::System, tr(lang, "theme.system"))];
            let item = Item::new(tr(lang, "theme")).icon(if t.dark { "moon" } else { "sun" });
            if let Some(theme) = item.with(ui, &t, |ui| segments(ui, &t, Id::unique("settings-theme"), &all, cx.theme)) {
                cx.new_theme = Some(theme);
            }
        });
        // A look that was brought here can be taken off and put on where the theme is.
        if let Some((name, on)) = cx.worn.clone() {
            divider(ui, &t);
            let (name, about) = (say(lang, "looks.row", &[&name]), say(lang, "looks.row.about", &[crate::wear::KEY]));
            if Item::new(&name).icon("image").about(&about).switch(ui, &t, Id::unique("worn"), on, true) {
                cx.ask = Some(crate::wear::Ask::On(!on));
            }
        }
    });
    // A computer kept without the internet runs no node and gets no letters.
    if !cx.snap.offline {
        ui.add_space(tokens::GAP * 2.0);
        card(ui, &t, |ui| way::node(ui, cx));
    }
    if !cx.snap.offline && cx.has("letters") && cx.snap.installed.iter().any(|(n, _)| n == "mail") {
        ui.add_space(tokens::GAP * 2.0);
        card(ui, &t, |ui| {
            place(ui, &t, "mod.mail", |ui| modules::module_row(ui, cx, "mail"));
            if letters::on(cx) {
                divider(ui, &t);
                place(ui, &t, "letters.set.tell", |ui| notices(ui, cx));
            }
        });
    }
    ui.add_space(tokens::GAP * 2.0);
    card(ui, &t, |ui| {
        let item = Item::new(tr(lang, "plugins.features")).icon("package").about(tr(lang, "settings.features.about"));
        if place(ui, &t, "plugins.features", |ui| item.open(ui, &t)) {
            pages::open(ui, Page::Features);
        }
    });
    parts::at(ui, cx, "settings");
    if cx.has("maker") {
        super::super::maker(ui, cx);
    }
}

/// What a notice on the desktop says of a new letter.
fn notices(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let view = cx.letters.view();
    let now = view.figures.word("tell");
    let all: Vec<(usize, &str)> = TELL.iter().enumerate().map(|(i, (_, key))| (i, tr(lang, key))).collect();
    let here = TELL.iter().position(|(word, _)| *word == now).unwrap_or(0);
    let name = tr(lang, "letters.set.tell");
    let picked = Item::new(name).icon("bell").with(ui, &t, |ui| widgets::pick(ui, &t, name, &all, here));
    if let Some((word, _)) = picked.and_then(|i| TELL.get(i)) {
        cx.letters.tell(&format!("set tell {word}"));
    }
}
