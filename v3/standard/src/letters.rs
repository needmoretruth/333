//! What the letters' module holds, for the window: letters, posts and names, read
//! from the module's own local API (`v3/spec/messages.md`, 10) on threads of its own and
//! kept in memory only. Nothing of it goes into what the node says or into a file.

use n333_modkit::Registry;
use n333_modkit::os;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The module, by its name.
pub const MODULE: &str = "mail";

/// How long an answer is waited for; a post earns its work first.
const WAIT: Duration = Duration::from_secs(90);

/// How often what no event tells of is read again: the counters, who can be written to.
const AGAIN: Duration = Duration::from_secs(5);

/// The most of one letter the window keeps: the rest of a longer one is in the file
/// it is saved to.
const KEPT: usize = 24_000;

/// How a letter stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Its reader's keys are not here: they never had letters on, or are not heard of yet.
    Waiting,
    /// It is being locked and handed over.
    Sending,
    /// So many other computers hold it.
    Carried(u32),
    /// Its reader has it.
    Arrived,
    /// It was sent again and again for half a year.
    GaveUp,
    /// Not read yet.
    Unread,
    /// Read.
    Read,
    /// It is not known yet whether its name wrote it.
    Unchecked,
}

impl State {
    fn of(word: &str) -> Self {
        match word {
            "waiting" => Self::Waiting,
            "sending" => Self::Sending,
            "arrived" => Self::Arrived,
            "gave-up" => Self::GaveUp,
            "unread" | "new" => Self::Unread,
            "unchecked" => Self::Unchecked,
            w => w.strip_prefix("carried:").map_or(Self::Read, |n| Self::Carried(n.parse().unwrap_or(1))),
        }
    }
}

/// What is in a letter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inside {
    /// Words; whether there are more than the window keeps.
    Words(String, bool),
    /// A file: its name and size.
    File(String, u64),
}

/// A letter of the box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    /// The box's number; later letters have larger ones.
    pub n: u64,
    /// Its own number, in hex.
    pub id: String,
    /// Whether it was written here.
    pub out: bool,
    /// The other name.
    pub name: String,
    /// Whether that name was a believer when the module last said.
    pub believer: bool,
    /// How it stands.
    pub state: State,
    /// When it was written, by its writer's clock.
    pub at: u64,
    /// What is in it.
    pub inside: Inside,
}

/// A post.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Post {
    /// The module's number of it.
    pub n: u64,
    /// Who wrote it.
    pub name: String,
    /// Whether that name was a believer when the module last said.
    pub believer: bool,
    /// When it was written, by its writer's clock.
    pub at: u64,
    /// Its words.
    pub text: String,
}

/// What the user decided of a name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    /// Its letters are taken.
    pub accepted: bool,
    /// Its letters are not shown.
    pub blocked: bool,
    /// What the user calls it.
    pub word: Option<String>,
}

/// The letters with one name, the first written first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Talk {
    /// The name.
    pub name: String,
    /// The letters.
    pub letters: Vec<Arc<Letter>>,
    /// How many are not read.
    pub unread: usize,
    /// Whether nobody said yes to that name yet.
    pub stranger: bool,
}

/// What the module says of itself: its counters and choices by their words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Figures(HashMap<String, String>);

impl Figures {
    /// The first number after `key`.
    #[must_use]
    pub fn number(&self, key: &str) -> u64 {
        self.word(key).split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0)
    }

    /// What stands after `key`.
    #[must_use]
    pub fn word(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }

    /// The bytes on disk of all it holds.
    #[must_use]
    pub fn held(&self) -> u64 {
        ["letters", "posts", "cards"].iter().filter_map(|k| self.word(k).split(' ').nth(1)?.parse::<u64>().ok()).sum()
    }
}

/// All of it, as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// Whether the module answers now; what is here is what it said last.
    pub on: bool,
    /// The letters by name, the latest first. Not those of names that are blocked.
    pub talks: Vec<Talk>,
    /// The posts, the newest first.
    pub posts: Vec<Arc<Post>>,
    /// What the user decided of names.
    pub names: HashMap<String, Named>,
    /// The name each name that moved goes by next.
    pub moved: HashMap<String, String>,
    /// The names that can be written to now: their keys are here.
    pub readers: HashSet<String>,
    /// The module's own figures.
    pub figures: Figures,
}

impl View {
    /// The name `name` goes by now.
    #[must_use]
    pub fn now<'a>(&'a self, name: &'a str) -> &'a str {
        now(&self.moved, name)
    }

    /// The names `name` had before, in no order.
    pub fn was<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.moved.keys().map(String::as_str).filter(move |old| self.now(old) == name)
    }

    /// The letters with `name`, whatever names it had.
    #[must_use]
    pub fn talk(&self, name: &str) -> Option<&Talk> {
        let name = self.now(name);
        self.talks.iter().find(|t| t.name == name)
    }

    /// Letters not read yet: of names the user knows, and of others.
    #[must_use]
    pub fn unread(&self) -> (usize, usize) {
        let of = |stranger: bool| self.talks.iter().filter(|t| t.stranger == stranger).map(|t| t.unread).sum();
        (of(false), of(true))
    }

    /// What the user calls `name`.
    #[must_use]
    pub fn called(&self, name: &str) -> Option<&str> {
        self.names.get(self.now(name))?.word.as_deref()
    }

    /// Whether `name` is blocked.
    #[must_use]
    pub fn blocked(&self, name: &str) -> bool {
        self.names.get(self.now(name)).is_some_and(|n| n.blocked)
    }

    /// Whether this node can write yet: its own card is out.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.on && self.figures.word("ready") == "1"
    }

    /// Whether letters are on and no other computer that carries them is connected:
    /// nothing goes out or comes in, whatever the other person does.
    #[must_use]
    pub fn alone(&self) -> bool {
        self.on && self.figures.word("links") == "0"
    }
}

/// The name `name` goes by now, after its moves.
fn now<'a>(moved: &'a HashMap<String, String>, name: &'a str) -> &'a str {
    let mut at = name;
    for _ in 0..=moved.len() {
        let Some(next) = moved.get(at) else { break };
        at = next;
    }
    at
}

/// The text a line of the API spells.
fn unline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match (c, c == '\\') {
            (_, true) => match it.next() {
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            },
            (c, false) => out.push(c),
        }
    }
    out
}

/// `text` as one line of a request.
fn one_line(text: &str) -> String {
    text.replace('\\', "\\\\").replace("\r\n", "\n").replace(['\n', '\r'], "\\n")
}

/// Of a kind only another program reads, nothing.
fn letter(line: &str) -> Option<Letter> {
    let w: Vec<&str> = line.splitn(10, ' ').collect();
    let ["letter", n, id, way, name, word, state, at, kind, said] = w[..] else { return None };
    let inside = match kind {
        "text" => {
            let mut words = unline(said);
            let cut = words.char_indices().nth(KEPT).map(|(i, _)| i);
            if let Some(i) = cut {
                words.truncate(i);
            }
            Inside::Words(words, cut.is_some())
        }
        "file" => {
            let (bytes, name) = said.split_once(' ')?;
            Inside::File(unline(name), bytes.parse().ok()?)
        }
        _ => return None,
    };
    Some(Letter {
        n: n.parse().ok()?,
        id: id.into(),
        out: way == "out",
        name: name.into(),
        believer: word == "believer",
        state: State::of(state),
        at: at.parse().ok()?,
        inside,
    })
}

fn post(line: &str) -> Option<Post> {
    let w: Vec<&str> = line.splitn(8, ' ').collect();
    let ["post", n, _, name, word, at, "text", said] = w[..] else { return None };
    Some(Post { n: n.parse().ok()?, name: name.into(), believer: word == "believer", at: at.parse().ok()?, text: unline(said) })
}

fn named(line: &str) -> Option<(String, Named)> {
    let w: Vec<&str> = line.splitn(4, ' ').collect();
    let ["name", name, known, word] = w[..] else { return None };
    Some((name.into(), Named { accepted: known == "accepted", blocked: known == "blocked", word: (word != "-").then(|| word.into()) }))
}

/// What was read so far.
#[derive(Default)]
struct Read {
    on: bool,
    letters: BTreeMap<u64, Arc<Letter>>,
    posts: BTreeMap<u64, Arc<Post>>,
    names: HashMap<String, Named>,
    moved: HashMap<String, String>,
    readers: HashSet<String>,
    figures: Figures,
}

impl Read {
    /// All of it from the module at `path`.
    fn all(&mut self, path: &Path) {
        let ask = |what: &str| os::request(path, what, WAIT);
        let (Some(letters), Some(posts)) = (ask("list all"), ask("posts")) else { return };
        self.letters = letters.lines().filter_map(letter).map(|l| (l.n, Arc::new(l))).collect();
        self.posts = posts.lines().filter_map(post).map(|p| (p.n, Arc::new(p))).collect();
        self.rest(path);
    }

    /// What no event tells of. Whether the user's decisions are others now, made
    /// somewhere else.
    fn rest(&mut self, path: &Path) -> bool {
        let ask = |what: &str| os::request(path, what, WAIT);
        if let Some(said) = ask("readers") {
            self.readers = said.lines().filter_map(|l| l.strip_prefix("reader ")).map(str::to_string).collect();
        }
        if let Some(said) = ask("status") {
            self.figures = Figures(said.lines().filter_map(|l| l.split_once(' ')).map(|(k, v)| (k.into(), v.into())).collect());
        }
        let Some(said) = ask("names") else { return false };
        let names: HashMap<String, Named> = said.lines().filter_map(named).collect();
        let moved: HashMap<String, String> =
            said.lines().filter_map(|l| l.strip_prefix("moved ")?.split_once(' ')).map(|(old, new)| (old.into(), new.into())).collect();
        let others = names != self.names || moved != self.moved;
        (self.names, self.moved) = (names, moved);
        others
    }

    /// Takes one event in; whether all must be read again.
    fn event(&mut self, line: &str) -> bool {
        match line.split(' ').next() {
            Some("letter") => {
                if let Some(l) = letter(line) {
                    self.letters.insert(l.n, Arc::new(l));
                }
            }
            Some("post") => {
                if let Some(p) = post(line) {
                    self.posts.insert(p.n, Arc::new(p));
                }
            }
            Some("state") => {
                let mut w = line.split(' ').skip(1);
                let (Some(id), Some(state)) = (w.next(), w.next()) else { return false };
                let Some(n) = self.letters.values().rev().find(|l| l.id == id).map(|l| l.n) else { return false };
                if state == "deleted" {
                    self.letters.remove(&n);
                } else if let Some(l) = self.letters.get_mut(&n) {
                    Arc::make_mut(l).state = State::of(state);
                }
            }
            Some("names" | "missed") => return true,
            _ => {}
        }
        false
    }

    fn view(&self) -> View {
        let mut by: HashMap<&str, Talk> = HashMap::new();
        let known = |name: &str| self.names.get(now(&self.moved, name));
        let blocked = |name: &str| known(name).is_some_and(|n| n.blocked);
        for l in self.letters.values().filter(|l| !blocked(&l.name)) {
            let t = by.entry(now(&self.moved, &l.name)).or_default();
            t.unread += usize::from(!l.out && matches!(l.state, State::Unread | State::Unchecked));
            t.letters.push(Arc::clone(l));
        }
        let mut talks: Vec<Talk> = by
            .into_iter()
            .map(|(name, t)| Talk { name: name.into(), stranger: !known(name).is_some_and(|n| n.accepted) && t.letters.iter().all(|l| !l.out), ..t })
            .collect();
        talks.sort_by_key(|t| std::cmp::Reverse(t.letters.last().map(|l| l.n)));
        View {
            on: self.on,
            talks,
            posts: self.posts.values().rev().filter(|p| !blocked(&p.name)).map(Arc::clone).collect(),
            names: self.names.clone(),
            moved: self.moved.clone(),
            readers: self.readers.clone(),
            figures: self.figures.clone(),
        }
    }
}

/// What the reading thread hears.
enum Heard {
    Opened,
    Line(String),
    Closed,
}

/// What the module answered: the rest of its line, or why not.
type Answers = Arc<Mutex<HashMap<u64, Result<String, String>>>>;

/// The handle the window holds.
#[derive(Clone)]
pub struct Letters {
    view: Arc<Mutex<Arc<View>>>,
    answers: Answers,
    asks: Sender<(u64, String)>,
    next: Arc<std::sync::atomic::AtomicU64>,
    path: PathBuf,
    repaint: Arc<dyn Fn() + Send + Sync>,
}

/// One request, and what came of it.
fn asked(path: &Path, what: &str) -> Result<String, String> {
    let said = os::request(path, what, WAIT).ok_or("off")?;
    let line = said.lines().next().unwrap_or_default();
    line.strip_prefix("error ").map_or_else(|| Ok(line.into()), |why| Err(why.into()))
}

impl Letters {
    /// Starts reading what the module of `home` holds, whenever it runs. `repaint` is
    /// called when something of it changed.
    #[must_use]
    pub fn start(home: &Path, repaint: Arc<dyn Fn() + Send + Sync>) -> Self {
        let path = os::control_path(&Registry::of_home(home).data(MODULE));
        let (heard, hears) = channel();
        let (at, view) = (path.clone(), Arc::new(Mutex::new(Arc::default())));
        std::thread::spawn(move || {
            loop {
                let up = os::follow(&at, "watch", |l| heard.send(if l.is_empty() { Heard::Opened } else { Heard::Line(l.into()) }).is_ok());
                if up && heard.send(Heard::Closed).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        let (at, shown, again) = (path.clone(), Arc::clone(&view), Arc::clone(&repaint));
        std::thread::spawn(move || read(&at, &hears, &shown, &*again));
        let mut one = Self::none();
        (one.view, one.path, one.repaint) = (view, path, repaint);
        // One after another, so letters go in the order they were written.
        let (asks, queue) = channel::<(u64, String)>();
        one.asks = asks;
        let worker = one.clone();
        std::thread::spawn(move || {
            while let Ok((ticket, what)) = queue.recv() {
                worker.done(ticket, asked(&worker.path, &what));
            }
        });
        one
    }

    /// One that reads nothing.
    #[must_use]
    pub fn none() -> Self {
        Self { view: Arc::default(), answers: Answers::default(), asks: channel().0, next: Arc::default(), path: PathBuf::new(), repaint: Arc::new(|| {}) }
    }

    /// One that shows `view`.
    #[cfg(test)]
    pub(crate) fn of(view: View) -> Self {
        Self { view: Arc::new(Mutex::new(Arc::new(view))), ..Self::none() }
    }

    fn done(&self, ticket: u64, came: Result<String, String>) {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner).insert(ticket, came);
        (self.repaint)();
    }

    /// What is known now.
    #[must_use]
    pub fn view(&self) -> Arc<View> {
        Arc::clone(&self.view.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn ask(&self, what: String) -> u64 {
        let ticket = self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _ = self.asks.send((ticket, what));
        ticket
    }

    /// What came of the request `ticket`, once.
    #[must_use]
    pub fn answer(&self, ticket: u64) -> Option<Result<String, String>> {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner).remove(&ticket)
    }

    /// Writes `text` to `name`.
    #[must_use]
    pub fn send(&self, name: &str, text: &str) -> u64 {
        self.ask(format!("send {name} kind=text {}", one_line(text)))
    }

    /// Sends the file at `path` to `name`.
    #[must_use]
    pub fn send_file(&self, name: &str, path: &str) -> u64 {
        self.ask(format!("send-file {name} {path}"))
    }

    /// Writes `text` for everyone. It earns its work first, so it holds up no letter.
    #[must_use]
    pub fn post(&self, text: &str) -> u64 {
        let ticket = self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (me, what) = (self.clone(), format!("post kind=text {}", one_line(text)));
        std::thread::spawn(move || me.done(ticket, asked(&me.path, &what)));
        ticket
    }

    /// Writes what is in letter `n` to a new file.
    #[must_use]
    pub fn save(&self, n: u64, path: &Path) -> u64 {
        self.ask(format!("save {n} {}", path.display()))
    }

    /// One of `read N`, `delete N`, `accept NAME`, `block NAME`, `unblock NAME`,
    /// `call NAME WORD` and `set KEY VALUE`; its answer is let go unless it is asked for.
    pub fn tell(&self, what: &str) -> u64 {
        self.ask(what.replace(['\n', '\r'], " "))
    }
}

/// `--letters`, which the module starts when one came and was not read at once: a
/// notice of the system that says as much of the last one as the user chose. Of a name
/// nobody said yes to it never says more than that one came.
pub fn tell(_: &Path, home: &Path) {
    use crate::catalog::{say, tr};
    let mut now = Read::default();
    now.all(&os::control_path(&Registry::of_home(home).data(MODULE)));
    let view = now.view();
    let chosen = view.figures.word("tell");
    let last = view.talks.iter().filter_map(|t| t.letters.iter().rev().find(|l| !l.out && l.state == State::Unread).map(|l| (t, l))).max_by_key(|(_, l)| l.n);
    let Some((talk, l)) = last.filter(|_| matches!(chosen, "came" | "name" | "words")) else { return };
    let lang = crate::prefs::Prefs::load(&crate::prefs::Prefs::path(home)).lang;
    let open = tr(lang, "letters.tell.open").to_string();
    let (title, body) = if chosen == "came" || talk.stranger {
        (tr(lang, "letters.tell").to_string(), open)
    } else {
        let name = view.called(&talk.name).map_or_else(|| crate::screen::home::short(&talk.name), str::to_string);
        let begins = match &l.inside {
            Inside::Words(w, _) => w.chars().take(140).collect(),
            Inside::File(f, _) => say(lang, "letters.file.named", &[f]),
        };
        (say(lang, "letters.tell.from", &[&name]), if chosen == "words" { begins } else { open })
    };
    // Some desktops read marks in a notice: what others wrote has none.
    let body = if cfg!(all(unix, not(target_os = "macos"))) { body.replace('&', "&amp;").replace('<', "&lt;") } else { body };
    crate::update::notice(home, &title, &body, Some("letters"));
}

/// Keeps `shown` as the module says, until the window is gone.
fn read(path: &Path, hears: &Receiver<Heard>, shown: &Mutex<Arc<View>>, repaint: &(dyn Fn() + Send + Sync)) {
    let mut now = Read::default();
    loop {
        let mut all = match hears.recv_timeout(AGAIN) {
            Ok(h) => take(&mut now, h),
            Err(RecvTimeoutError::Timeout) if now.on => now.rest(path),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Whatever else came by now is read in one go.
        while let Ok(h) = hears.try_recv() {
            all |= take(&mut now, h);
        }
        if all && now.on {
            now.all(path);
        }
        let view = now.view();
        let mut kept = shown.lock().unwrap_or_else(PoisonError::into_inner);
        if **kept != view {
            *kept = Arc::new(view);
            drop(kept);
            repaint();
        }
    }
}

fn take(now: &mut Read, heard: Heard) -> bool {
    match heard {
        Heard::Opened => {
            now.on = true;
            true
        }
        Heard::Closed => {
            now.on = false;
            false
        }
        Heard::Line(l) => now.event(&l),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const A: &str = "333aaaa";
    const B: &str = "333bbbb";

    #[test]
    fn letters_are_put_together_by_name_and_strangers_apart() {
        let mut r = Read::default();
        for l in [
            format!("letter 1 01 out {A} believer sending 100 text a\\\\b\\nc  d"),
            format!("letter 2 02 in {B} other new 101 text hello"),
            format!("letter 3 03 in {A} believer unread 102 file 2048 my photo.png"),
            format!("letter 4 04 in {B} other new 101 bot.x secret"),
            format!("post 9 0a {B} other 90 text to all"),
        ] {
            assert!(!r.event(&l));
        }
        r.names.insert(A.into(), Named { accepted: true, ..Named::default() });
        let v = r.view();
        assert_eq!(v.talks.iter().map(|t| (t.name.as_str(), t.stranger, t.unread, t.letters.len())).collect::<Vec<_>>(), [(A, false, 1, 2), (B, true, 1, 1)]);
        let first = &v.talk(A).unwrap().letters;
        assert_eq!(first.first().unwrap().inside, Inside::Words("a\\b\nc  d".into(), false));
        assert_eq!(first.last().unwrap().inside, Inside::File("my photo.png".into(), 2048));
        assert_eq!((v.unread(), v.posts.len()), ((1, 1), 1));

        assert!(!r.event("state 01 carried:2") && !r.event("state 02 deleted") && r.event("names") && r.event("missed"));
        let v = r.view();
        assert_eq!(v.talk(A).unwrap().letters.first().unwrap().state, State::Carried(2));
        assert!(v.talk(B).is_none());
        r.names.insert(B.into(), Named { blocked: true, ..Named::default() });
        assert!(r.view().posts.is_empty());
    }

    #[test]
    fn the_letters_of_a_name_that_moved_are_one_talk() {
        let mut r = Read::default();
        for l in [format!("letter 1 01 out {A} believer arrived 100 text a"), format!("letter 2 02 in {B} believer unread 101 text b")] {
            assert!(!r.event(&l));
        }
        r.names.insert(B.into(), Named { accepted: true, word: Some("엄마".into()), ..Named::default() });
        r.moved.insert(A.into(), B.into());
        let v = r.view();
        assert_eq!(v.talks.iter().map(|t| (t.name.as_str(), t.letters.len(), t.stranger)).collect::<Vec<_>>(), [(B, 2, false)]);
        assert_eq!((v.called(A), v.now(A), v.was(B).collect::<Vec<_>>()), (Some("엄마"), B, vec![A]));
        assert!(v.talk(A).is_some_and(|t| t.name == B));
    }

    #[test]
    fn what_is_written_comes_back_whole() {
        let text = "첫 줄\n\\n 둘째\\ 줄\n\n끝";
        assert_eq!(unline(&one_line(text)), text);
        assert_eq!(unline(&one_line("a\r\nb\rc")), "a\nb\nc");
    }

    #[test]
    fn a_long_letter_is_kept_in_part() {
        let l = letter(&format!("letter 1 01 in {A} other unread 1 text {}", "가".repeat(KEPT + 5))).unwrap();
        assert!(matches!(l.inside, Inside::Words(t, true) if t.chars().count() == KEPT));
    }
}
