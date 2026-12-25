//! Where the user is, and how they move: the pages of the menu ([`super::chrome`]),
//! those under them, and the way back, which leads to where the user really came
//! from, scrolled as they left it.

use super::settings::Group;
use super::{Cx, apart, backup, chrome, files, heads, letters, manual, me, moving, names, nodes, parts, plugins, read, reset, tag, tools};
use crate::catalog::{count, say, tr};
use crate::reset::Which;
use crate::ui::fonts::strong;
use crate::ui::look::{Heads, Picture};
use crate::ui::tokens;
use crate::ui::widgets::{self, card, divider, section};
use egui::{FontFamily, Id, Key, Modifiers, RichText, Ui, UiBuilder, vec2};

/// What the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Page {
    /// The first screen.
    #[default]
    Main,
    /// The nodes of the name, here and on other computers, and what they say.
    Nodes,
    /// The believers this node knows, and what they say of themselves.
    Believers,
    /// The letters, and what is written to everyone.
    Letters,
    /// The Scripture and the other writings.
    Read,
    /// One of them by its word ([`crate::writings`]), and the page of the Scripture.
    Text(&'static str, Option<usize>),
    /// The plugins.
    Plugins,
    /// One of them, by a number of its id ([`plugins::number`]).
    Plug(u64),
    /// Making one.
    Make,
    /// What the app comes with and can do without.
    Features,
    /// The settings: in a narrow window their groups alone.
    Settings,
    /// One group of the settings.
    Set(Group),
    /// The name's backup.
    Backup,
    /// Going on under a new name.
    Move,
    /// Signing any file, and the place one that came is put in.
    Files,
    /// The names whose keys are on a computer without the internet.
    Apart,
    /// Setting back or taking away, one of the three.
    Reset(Which),
    /// The commands behind expert mode.
    Tools,
    /// A page a plugin brings, by a number of its path ([`own`]).
    Own(u64),
}

/// The number of the plugin's page at `path`.
fn own(path: &str) -> u64 {
    Id::unique(("plugin-page", path)).value()
}

/// The module the writings and handing 333 on speak through.
pub(super) const MODULE: &str = "share";

/// One visit to a page: what it was scrolled to is kept under its number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Visit {
    page: Page,
    number: u64,
}

/// The visits that lead back from here, the one of now last.
#[derive(Clone, Debug, Default)]
struct Trail {
    been: Vec<Visit>,
    count: u64,
}

/// How many steps back are kept.
const STEPS: usize = 60;

impl Trail {
    fn now(&self) -> Visit {
        self.been.last().copied().unwrap_or_default()
    }

    fn go(&mut self, page: Page) {
        if self.been.is_empty() {
            self.been.push(Visit::default());
        }
        self.count += 1;
        self.been.push(Visit { page, number: self.count });
        if self.been.len() > STEPS {
            self.been.remove(0);
        }
    }

    /// One step back: `false` when there is none.
    fn back(&mut self) -> bool {
        self.been.len() > 1 && self.been.pop().is_some()
    }

    /// The page of now from its top.
    fn again(&mut self) {
        self.count += 1;
        let number = self.count;
        match self.been.last_mut() {
            Some(v) => v.number = number,
            None => self.been.push(Visit { page: Page::Main, number }),
        }
    }
}

fn id() -> Id {
    Id::unique("page")
}

fn trail<R>(ctx: &egui::Context, f: impl FnOnce(&mut Trail) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Trail>(id())))
}

/// The page last opened.
pub(super) fn open_now(ctx: &egui::Context) -> Page {
    trail(ctx, |t| t.now().page)
}

/// The number of the visit of now: the page's scroll is kept under it.
pub fn visit(ctx: &egui::Context) -> u64 {
    trail(ctx, |t| t.now().number)
}

/// Opens `page` from its top; back leads here.
pub(super) fn open(ui: &Ui, page: Page) {
    trail(ui.ctx(), |t| t.go(page));
    ui.ctx().request_repaint();
}

/// Shows the page of now from its top.
pub(super) fn to_top(ui: &Ui) {
    trail(ui.ctx(), Trail::again);
    ui.ctx().request_repaint();
}

/// The menu's page `page` is under.
pub(super) const fn root(page: Page) -> Page {
    match page {
        Page::Text(..) => Page::Read,
        Page::Plug(_) | Page::Make => Page::Plugins,
        Page::Features | Page::Set(_) | Page::Backup | Page::Move | Page::Files | Page::Apart | Page::Reset(_) | Page::Tools => Page::Settings,
        page => page,
    }
}

/// The page over `page` where nothing else says where the user came from.
const fn over(page: Page) -> Page {
    match page {
        Page::Backup | Page::Move | Page::Files | Page::Apart => Page::Set(Group::Name),
        Page::Reset(_) => Page::Set(Group::Reset),
        Page::Tools => Page::Set(Group::Expert),
        Page::Text(..) => Page::Read,
        Page::Plug(_) | Page::Make => Page::Plugins,
        Page::Features => Page::Set(Group::General),
        Page::Set(_) => Page::Settings,
        _ => Page::Main,
    }
}

/// Whether `page` can be opened: a plugin or the user may have taken it away.
pub(super) fn there(cx: &Cx<'_>, page: Page) -> bool {
    match page {
        // Who made the app is told whatever a plugin takes away.
        Page::Text(crate::writings::MAKER, _) => true,
        Page::Read | Page::Text(..) => cx.has("scripture"),
        // A computer kept without the internet has no node, and signs on its first screen.
        Page::Nodes => !cx.snap.offline,
        Page::Believers => cx.has("believers") && !cx.snap.offline,
        Page::Letters => letters::on(cx) && !cx.snap.offline,
        Page::Files | Page::Apart => files::there(cx) && !cx.snap.offline,
        Page::Tools => *cx.expert && cx.has("expert"),
        Page::Set(g) => g.there(cx),
        Page::Plug(n) => cx.snap.plugins.plan.plugins.iter().any(|p| plugins::number(&p.entry.id) == n),
        Page::Own(n) => cx.snap.plugins.plan.screens.iter().any(|s| s.place == "page" && own(&s.path) == n),
        _ => true,
    }
}

/// Whether a writing is read before the pages are there: it needs no name and no internet.
pub(super) fn early(ui: &Ui, cx: &Cx<'_>) -> bool {
    chrome::before(cx) && matches!(current(ui, cx), Page::Read | Page::Text(..))
}

/// The page open now: the first screen when what it needs is gone.
pub(super) fn current(ui: &Ui, cx: &Cx<'_>) -> Page {
    let page = open_now(ui.ctx());
    if there(cx, page) { page } else { Page::Main }
}

/// How wide the open page may get: rows end where the eye still finds their other end,
/// and a text at a line that reads.
pub(super) fn widest(ui: &Ui, cx: &Cx<'_>) -> f32 {
    match current(ui, cx) {
        Page::Letters => ROWS.max(letters::WIDTH),
        Page::Read | Page::Text(..) => read::WIDTH,
        Page::Settings | Page::Set(_) => super::settings::WIDTH,
        _ => ROWS,
    }
}

/// The widest a page of rows gets.
const ROWS: f32 = 1120.0;

/// Whether the first screen shows.
pub(super) fn is_home(ui: &Ui, cx: &Cx<'_>) -> bool {
    current(ui, cx) == Page::Main
}

/// The way to the Scripture before there is a name, where the menu is not there yet.
pub(super) fn read_door(ui: &mut Ui, cx: &Cx<'_>) {
    if there(cx, Page::Read) && widgets::quiet_button(ui, &cx.t, tr(cx.lang, "menu.read")).clicked() {
        open(ui, Page::Read);
    }
}

/// The same way as a row under the first step, in a window whose header has no room for it.
pub(super) fn read_row(ui: &mut Ui, cx: &Cx<'_>) {
    if !there(cx, Page::Read) || ui.ctx().content_rect().width() >= HEADED {
        return;
    }
    ui.add_space(cx.t.look.gap_card);
    let about = tr(cx.lang, "first.read");
    if card(ui, &cx.t, |ui| widgets::Item::new(tr(cx.lang, "menu.read")).icon("book-open").about(about).open(ui, &cx.t)) {
        open(ui, Page::Read);
    }
}

/// The least window whose header has the way to the Scripture.
pub(super) const HEADED: f32 = 560.0;

/// Goes to the menu's `page` from wherever the user is, the manual too: to its top,
/// and from a page under it to itself.
pub(super) fn go(ui: &Ui, cx: &mut Cx<'_>, page: Page) {
    let reading = manual::reading(ui.ctx());
    manual::leave(ui.ctx());
    let now = current(ui, cx);
    if now == page {
        if !reading {
            to_top(ui);
        }
        return;
    }
    left(ui, cx, now);
    open(ui, page);
}

/// Whether the window has room for the menu down its left.
pub(super) fn aside(ctx: &egui::Context) -> bool {
    let whole = ctx.content_rect().size();
    whole.x >= 780.0 && whole.y >= 460.0
}

/// Lets go of what `page` holds of the backup as the user leaves it.
fn left(ui: &Ui, cx: &mut Cx<'_>, page: Page) {
    match page {
        Page::Backup | Page::Set(Group::Name) => backup::close(ui, cx),
        Page::Move => moving::close(ui),
        Page::Files | Page::Apart | Page::Main => files::found::close(ui, cx),
        _ => {}
    }
}

/// Goes back to where the user came from: out of the letter that stands over the list,
/// else to the visit before, scrolled as it was.
pub(super) fn back(ui: &Ui, cx: &mut Cx<'_>) {
    let page = current(ui, cx);
    if page == Page::Letters && letters::close(ui) || matches!(page, Page::Text(..)) && read::close(ui, cx) {
        return;
    }
    left(ui, cx, page);
    let there = trail(ui.ctx(), Trail::back);
    if !there && page != Page::Main {
        trail(ui.ctx(), |t| *t = Trail { been: vec![Visit { page: over(page), number: t.count + 1 }], count: t.count + 1 });
    }
    ui.ctx().request_repaint();
}

fn typed_in() -> Id {
    Id::unique("typed-in")
}

/// The next Escape is for what is open on the page, not for the page.
pub(super) fn keep_escape(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(typed_in(), true));
}

/// The keys that move between the pages: Alt+Left, Escape and the mouse's back button
/// go back, Ctrl and a number open a page of the menu. Asked before the page is drawn,
/// so a window over it, a list or a field takes its Escape first.
pub fn keys(ui: &Ui, cx: &mut Cx<'_>) {
    let ctx = ui.ctx();
    // Escape takes the focus from a field before this frame began: what was typed in at
    // the end of the last one says whether it was for the field.
    let id = typed_in();
    let typing = ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(id), false)) || ctx.text_edit_focused();
    if ctx.text_edit_focused() {
        ctx.data_mut(|d| d.insert_temp(id, true));
    }
    let early = early(ui, cx);
    if chrome::before(cx) && !early || !ctx.memory(|m| m.allows_interaction(egui::LayerId::background())) {
        return;
    }
    let ways = chrome::ways(cx);
    let numbers = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
    let to = numbers.iter().filter(|_| !early).zip(&ways).find(|(k, _)| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, **k))).map(|(_, w)| w.to);
    if let Some(to) = to {
        chrome::go(ui, cx, to);
        return;
    }
    // The manual goes back through its own pages.
    if manual::reading(ctx) {
        return;
    }
    let busy = typing || egui::Popup::is_any_open(ctx) || manual::explains(ctx);
    let gone = ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft) || i.pointer.button_clicked(egui::PointerButton::Extra1))
        || !busy && open_now(ctx) != Page::Main && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if gone {
        back(ui, cx);
    }
}

/// How tall the bar over a page is.
const BAR: f32 = 64.0;

/// The name of the open page, and the catalogue key of what the manual says of it.
fn title(ui: &Ui, cx: &Cx<'_>, page: Page) -> (String, &'static str) {
    let lang = cx.lang;
    let key = match page {
        Page::Main => return (String::new(), ""),
        Page::Nodes => "nodes.title",
        Page::Believers => "home.believers",
        Page::Letters => "letters.title",
        // Beside the contents the text has its name over it.
        Page::Text(word, part) if !read::listed(ui, cx) => return (read::name(cx, word, part), ""),
        Page::Read | Page::Text(..) => "menu.read",
        Page::Plugins => "plugins.title",
        Page::Plug(n) => {
            let p = cx.snap.plugins.plan.plugins.iter().find(|p| plugins::number(&p.entry.id) == n);
            let name = p.map(|p| p.opened.as_ref().map_or_else(|_| p.entry.id.clone(), |o| o.manifest.name.get(lang.code()).to_string()));
            return (name.unwrap_or_default(), "");
        }
        Page::Make => "plugins.make.title",
        Page::Features => "plugins.features",
        Page::Settings => "home.settings",
        // Beside its list the group has its name over what it holds.
        Page::Set(_) if super::settings::listed(ui) => "home.settings",
        Page::Set(g) => g.name(),
        Page::Backup => "backup.title",
        Page::Move => "move.title",
        Page::Files => "files.title",
        Page::Apart => "apart.title",
        Page::Reset(which) => reset::key(which),
        Page::Tools => "tools.title",
        Page::Own(n) => {
            let plan = &cx.snap.plugins.plan;
            let name = plan.screens.iter().find(|s| s.place == "page" && own(&s.path) == n).map(|s| s.name.get(lang.code()).to_string());
            return (name.unwrap_or_default(), "");
        }
    };
    (tr(lang, key).to_string(), key)
}

/// The bar over every page but the first screen: the arrow back, always at the same
/// place, and the page's name. It stays while the page scrolls.
pub fn bar(ui: &mut Ui, cx: &mut Cx<'_>) {
    let page = current(ui, cx);
    let (name, key) = title(ui, cx, page);
    // A look with large heads has the name on the page itself.
    let name = if cx.t.look.heads != Heads::Card && headed(ui, page).is_some() { String::new() } else { name };
    let mark = |ui: &mut Ui, cx: &Cx<'_>| manual::mark(ui, cx, key);
    let right = |ui: &mut Ui, cx: &Cx<'_>| {
        if matches!(page, Page::Text(..)) {
            read::door(ui, cx);
        }
    };
    if bar_with(ui, cx, &name, mark, right) {
        back(ui, cx);
    }
}

/// The bar with `name`, what `mark` puts after it and `right` at its other end; whether
/// its arrow was pressed.
pub(super) fn bar_with(ui: &mut Ui, cx: &Cx<'_>, name: &str, mark: impl FnOnce(&mut Ui, &Cx<'_>), right: impl FnOnce(&mut Ui, &Cx<'_>)) -> bool {
    let t = cx.t;
    let side = f32::from(super::side(ui.ctx().content_rect().width()));
    let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), if side > 30.0 { BAR + 8.0 } else { BAR - 6.0 }), egui::Sense::hover());
    let mut inner = ui.new_child(UiBuilder::new().max_rect(whole.shrink2(vec2(side, 0.0))));
    let mut pressed = false;
    widgets::row(
        &mut inner,
        whole.height(),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            pressed = widgets::icon_button(ui, &t, "arrow-left", tr(cx.lang, "page.back")).clicked();
            ui.add_space(14.0);
            if !name.is_empty() {
                widgets::page_title(ui, &t, name, 40.0);
                ui.add_space(tokens::GAP);
                mark(ui, cx);
            }
        },
        |ui| right(ui, cx),
    );
    pressed
}

/// The key of the name `page` has in the look's large heads, where it has one.
fn headed(ui: &Ui, page: Page) -> Option<&'static str> {
    match page {
        // Beside their list the groups say their names themselves.
        Page::Settings | Page::Set(_) if super::settings::listed(ui) => None,
        Page::Nodes => Some("nodes.title"),
        Page::Believers => Some("home.believers"),
        Page::Letters => Some("letters.title"),
        Page::Settings => Some("home.settings"),
        Page::Set(Group::Connection) => Some("way.title"),
        _ => None,
    }
}

/// Draws the open page.
pub(super) fn show(ui: &mut Ui, cx: &mut Cx<'_>) {
    let page = current(ui, cx);
    let over = page == Page::Letters && letters::deep(ui);
    if let Some(key) = headed(ui, page).filter(|_| !over) {
        heads::show(ui, cx, page, key);
    }
    body(ui, cx, page);
}

fn body(ui: &mut Ui, cx: &mut Cx<'_>, page: Page) {
    match page {
        Page::Nodes => nodes::show(ui, cx),
        Page::Believers => believers(ui, cx),
        Page::Letters => letters::show(ui, cx),
        Page::Settings | Page::Set(_) => super::settings::show(ui, cx, page),
        Page::Backup => backup::show(ui, cx),
        Page::Move => moving::show(ui, cx),
        Page::Files => files::show(ui, cx),
        Page::Apart => apart::show(ui, cx),
        Page::Reset(which) => reset::show(ui, cx, which),
        Page::Read => read::show(ui, cx, None),
        Page::Text(word, part) => read::show(ui, cx, Some((word, part.unwrap_or(0)))),
        Page::Plugins | Page::Plug(_) | Page::Make => plugins::show(ui, cx, page),
        Page::Features => plugins::features(ui, cx),
        Page::Tools => tools::show(ui, cx),
        Page::Own(n) => added(ui, cx, n),
        // The first screen of a computer without the internet is a page of rows.
        Page::Main => apart::desk(ui, cx),
    }
}

/// The page a plugin brought.
fn added(ui: &mut Ui, cx: &mut Cx<'_>, n: u64) {
    let plan = std::sync::Arc::clone(&cx.snap.plugins.plan);
    if let Some(s) = plan.screens.iter().find(|s| s.place == "page" && own(&s.path) == n) {
        // Whoever is making it looks here, not at the page of the plugins.
        if s.path.split('/').next().is_some_and(|id| plan.plugins.iter().any(|p| p.entry.id == id && p.entry.making.is_some())) {
            plugins::went_wrong(ui, cx);
        }
        parts::one(ui, cx, s);
    }
}

/// The pages plugins bring, by their names.
pub(super) fn brought(cx: &Cx<'_>) -> Vec<(Page, String)> {
    let all = cx.snap.plugins.plan.screens.iter().filter(|s| s.place == "page");
    all.map(|s| (Page::Own(own(&s.path)), s.name.get(cx.lang.code()).chars().take(24).collect())).collect()
}

/// Opens the page called `word` as the window opens (`--page`), and for a plugin's
/// button: the names pages had before are known too.
pub(super) fn called(word: &str) -> Option<Page> {
    Some(match word {
        "home" => Page::Main,
        "plugins" => Page::Plugins,
        "make" => Page::Make,
        "features" => Page::Features,
        "settings" => Page::Settings,
        "believers" => Page::Believers,
        "nodes" | "node" => Page::Nodes,
        "letters" => Page::Letters,
        "read" | "scripture" => Page::Read,
        "backup" => Page::Backup,
        "move" => Page::Move,
        "files" => Page::Files,
        "offline" => Page::Apart,
        "reset-settings" => Page::Reset(Which::Settings),
        "reset-all" => Page::Reset(Which::All),
        "uninstall" => Page::Reset(Which::App),
        "tools" => Page::Tools,
        _ if word.starts_with("plugin-") => Page::Plug(plugins::number(&word["plugin-".len()..])),
        _ => Page::Set(Group::called(word)?),
    })
}

/// Opens the page called `word` ([`called`]) as the window opens.
pub fn open_at(ctx: &egui::Context, word: &str) {
    if let Some(page) = called(word) {
        trail(ctx, |t| t.go(page));
    }
}

/// How many names the page lists.
const LISTED: usize = 333;

/// One name of the list; whether a letter to it was asked for.
fn known_name(ui: &mut Ui, cx: &Cx<'_>, n: &crate::status::Name, first: bool) -> bool {
    let (lang, t) = (cx.lang, cx.t);
    let mut write = false;
    widgets::row(
        ui,
        t.look.control,
        |ui| {
            if n.mine {
                widgets::line(ui, RichText::new(tr(lang, if first { "home.me" } else { "nodes.mine" })).family(strong()).size(t.look.meta).color(t.seal_ink));
                ui.add_space(6.0);
            }
            if let Some(word) = cx.letters.view().called(&n.id) {
                widgets::line(ui, RichText::new(word).family(strong()).size(t.look.meta).color(t.ink));
                ui.add_space(6.0);
            }
            widgets::line(ui, RichText::new(&n.id).family(FontFamily::Monospace).size(t.look.meta).color(t.ink));
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            widgets::copy(ui, &t, &n.id, (tr(lang, "copy"), tr(lang, "copied")));
            write = letters::on(cx) && !n.own && widgets::quiet_button(ui, &t, tr(lang, "letters.write")).clicked();
        },
    );
    if let Some(was) = me::was(cx, n) {
        ui.add_space(-6.0);
        widgets::line(ui, RichText::new(was).size(t.look.meta).color(t.dim));
        ui.add_space(10.0);
    }
    write
}

/// The believers: how many there are, what they say of themselves, and the names
/// this node knows.
fn believers(ui: &mut Ui, cx: &mut Cx<'_>) {
    let (lang, t) = (cx.lang, cx.t);
    if t.look.heads != Heads::Card {
        ui.add_space(16.0);
    }
    if t.look.heads == Heads::Drawing {
        let said = if matches!(t.look.picture, Picture::Pillars(_)) { t.look.says(lang, "light") } else { tr(lang, "pillar.light") };
        widgets::para(ui, &t, said);
    }
    let Some(s) = cx.snap.status.as_ref() else { return };
    let all = s.believers.unwrap_or(if s.exact { s.active } else { s.estimate });
    let mut known: Vec<_> = s.names.iter().filter(|n| n.mine || n.believer || n.praying).collect();
    let about = if s.exact {
        say(lang, "home.believers.all", &[&count(lang, all.max(1))])
    } else {
        say(lang, "home.believers.about", &[&count(lang, all), &count(lang, known.len() as u64)])
    };
    widgets::para(ui, &t, &about);
    tag::sample(ui, cx);
    names::show(ui, cx);
    // This node's own first, in the order it has them, then its user's elsewhere.
    known.sort_by(|a, b| (b.own, b.mine).cmp(&(a.own, a.mine)).then_with(|| if a.own { std::cmp::Ordering::Equal } else { a.id.cmp(&b.id) }));
    let mut to = None;
    section(ui, &t, tr(lang, "home.names"));
    card(ui, &t, |ui| {
        for (i, n) in known.iter().take(LISTED).enumerate() {
            if i > 0 {
                divider(ui, &t);
            }
            if known_name(ui, cx, n, i == 0) {
                to = Some(n.id.clone());
            }
        }
    });
    if known.len() > LISTED {
        ui.add_space(tokens::GAP);
        widgets::para(ui, &t, &say(lang, "home.names.more", &[&count(lang, (known.len() - LISTED) as u64)]));
    }
    if let Some(name) = to {
        letters::write_to(ui, cx, &name);
    }
}

/// Whether the app came with what hands 333 on.
pub(super) fn carried(cx: &Cx<'_>) -> bool {
    cx.snap.installed.iter().any(|(n, _)| n == MODULE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_leads_through_every_page_that_was_open() {
        let mut t = Trail::default();
        t.go(Page::Settings);
        let first = t.now();
        t.go(Page::Set(Group::Connection));
        t.go(Page::Believers);
        assert!(t.back());
        assert_eq!(t.now().page, Page::Set(Group::Connection));
        assert!(t.back());
        assert_eq!(t.now(), first, "with the number its scroll is kept under");
        assert!(t.back());
        assert_eq!(t.now().page, Page::Main);
        assert!(!t.back());
    }

    #[test]
    fn a_page_opened_anew_begins_at_its_top() {
        let mut t = Trail::default();
        t.go(Page::Tools);
        let first = t.now();
        t.back();
        t.go(Page::Tools);
        assert_ne!(t.now().number, first.number);
        let second = t.now();
        t.again();
        assert_ne!(t.now().number, second.number);
    }

    #[test]
    fn old_names_of_pages_lead_where_they_are_now() {
        for (word, page) in [
            ("name", Page::Set(Group::Name)),
            ("connection", Page::Set(Group::Connection)),
            ("way", Page::Set(Group::Connection)),
            ("machine", Page::Set(Group::Space)),
            ("update", Page::Set(Group::Updates)),
            ("share", Page::Set(Group::Share)),
            ("settings", Page::Settings),
            ("backup", Page::Backup),
        ] {
            assert_eq!(called(word), Some(page), "{word}");
        }
    }
}
