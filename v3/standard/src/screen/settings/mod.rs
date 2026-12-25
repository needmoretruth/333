//! The settings: their groups down the left with a field that finds a thing by the
//! words people have for it, and one group beside them. A narrow window shows the
//! groups first and a group as a page of its own.

mod general;
mod name;
mod reset;

use super::pages::{self, Page};
use super::{Cx, expert, machine, manual, share, update, way};
use crate::catalog::{Lang, say, tr};
use crate::ui::fonts::strong;
use crate::ui::look::Heads;
use crate::ui::tokens;
use crate::ui::widgets::{self, Item, card, divider};
use egui::{Align, Id, Layout, Rect, RichText, Ui, UiBuilder, pos2, vec2};

/// The groups of the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Group {
    /// The language, the theme, keeping 333 on, and what it tells.
    #[default]
    General,
    /// The way the node is connected.
    Connection,
    /// The name, its backup, a new name, new keys, and ending it.
    Name,
    /// What 333 takes of the computer.
    Space,
    /// The newer versions.
    Updates,
    /// Handing 333 on.
    Share,
    /// What takes things away.
    Reset,
    /// The node's own values and every command.
    Expert,
}

/// The groups in their order.
const GROUPS: [Group; 8] = [Group::General, Group::Connection, Group::Name, Group::Space, Group::Updates, Group::Share, Group::Reset, Group::Expert];

impl Group {
    /// The key of its name.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::General => "settings.general",
            Self::Connection => "way.title",
            Self::Name => "settings.name",
            Self::Space => "settings.space",
            Self::Updates => "settings.updates",
            Self::Share => "settings.share",
            Self::Reset => "settings.reset",
            Self::Expert => "settings.expert",
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::General => "settings",
            Self::Connection => "globe",
            Self::Name => "user",
            Self::Space => "folder",
            Self::Updates => "refresh-cw",
            Self::Share => "share-2",
            Self::Reset => "trash-2",
            Self::Expert => "terminal",
        }
    }

    /// The key of what the manual says of it, where that is another one.
    const fn explained(self) -> &'static str {
        match self {
            Self::Space => "machine.title",
            Self::Expert => "expert",
            group => group.name(),
        }
    }

    /// Whether it is there: a plugin or the user may have taken it away.
    pub(super) fn there(self, cx: &Cx<'_>) -> bool {
        match self {
            Self::Connection => !cx.snap.offline,
            Self::Updates => cx.has("update"),
            Self::Share => pages::carried(cx) && cx.has("share"),
            Self::Expert => cx.has("expert"),
            _ => true,
        }
    }

    /// The group called `word` by the command line or a plugin's button; what was a page
    /// of its own before is known by its old name.
    pub(super) fn called(word: &str) -> Option<Self> {
        Some(match word {
            "general" => Self::General,
            "connection" | "way" => Self::Connection,
            "name" => Self::Name,
            "space" | "machine" => Self::Space,
            "updates" | "update" => Self::Updates,
            "share" => Self::Share,
            "reset" => Self::Reset,
            "expert" => Self::Expert,
            _ => return None,
        })
    }

    /// What it is set to now, for the list of a narrow window.
    fn now(self, cx: &Cx<'_>) -> String {
        match self {
            Self::General => Lang::all().iter().find(|(l, _)| *l == cx.lang).map_or_else(String::new, |(_, name)| (*name).to_string()),
            Self::Connection => way::now_named(cx),
            Self::Name => cx.snap.names.own.first().map(|id| super::home::short(id)).unwrap_or_default(),
            Self::Updates => update::now(cx),
            Self::Expert => tr(cx.lang, if *cx.expert { "plugins.on" } else { "plugins.off" }).to_string(),
            _ => String::new(),
        }
    }
}

/// How wide the groups are down the left, and the room after them.
const LIST: f32 = 236.0;
const APART: f32 = 36.0;
/// How wide the settings get.
pub(super) const WIDTH: f32 = 1240.0;
/// The least room a group is set in beside the others.
const BESIDE: f32 = 460.0;

/// Where the bar under a group begins and ends, so it stands under what it applies.
pub(super) fn under(ui: &Ui) -> egui::Rangef {
    let whole = ui.max_rect().x_range();
    let side = f32::from(super::side(ui.ctx().content_rect().width()) - tokens::PAGE);
    let first = whole.min + side;
    let from = if listed(ui) { first + LIST + APART } else { first };
    egui::Rangef::new(from, (whole.max - side).min(first + WIDTH))
}

/// Whether the groups stand beside the one that is open.
pub(super) fn listed(ui: &Ui) -> bool {
    let whole = ui.ctx().content_rect().width();
    let menu = if pages::aside(ui.ctx()) { super::chrome::MENU } else { 0.0 };
    whole - menu - 2.0 * f32::from(super::side(whole)) >= LIST + APART + BESIDE
}

/// Where something can be set, for the field that finds it.
struct Place {
    group: Group,
    /// The key of its name, under which its row is lit once it was found.
    key: &'static str,
    /// Whether it is there only in expert mode.
    expert: bool,
}

const fn at(group: Group, key: &'static str) -> Place {
    Place { group, key, expert: false }
}

const fn deep(key: &'static str) -> Place {
    Place { group: Group::Expert, key, expert: true }
}

/// Everything that can be set, in the order it is found in. The other words people have
/// for one are in the catalogue under `find.` and its key.
const PLACES: [Place; 55] = [
    at(Group::General, "home.lang"),
    at(Group::General, "theme"),
    at(Group::General, "way.node"),
    at(Group::General, "button.restart"),
    at(Group::General, "mod.mail"),
    at(Group::General, "letters.set.tell"),
    at(Group::General, "plugins.features"),
    at(Group::Connection, "way.title"),
    at(Group::Connection, "way.direct"),
    at(Group::Connection, "way.tor"),
    at(Group::Connection, "way.vpn"),
    at(Group::Connection, "kill"),
    at(Group::Connection, "way.invite"),
    at(Group::Name, "names.own"),
    at(Group::Name, "backup.title"),
    at(Group::Name, "move.title"),
    at(Group::Name, "files.title"),
    at(Group::Name, "apart.title"),
    at(Group::Name, "tools.rotate"),
    at(Group::Name, "tools.retire"),
    at(Group::Space, "machine.memory"),
    at(Group::Space, "machine.disk"),
    at(Group::Space, "machine.spare"),
    at(Group::Space, "mod.archive"),
    at(Group::Updates, "settings.updates"),
    at(Group::Updates, "update.by_itself"),
    at(Group::Updates, "update.auto"),
    at(Group::Updates, "update.back"),
    at(Group::Updates, "plugins.updates"),
    at(Group::Updates, "plugins.auto"),
    at(Group::Share, "settings.share"),
    at(Group::Reset, "settings.reset"),
    at(Group::Reset, "reset.settings"),
    at(Group::Reset, "reset.all"),
    at(Group::Reset, "reset.app"),
    at(Group::Expert, "expert"),
    deep("stat.title"),
    deep("set.watch"),
    deep("set.neighbours"),
    deep("set.history"),
    deep("set.listen"),
    deep("set.nearby"),
    deep("set.seeds"),
    deep("set.mainline"),
    deep("set.meet"),
    deep("set.contacts"),
    deep("set.direct"),
    deep("set.encrypt"),
    deep("set.only"),
    deep("set.push"),
    deep("set.relay"),
    deep("set.lookups"),
    deep("set.serve"),
    deep("tools.title"),
    deep("section.modules"),
];

/// `text` as it is compared: neither its case nor its spaces tell two words apart.
fn plain(text: &str) -> String {
    text.to_lowercase().split_whitespace().collect()
}

/// Whether `query` is in `words`: Latin letters from where a word begins, since "tor" is
/// also in "restore" and in "history"; the scripts without spaces anywhere.
fn has(words: &str, query: &str) -> bool {
    if !query.is_ascii() {
        return plain(words).contains(query);
    }
    let words = words.to_lowercase();
    words.char_indices().filter(|(i, _)| !words[..*i].ends_with(|c: char| c.is_ascii_alphanumeric())).any(|(i, _)| plain(&words[i..]).starts_with(query))
}

/// How well `key` answers `query` in `lang`, the lowest best: a name that begins with it,
/// then one that has it, then one of its other words that is just that, the earlier the
/// better, then one that has it. English ones are known in every language.
fn answers(lang: Lang, key: &str, query: &str) -> Option<(u8, usize)> {
    let name = tr(lang, key);
    if plain(name).starts_with(query) {
        return Some((0, 0));
    }
    if has(name, query) {
        return Some((1, 0));
    }
    let find = format!("find.{key}");
    [tr(lang, &find), tr(Lang::En, &find), tr(Lang::En, key)]
        .iter()
        .filter(|words| **words != find)
        .flat_map(|words| words.split(',').enumerate())
        .filter(|(_, w)| has(w, query))
        .map(|(i, w)| if plain(w) == query { (2, i) } else { (3, 0) })
        .min()
}

/// What `query` finds.
fn find(lang: Lang, query: &str) -> Vec<&'static Place> {
    let query = plain(query);
    let mut hits: Vec<_> = PLACES.iter().filter_map(|p| answers(lang, p.key, &query).map(|n| (n, p))).collect();
    // What cannot be undone comes after all that can.
    hits.sort_by_key(|h| (h.1.key == "tools.retire", h.0));
    hits.into_iter().map(|h| h.1).collect()
}

fn query_id() -> Id {
    Id::unique("settings-query")
}

fn sought_id() -> Id {
    Id::unique("settings-sought")
}

/// The row that was looked for: its key, the frames it is still scrolled to, and when it
/// was first seen.
#[derive(Clone, Copy, Debug)]
struct Sought {
    key: &'static str,
    frames: u8,
    since: Option<f64>,
}

/// Goes to where `key` is set, in the group `group`, and lights it.
pub(super) fn seek(ui: &Ui, group: Group, key: &'static str) {
    point(ui, key);
    ui.data_mut(|d| d.remove_temp::<String>(query_id()));
    pages::open(ui, Page::Set(group));
}

/// Goes to where `key` is set on the page that is open, and lights it.
pub(super) fn point(ui: &Ui, key: &'static str) {
    ui.data_mut(|d| d.insert_temp(sought_id(), Sought { key, frames: 4, since: None }));
}

/// Goes to what was found: to the switch of expert mode while it is behind that.
fn lead(ui: &Ui, cx: &Cx<'_>, p: &Place) {
    seek(ui, p.group, if p.expert && !*cx.expert { "expert" } else { p.key });
}

/// Goes to one of the node's own values, `key`, where a button says that it is mended. They
/// are drawn in expert mode only, so it comes on: its switch alone would mend nothing.
pub(super) fn value(ui: &Ui, cx: &mut Cx<'_>, key: &'static str) {
    *cx.expert = true;
    seek(ui, Group::Expert, key);
}

/// Draws the row where `key` is set: the field that finds things leads here, and the row
/// is lit for a moment when it did.
pub(super) fn place<R>(ui: &mut Ui, t: &tokens::Tokens, key: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let shown = ui.scope(add);
    light(ui, t, key, shown.response.rect, f32::from(t.look.card_x) - 6.0);
    shown.inner
}

/// The light of [`place`] on what stands in `rect` and is set under `key`, `out` points
/// wider on both sides.
pub(super) fn light(ui: &Ui, t: &tokens::Tokens, key: &str, rect: egui::Rect, out: f32) {
    let Some(mut sought) = ui.data(|d| d.get_temp::<Sought>(sought_id())).filter(|s| s.key == key) else { return };
    let now = ui.input(|i| i.time);
    let since = *sought.since.get_or_insert(now);
    if sought.frames > 0 {
        sought.frames -= 1;
        ui.scroll_to_rect_animation(rect.expand2(vec2(0.0, 24.0)), Some(Align::Center), egui::style::ScrollAnimation::none());
    }
    #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
    let left = (1.0 - (now - since) / 2.4).clamp(0.0, 1.0) as f32;
    if left > 0.0 {
        let out = rect.expand2(vec2(out, 0.0));
        t.look.small.fill(ui.painter(), out, t.seal.gamma_multiply(0.14 * left.min(0.5) * 2.0));
        t.look.small.line(ui.painter(), out, egui::Stroke::new(1.5, t.seal.gamma_multiply(left.min(0.5) * 2.0)), egui::StrokeKind::Inside);
        ui.ctx().request_repaint();
        ui.data_mut(|d| d.insert_temp(sought_id(), sought));
    } else {
        ui.data_mut(|d| d.remove::<Sought>(sought_id()));
    }
}

/// The field that finds a setting, and what is in it.
fn finder(ui: &mut Ui, cx: &Cx<'_>) -> String {
    let mut query = ui.data(|d| d.get_temp::<String>(query_id())).unwrap_or_default();
    let width = ui.available_width();
    let r = widgets::search(ui, &cx.t, Id::unique("settings-search"), &mut query, tr(cx.lang, "settings.find"), width);
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(query_id(), query.clone()));
    }
    // Enter opens the first one found.
    if r.lost_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter))
        && let Some(p) = Some(query.trim()).filter(|q| !q.is_empty()).and_then(|q| found(cx, q).into_iter().next())
    {
        lead(ui, cx, p);
        return String::new();
    }
    query.trim().to_string()
}

/// Whether `p` can be set here now.
fn there(cx: &Cx<'_>, p: &Place) -> bool {
    let offline = cx.snap.offline;
    let row = match p.key {
        "files.title" | "apart.title" => super::files::there(cx) && !offline,
        "way.node" | "button.restart" => !offline,
        "mod.mail" | "letters.set.tell" => cx.has("letters") && !offline,
        "section.modules" => !offline,
        _ => true,
    };
    row && p.group.there(cx)
}

fn found(cx: &Cx<'_>, query: &str) -> Vec<&'static Place> {
    let mut hits = find(cx.lang, query);
    hits.retain(|p| there(cx, p));
    hits
}

/// How many of the settings the manual's search shows.
const LED: usize = 4;

/// Whether `key` is what `query` looks for: its name has it, or one of its other words
/// does (`find.KEY` of the catalogue).
pub(super) fn answered(lang: Lang, key: &str, query: &str) -> bool {
    let query = plain(query);
    !query.is_empty() && answers(lang, key, &query).is_some()
}

/// The settings `query` finds, for the search of the manual: the key of each and its group.
pub(super) fn known(cx: &Cx<'_>, query: &str) -> Vec<(&'static str, Group)> {
    found(cx, &plain(query)).into_iter().filter(|p| !p.expert).take(LED).map(|p| (p.key, p.group)).collect()
}

/// What the field found; a press goes there.
fn hits(ui: &mut Ui, cx: &Cx<'_>, query: &str) {
    let (lang, t) = (cx.lang, cx.t);
    let hits = found(cx, query);
    if hits.is_empty() {
        ui.add_space(12.0);
        widgets::para(ui, &t, &say(lang, "settings.none", &[query]));
        return;
    }
    for p in hits {
        let (name, group) = (tr(lang, p.key), tr(lang, p.group.name()));
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), egui::Sense::click());
        if r.hovered() || r.has_focus() {
            t.look.small.fill(ui.painter(), rect, t.raised);
        }
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(12.0, 7.0))).layout(Layout::top_down(Align::Min)));
        inner.spacing_mut().item_spacing.y = 1.0;
        widgets::line(&mut inner, RichText::new(name).family(crate::ui::fonts::medium()).size(t.look.text).color(t.ink));
        if name != group {
            widgets::line(&mut inner, RichText::new(group).size(t.look.meta).color(t.dim));
        }
        widgets::focus_ring(ui, rect, &r, &t, t.look.small);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}, {group}")));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            lead(ui, cx, p);
        }
    }
}

/// The groups down the left, still while the open one scrolls.
fn list(ui: &mut Ui, cx: &Cx<'_>, now: Group) {
    let t = cx.t;
    let query = finder(ui, cx);
    ui.add_space(10.0);
    if !query.is_empty() {
        hits(ui, cx, &query);
        return;
    }
    for g in GROUPS.into_iter().filter(|g| g.there(cx)) {
        if widgets::way(ui, &t, g.icon(), tr(cx.lang, g.name()), 0, g == now, 42.0).clicked() && g != now {
            pages::open(ui, Page::Set(g));
        }
    }
}

/// What the group `g` holds.
fn group(ui: &mut Ui, cx: &mut Cx<'_>, g: Group) {
    match g {
        Group::General => general::show(ui, cx),
        Group::Connection => way::show(ui, cx),
        Group::Name => name::show(ui, cx),
        Group::Space => machine::show(ui, cx),
        Group::Updates => update::show(ui, cx),
        Group::Share => share::show(ui, cx),
        Group::Reset => reset::show(ui, cx),
        Group::Expert => expert::show(ui, cx),
    }
}

/// The groups of a narrow window, each with what it is set to now.
fn groups(ui: &mut Ui, cx: &Cx<'_>) {
    let t = cx.t;
    ui.add_space(4.0);
    let query = finder(ui, cx);
    ui.add_space(12.0);
    if !query.is_empty() {
        hits(ui, cx, &query);
        return;
    }
    let mut to = None;
    card(ui, &t, |ui| {
        for (i, g) in GROUPS.into_iter().filter(|g| g.there(cx)).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            if Item::new(tr(cx.lang, g.name())).icon(g.icon()).value(&g.now(cx)).open(ui, &t) {
                to = Some(g);
            }
        }
    });
    if let Some(g) = to {
        pages::open(ui, Page::Set(g));
    }
}

/// The settings, or one group of them.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>, page: Page) {
    let t = cx.t;
    let open = if let Page::Set(g) = page { Some(g) } else { None };
    if !listed(ui) {
        match open {
            Some(g) => {
                manual::under(ui, cx, g.explained());
                group(ui, cx, g);
            }
            None => groups(ui, cx),
        }
        return;
    }
    let now = open.unwrap_or_default();
    let all = ui.available_rect_before_wrap();
    let clip = ui.clip_rect();
    // As tall as it was last time, to tell whether it can stand still in the window.
    let tall_id = Id::unique("settings-list-tall");
    let tall = ui.data(|d| d.get_temp::<f32>(tall_id)).unwrap_or(420.0);
    let top = if tall + 24.0 <= clip.height() { all.top().max(clip.top() + 8.0) } else { all.top() };
    let place = Rect::from_min_size(pos2(all.left(), top), vec2(LIST, clip.height().max(tall)));
    let mut side = ui.new_child(UiBuilder::new().id_salt("settings-list").max_rect(place).layout(Layout::top_down(Align::Min)));
    side.spacing_mut().item_spacing.y = 0.0;
    list(&mut side, cx, now);
    let tall = side.min_rect().height();
    ui.data_mut(|d| d.insert_temp(tall_id, tall));
    let right = Rect::from_min_max(pos2(all.left() + LIST + APART, all.top()), all.max);
    let mut main = ui.new_child(UiBuilder::new().id_salt(("settings-group", now)).max_rect(right).layout(Layout::top_down(Align::Min)));
    main.spacing_mut().item_spacing = vec2(tokens::GAP, 0.0);
    if t.look.heads != Heads::Card && now == Group::Connection {
        super::heads::show(&mut main, cx, Page::Set(now), now.name());
        main.add_space(tokens::GAP);
    } else {
        main.add_space(3.0);
        let title = RichText::new(tr(cx.lang, now.name())).family(strong()).size(22.0).color(t.ink);
        widgets::row(&mut main, 36.0, |ui| super::named(ui, cx, now.explained(), title), |_| ());
        manual::under(&mut main, cx, now.explained());
    }
    group(&mut main, cx, now);
    let bottom = main.min_rect().bottom().max(all.top() + tall);
    ui.allocate_rect(Rect::from_min_max(all.min, pos2(all.right(), bottom)), egui::Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(lang: Lang, words: &str) -> Option<(Group, &'static str)> {
        find(lang, words).first().map(|p| (p.group, p.key))
    }

    #[test]
    fn a_thing_is_found_by_the_words_people_have_for_it() {
        for (words, group, key) in [
            ("메모리", Group::Space, "machine.memory"),
            ("Tor", Group::Connection, "way.tor"),
            ("토르", Group::Connection, "way.tor"),
            ("언어", Group::General, "home.lang"),
            ("language", Group::General, "home.lang"),
            ("다크 모드", Group::General, "theme"),
            ("킬 스위치", Group::Connection, "kill"),
            ("백업", Group::Name, "backup.title"),
            ("버전", Group::Updates, "settings.updates"),
            ("알림", Group::General, "letters.set.tell"),
            ("서명", Group::Name, "files.title"),
            ("오프라인", Group::Name, "apart.title"),
            ("공장 초기화", Group::Reset, "reset.all"),
            ("플러그인 업데이트", Group::Updates, "plugins.updates"),
        ] {
            assert!(find(Lang::Ko, words).iter().any(|p| (p.group, p.key) == (group, key)), "{words}: {:?}", first(Lang::Ko, words));
        }
        assert!(find(Lang::Ko, "지우기").iter().any(|p| p.group == Group::Reset));
        assert!(find(Lang::En, "delete").iter().any(|p| p.group == Group::Reset));
        assert!(find(Lang::Ko, "피어").iter().any(|p| p.key == "set.neighbours"));
        assert_eq!(first(Lang::Ko, "지우기"), Some((Group::Reset, "settings.reset")), "the first one found is what Enter opens");
        assert_eq!(first(Lang::Ko, "Tor"), Some((Group::Connection, "way.tor")));
        assert!(find(Lang::Ko, "Tor").iter().all(|p| p.group == Group::Connection), "a word is not found inside another");
        assert_eq!(find(Lang::Ko, "삭제").last().map(|p| p.key), Some("tools.retire"));
        assert!(find(Lang::Ko, "ㅋㅋㅋ").is_empty());
    }

    #[test]
    fn every_place_has_its_name_in_the_catalogue() {
        for p in &PLACES {
            assert_ne!(tr(Lang::En, p.key), p.key);
            assert_ne!(tr(Lang::Ko, p.key), p.key);
        }
    }
}
