//! Newer versions of the plugins: the page's card with the last look, a look now and
//! the two switches, what a plugin's own row says of its next version, and the words
//! for where its next versions come from. Looking, comparing and downloading are the
//! module `update`'s and `link/plugged.rs`'s.

use super::super::pages::{self, Page};
use super::super::settings::place;
use super::super::update::{ask_look, doing_it, just_asked, looking, since, unheard};
use super::super::{Cx, by_way, setting, with_mark};
use super::{gallery, tr};
use crate::catalog::{count, say};
use crate::link::Order;
use crate::plugins::{Ask, Found, why};
use crate::ui::tokens;
use crate::ui::widgets::{Item, button, card, divider, note, panel, para, section};
use crate::update::{Ask as Updates, What};
use egui::{Id, RichText, Ui};
use n333_modkit::Way;
use n333_plugin::manifest::{Manifest, site_of};
use n333_plugin::store::{Entry, Shown};
use n333_plugin::updates::{Source, Trouble, source};

/// The card under the installed plugins.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    if !cx.snap.plugins.plan.plugins.is_empty() && cx.has("update") {
        kept(ui, cx);
    }
}

/// The last look and the two switches, on the page and among the updates of the settings.
pub(in crate::screen) fn kept(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    section(ui, &t, tr(lang, "plugins.updates"));
    let fresh = just_asked(ui, What::Plugins);
    let about = if fresh { tr(lang, "update.looking").to_string() } else { standing(cx) };
    let busy = fresh || doing_it(cx) || cx.snap.plugins.doing.is_some();
    card(ui, &t, |ui| {
        if !cx.snap.plugins.plan.plugins.is_empty() {
            let item = Item::new(tr(lang, "plugins.updates.last")).icon("layout-grid").about(&about);
            let (see, press) = item.with(ui, &t, |ui| {
                let see = !cx.snap.plugins.news().is_empty() && pages::open_now(ui.ctx()) != Page::Plugins;
                let see = see && button(ui, &t, tr(lang, "update.see"), true, true).clicked();
                (see, button(ui, &t, tr(lang, "update.look"), false, !busy).clicked())
            });
            if see {
                pages::open(ui, Page::Plugins);
            }
            if press {
                ask_look(ui, cx, What::Plugins);
            }
            divider(ui, &t);
        }
        let on = cx.snap.update.looks(What::Plugins);
        let every = say(lang, "plugins.updates.about", &[&count(lang, cx.snap.update.rule.minutes)]);
        let item = Item::new(tr(lang, "update.by_itself")).icon("bell").about(&every);
        let press = |ui: &mut Ui| with_mark(ui, cx, "plugins.updates", item, |item, ui| item.switch(ui, &t, Id::unique("plugins-look"), on, true));
        if place(ui, &t, "plugins.updates", press) {
            cx.orders.push(Order::Update(Updates::By(What::Plugins, !on)));
        }
        if on {
            divider(ui, &t);
            let auto = cx.snap.update.rule.plugins_auto;
            let item = Item::new(tr(lang, "plugins.auto")).icon("download").about(tr(lang, "plugins.auto.about"));
            let press = |ui: &mut Ui| with_mark(ui, cx, "plugins.auto", item, |item, ui| item.switch(ui, &t, Id::unique("plugins-auto"), auto, true));
            if place(ui, &t, "plugins.auto", press) {
                cx.orders.push(Order::Update(Updates::AutoPlugins(!auto)));
            }
        }
    });
}

/// What the last look came to, in a line or two.
fn standing(cx: &Cx<'_>) -> String {
    let (lang, v) = (cx.lang, &cx.snap.plugins);
    if looking(cx, What::Plugins) {
        return tr(lang, "update.looking").into();
    }
    let all: Vec<&Shown> = v.plan.plugins.iter().filter(|p| matches!(from(p), Some(Source::Release | Source::Site(_)))).collect();
    if all.is_empty() {
        return tr(lang, "plugins.updates.none").into();
    }
    let newer = all.iter().filter(|p| v.newer(p).is_some()).count();
    let unknown = all.iter().filter(|p| v.looked.plugins.get(&p.entry.id).is_some_and(|o| o.trouble.is_some())).count();
    let mut out = Vec::new();
    if newer > 0 {
        out.push(say(lang, "plugins.updates.new", &[&count(lang, newer as u64)]));
    }
    if let Some(w) = &v.looked.trouble {
        out.push(unheard(lang, &say(lang, &by_way(cx, why(&w.code, false)), &[&w.about]), v.looked.checked));
        return out.join("\n");
    }
    if v.looked.tried == 0 {
        return tr(lang, "update.never").into();
    }
    let asked = |p: &&&Shown| v.looked.plugins.contains_key(&p.entry.id);
    if newer + unknown == 0 && all.iter().filter(asked).count() == 0 {
        return tr(lang, "update.never").into();
    }
    if unknown > 0 {
        out.push(say(lang, "plugins.updates.unknown", &[&count(lang, unknown as u64)]));
    } else if newer == 0 {
        out.push(tr(lang, "plugins.updates.newest").into());
    }
    out.push(since(lang, v.looked.tried));
    out.join(" ")
}

fn from(p: &Shown) -> Option<Source> {
    p.opened.as_ref().ok().map(|o| source(&p.entry, &o.manifest))
}

/// On the row of the plugin `p`: the button for the newer version there is, or why it
/// could not be asked for.
pub(super) fn row(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) {
    let t = cx.t;
    let looked = &cx.snap.plugins.looked;
    let trouble = looked.plugins.get(&p.entry.id).and_then(|o| o.trouble.clone()).filter(|_| looked.trouble.is_none() && cx.has("update"));
    if trouble.is_none() && cx.snap.plugins.newer(p).is_none() {
        return;
    }
    ui.add_space(t.look.gap_card);
    panel(ui, &t, |ui| next(ui, cx, p, trouble));
}

fn next(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown, trouble: Option<Trouble>) {
    let (lang, t) = (cx.lang, cx.t);
    if let Some(new) = cx.snap.plugins.newer(p).cloned() {
        if gallery::coming(ui, cx, &p.entry.id) {
            ui.add_space(12.0);
            return;
        }
        let (name, free) = (say(lang, "plugins.version.new", &[&new.version]), cx.snap.plugins.doing.is_none());
        if setting(ui, cx, &name, &gallery::small(lang, new.size), |ui| button(ui, &t, tr(lang, "update.now"), true, free).clicked()) {
            cx.orders.push(Order::Plugin(Ask::Update(p.entry.id.clone())));
        }
    }
    // Said with the button too: what is offered may be older than what is out. What
    // stopped the whole look is said once, on the card.
    if let Some(w) = trouble {
        let site = matches!(from(p), Some(Source::Site(_)));
        para(ui, &t, &say(lang, &by_way(cx, why(&w.code, site)), &[&w.about]));
        ui.add_space(12.0);
    }
}

/// Among the rows of `p`: where its next versions come from, and the way back; whether
/// there was any.
pub(super) fn details(ui: &mut Ui, cx: &mut Cx<'_>, p: &Shown) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let from = p.opened.as_ref().ok().and_then(|o| comes(cx, &p.entry, &o.manifest));
    if let Some(words) = &from {
        Item::new(tr(lang, "plugins.updates")).icon("refresh-cw").about(words).show(ui, &t);
    }
    let Some(before) = p.entry.before.as_ref().filter(|_| p.entry.making.is_none()) else { return from.is_some() };
    if from.is_some() {
        divider(ui, &t);
    }
    let about = say(lang, "plugins.back.about", &[&before.version]);
    let free = cx.snap.plugins.doing.is_none();
    let item = Item::new(tr(lang, "plugins.back")).icon("undo-2").about(&about);
    let press = |item: Item<'_>, ui: &mut Ui| item.with(ui, &t, |ui| button(ui, &t, tr(lang, "update.back.press"), false, free).clicked());
    if with_mark(ui, cx, "plugins.back", item, press) {
        cx.orders.push(Order::Plugin(Ask::Back(p.entry.id.clone())));
    }
    true
}

/// Where the next versions of `m` come from, when that is not needmoretruth.
fn comes(cx: &Cx<'_>, entry: &Entry, m: &Manifest) -> Option<String> {
    match source(entry, m) {
        Source::Release | Source::Folder => None,
        Source::File => Some(tr(cx.lang, "plugins.updates.file").into()),
        Source::Site(url) => Some(site(cx, site_of(&url)?)),
    }
}

/// That its next versions are looked for at `host`, and what its owner then sees.
fn site(cx: &Cx<'_>, host: &str) -> String {
    let direct = cx.snap.way.as_ref().is_none_or(|w| w.way == Way::Direct);
    say(cx.lang, if direct { "plugins.updates.site" } else { "plugins.updates.site.hidden" }, &[host])
}

/// Before `f` is installed: where its next versions will come from.
pub(super) fn before(ui: &mut Ui, cx: &Cx<'_>, f: &Found) {
    let entry = Entry { key: f.key.clone(), making: f.making.clone(), ..Entry::default() };
    if let Some(words) = comes(cx, &entry, &f.opened.manifest) {
        ui.add_space(cx.t.look.gap_card);
        note(ui, RichText::new(words).size(cx.t.look.label).color(cx.t.ink));
        ui.add_space(tokens::GAP);
    }
}
