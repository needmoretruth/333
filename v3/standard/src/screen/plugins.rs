//! The plugins: those 333 made and those their user put in, a card each with its switch;
//! a file somebody handed over; and the ways to a plugin's own page ([`one`]) and to making
//! one ([`make`]). What was looked into takes the page until its user has answered
//! ([`found`]). Nothing here can be changed or hidden by a plugin.

mod cards;
mod features;
mod found;
mod gallery;
mod list;
mod make;
mod newer;
mod one;

use super::Cx;
use super::choose::{self, Chosen};
use super::pages::{self, Page};
use crate::catalog::{say, tr};
use crate::link::Order;
use crate::plugins::{Ask, Doing, Trouble, is_ours};
use crate::ui::fonts::strong;
use crate::ui::widgets::{self, Item, banner, button, card, divider, note, panel, para, section, wait_run};
use egui::{Id, Label, Pos2, Rect, RichText, Ui};
use n333_plugin::names;
use n333_plugin::store::Shown;
use std::path::PathBuf;

/// The words of a module kind's, a setting's or a feature's name in the catalogue.
pub(super) fn named(cx: &Cx<'_>, what: &str, name: &str) -> &'static str {
    tr(cx.lang, &format!("plugins.{what}.{name}"))
}

/// What a value of a setting is called in the window: on, off, or its own word.
pub(super) fn valued(cx: &Cx<'_>, name: &str, value: &str) -> String {
    match names::setting(name).map(|s| s.values) {
        Some(names::Values::Switch) => tr(cx.lang, if value == "on" { "plugins.on" } else { "plugins.off" }).to_string(),
        Some(names::Values::Number(..)) => value.parse().map_or_else(|_| value.to_string(), |n| crate::catalog::count(cx.lang, n)),
        _ if name == names::MESSAGE => super::tag::message(cx.lang, value),
        Some(names::Values::Words([])) => {
            crate::catalog::Lang::all().into_iter().find(|l| l.0.code() == value).map_or_else(|| value.to_string(), |l| l.1.to_string())
        }
        _ => {
            let key = format!("plugins.value.{name}.{value}");
            tr(cx.lang, &key).to_string()
        }
    }
}

/// Newer versions of them, among the updates of the settings.
pub(super) use newer::kept as updates;

/// What the app comes with and can do without, a page of the settings.
pub(super) use features::show as features;

/// The number of the page of the plugin `id`.
pub(super) fn number(id: &str) -> u64 {
    Id::unique(("plugin-of", id)).value()
}

/// A file dropped anywhere on the window that is a plugin: looked into, on this page.
pub(super) fn dropped(ui: &Ui, cx: &mut Cx<'_>) -> bool {
    let ours =
        |p: &str| p.to_ascii_lowercase().ends_with(&format!(".{}", n333_plugin::ENDING)) || std::path::Path::new(p).join(n333_plugin::MANIFEST).is_file();
    if cx.snap.has_identity
        && let Some(p) = choose::dropped(ui).filter(|p| ours(p))
    {
        look(ui, cx, &p);
        return true;
    }
    false
}

fn look(ui: &Ui, cx: &mut Cx<'_>, path: &str) {
    cx.orders.push(Order::Plugin(Ask::Look(PathBuf::from(path))));
    pages::open(ui, Page::Plugins);
}

/// One of the pages: all of them, the one of the plugin `Plug` names, or making one.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, page: Page) {
    if let Some(f) = cx.snap.plugins.found.clone() {
        found::show(ui, cx, &f);
        return;
    }
    if page == Page::Make {
        make::show(ui, cx);
        return;
    }
    if page == Page::Plugins {
        para(ui, &cx.t, tr(cx.lang, "plugins.about"));
    }
    doing(ui, cx);
    went_wrong(ui, cx);
    let back = Id::unique("plugins-back");
    match super::away::back(ui, cx) {
        Some(top) => bring(ui, back, top, "back"),
        None => unseen(ui, back),
    }
    match page {
        Page::Plug(n) => one::show(ui, cx, n),
        _ => all(ui, cx),
    }
}

/// The cards, and what else there is to do.
fn all(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    one::answer(ui, cx);
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    let carried = std::sync::Arc::clone(&cx.snap.plugins.carried);
    let ours = |p: &&Shown| p.entry.making.is_none() && is_ours(p.entry.key.as_deref());
    let (mut official, other): (Vec<&Shown>, Vec<&Shown>) = plan.plugins.iter().partition(ours);
    // As the app shows them, whichever is over the other.
    official.sort_by_key(|p| carried.iter().position(|c| c.id == p.entry.id).unwrap_or(usize::MAX));
    let gone: Vec<_> = carried.iter().filter(|c| !plan.plugins.iter().any(|p| p.entry.id == c.id)).collect();
    if !official.is_empty() || !gone.is_empty() {
        section(ui, &t, tr(lang, "plugins.gallery"));
        cards::show(ui, cx, &official);
        if !gone.is_empty() {
            ui.add_space(if official.is_empty() { 0.0 } else { 16.0 });
            card(ui, &t, |ui| {
                for (i, c) in gone.iter().enumerate() {
                    if i > 0 {
                        divider(ui, &t);
                    }
                    let item = Item::new(c.name.get(lang.code())).icon("layout-grid").about(tr(lang, "plugins.gone"));
                    let free = cx.snap.plugins.doing.is_none();
                    if item.with(ui, &t, |ui| button(ui, &t, tr(lang, "plugins.restore"), false, free).clicked()) {
                        cx.orders.push(Order::Plugin(Ask::Restore(c.id.clone())));
                    }
                }
            });
        }
    }
    // A computer kept without the internet downloads nothing: its plugins come as files.
    if carried.is_empty() && !cx.snap.offline {
        gallery::show(ui, cx);
    }
    if !other.is_empty() {
        section(ui, &t, tr(lang, "plugins.installed"));
        cards::show(ui, cx, &other);
    }
    hand_over(ui, cx);
    ui.add_space(16.0);
    let made = card(ui, &t, |ui| Item::new(tr(lang, "plugins.make.title")).icon("pencil").about(tr(lang, "plugins.make.title.about")).open(ui, &t));
    if made {
        pages::open(ui, Page::Make);
    }
    newer::show(ui, cx);
}

/// What goes on now because of a plugin: in the words of what it does, never as
/// something to wait for without a reason.
fn doing(ui: &mut Ui, cx: &Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let to_tor = matches!(cx.snap.way.as_ref().map(|w| &w.way), Some(n333_modkit::Way::Tor(_)))
        && match &cx.snap.node {
            crate::link::Node::Starting | crate::link::Node::Restarting => true,
            crate::link::Node::Running => cx.snap.status.as_ref().is_some_and(|s| matches!(s.transport, Some((_, false)))),
            _ => false,
        };
    let key = match &cx.snap.plugins.doing {
        Some(Doing::Look) => "plugins.doing.look",
        Some(Doing::Save) => "plugins.doing.save",
        Some(Doing::Name) => "names.doing",
        Some(Doing::Put) if !to_tor => "plugins.doing.put",
        // On the card of the plugin itself.
        Some(Doing::Get(_)) => return,
        _ if to_tor => "plugins.doing.tor",
        _ => return,
    };
    // One that cannot start is not waited for.
    let failed = match super::home::stage_of(ui, cx, cx.snap.status.as_ref()) {
        super::home::Stage::TorFailed(folder) if key == "plugins.doing.tor" => Some(super::home::tor_failed(cx, folder)),
        _ => None,
    };
    let title = if failed.is_some() { "home.tor_failed" } else { key };
    ui.add_space(t.look.gap_card);
    panel(ui, &t, |ui| {
        ui.add(Label::new(RichText::new(tr(lang, title)).family(strong()).size(t.look.section).color(t.ink)).wrap().selectable(false));
        ui.add_space(12.0);
        if let Some(why) = failed {
            para(ui, &t, &why);
            return;
        }
        wait_run(ui, &t);
        if key == "plugins.doing.tor" {
            ui.add_space(10.0);
            para(ui, &t, tr(lang, "plugins.doing.tor.under"));
        }
    });
}

/// The sentence of `trouble`, and under it what it is about, for a maker.
fn trouble(ui: &mut Ui, cx: &Cx<'_>, w: &Trouble) {
    let (lang, t) = (cx.lang, cx.t);
    let key = super::by_way(cx, w.key);
    let whole = say(lang, &key, &[&w.about]);
    note(ui, RichText::new(&whole).size(t.look.text).color(t.ink));
    // Where the sentence has no place for it: a maker needs it word for word.
    let download = ["held", "download", "offline"].iter().any(|k| w.key.strip_prefix("plugins.bad.") == Some(k));
    if !w.about.is_empty() && !download && !tr(lang, &key).contains("{}") {
        ui.add_space(4.0);
        ui.add(Label::new(RichText::new(&w.about).size(t.look.meta).color(t.dim)).wrap());
    }
}

/// What went wrong last, until its user has read it.
pub(super) fn went_wrong(ui: &mut Ui, cx: &mut Cx<'_>) {
    let id = Id::unique("plugins-trouble");
    let Some(w) = cx.snap.plugins.trouble.clone() else { return unseen(ui, id) };
    let (lang, t) = (cx.lang, cx.t);
    ui.add_space(t.look.gap_card);
    let top = ui.cursor().min;
    banner(ui, &t, |ui| {
        trouble(ui, cx, &w);
        ui.add_space(12.0);
        if button(ui, &t, tr(lang, "plugins.close"), false, true).clicked() {
            cx.orders.push(Order::Plugin(Ask::Leave));
        }
    });
    bring(ui, id, top, &format!("{} {}", w.key, w.about));
}

/// That the name could not be changed, where it was asked for.
pub(super) fn name_trouble(ui: &mut Ui, cx: &mut Cx<'_>) {
    if cx.snap.plugins.trouble.as_ref().is_some_and(|w| w.key == "plugins.bad.name") {
        went_wrong(ui, cx);
    }
}

/// Brings what was just drawn from `top` on into sight, once for each `what`: it came
/// of something pressed elsewhere on a page longer than the window.
fn bring(ui: &Ui, id: Id, top: Pos2, what: &str) {
    if ui.data(|d| d.get_temp::<String>(id)).is_none_or(|seen| seen != what) {
        ui.scroll_to_rect(Rect::from_min_max(top, ui.min_rect().right_bottom()).expand(12.0), None);
        ui.data_mut(|d| d.insert_temp(id, what.to_string()));
    }
}

/// What `id` said is gone: the next time it says it is news again.
fn unseen(ui: &Ui, id: Id) {
    ui.data_mut(|d| d.remove::<String>(id));
}

/// A file somebody handed over: dropped on the window or chosen.
fn hand_over(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    let id = Id::unique("plugins-file");
    if let Some(p) = picked(ui, id) {
        look(ui, cx, &p);
    }
    let held = choose::held_over(ui);
    section(ui, &t, tr(lang, "plugins.file.title"));
    panel(ui, &t, |ui| {
        let words = |ui: &mut Ui| {
            let key = if held {
                "plugins.file.drop"
            } else if choose::takes_a_drop() {
                "plugins.file.about"
            } else {
                "plugins.file.choose.about"
            };
            note(ui, RichText::new(tr(lang, key)).size(t.look.text).color(t.ink));
            ui.add_space(4.0);
            para(ui, &t, tr(lang, "plugins.file.offline"));
        };
        let press = tr(lang, "plugins.file.choose");
        let pressed = beside(ui, words, widgets::button_width(ui, &t, press), |ui| button(ui, &t, press, false, true).clicked());
        if pressed {
            choose::ask(ui, id, press, true);
        }
        if let Some(p) = written(ui, cx, id, "plugins.file.path") {
            look(ui, cx, &p);
        }
    });
}

/// What was chosen in the system's window for `id`. Where the system has none, its
/// path is written by hand from then on ([`written`]).
pub(super) fn picked(ui: &Ui, id: Id) -> Option<String> {
    match choose::answer(ui, id)? {
        Chosen::Path(p) => Some(p),
        Chosen::NoWindow => {
            ui.data_mut(|d| d.insert_temp(id.with("by hand"), String::new()));
            None
        }
        Chosen::Nothing => None,
    }
}

/// The place to write the path for `id` in, where the system has no window to choose
/// it in; the path once it was written. `hint` is the key of what it is a path of.
pub(super) fn written(ui: &mut Ui, cx: &Cx<'_>, id: Id, hint: &str) -> Option<String> {
    let by_hand = id.with("by hand");
    let mut path = ui.data(|d| d.get_temp::<String>(by_hand))?;
    ui.add_space(10.0);
    let r = widgets::field(ui, &cx.t, &mut path, tr(cx.lang, hint), ui.available_width(), 1);
    ui.add_space(14.0);
    let done = (r.lost_focus() && !path.trim().is_empty()).then(|| path.trim().to_string());
    if done.is_some() {
        ui.data_mut(|d| d.remove::<String>(by_hand));
    } else {
        ui.data_mut(|d| d.insert_temp(by_hand, path));
    }
    done
}

/// `words` with a control `need` wide at their right, or under them where there is
/// no room for both.
pub(super) fn beside<R>(ui: &mut Ui, words: impl FnOnce(&mut Ui), need: f32, control: impl FnOnce(&mut Ui) -> R) -> R {
    let whole = ui.available_width();
    if whole - need - 24.0 < 280.0 {
        words(ui);
        ui.add_space(14.0);
        return control(ui);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        ui.vertical(|ui| {
            ui.set_width(whole - need - 24.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            words(ui);
        });
        control(ui)
    })
    .inner
}

/// Whether what `id` names is unfolded; pressed, its line folds it or not.
fn folded(ui: &mut Ui, cx: &Cx<'_>, id: Id, open: &str, close: &str) -> bool {
    let is = super::open_state(ui, id);
    if widgets::quiet_button(ui, &cx.t, if is { close } else { open }).clicked() {
        ui.data_mut(|d| d.insert_temp(id, !is));
        ui.ctx().request_repaint();
    }
    is
}

#[cfg(test)]
mod tests {
    use crate::catalog::{Lang, tr};
    use n333_plugin::names::{FEATURES, SETTINGS, Values};

    #[test]
    fn everything_a_plugin_names_has_its_words() {
        let has = |key: &str| {
            for lang in Lang::ALL {
                assert_ne!(tr(lang, key), key, "{lang:?}");
            }
        };
        for s in SETTINGS {
            has(&format!("plugins.setting.{}", s.name));
            // What each value is to its user, beside what it is called.
            match s.values {
                Values::Switch => ["on", "off"].iter().for_each(|w| has(&format!("plugins.does.{}.{w}", s.name))),
                Values::Words([]) | Values::Number(..) => has(&format!("plugins.does.{}", s.name)),
                Values::Words(words) => words.iter().for_each(|w| {
                    has(&format!("plugins.value.{}.{w}", s.name));
                    has(&format!("plugins.does.{}.{w}", s.name));
                }),
            }
            if s.asks.is_some() {
                has(&format!("plugins.ask.{}", s.name));
                has(&format!("plugins.ask.{}.body", s.name));
            }
        }
        for f in FEATURES {
            has(&format!("plugins.feature.{}", f.name));
            has(&format!("plugins.feature.{}.about", f.name));
        }
        for a in ["facts", "site", "any", "near", "settings", "notice", "messages", "circuits", "unknown", "folder"] {
            has(&format!("plugins.allow.{a}"));
        }
    }
}
