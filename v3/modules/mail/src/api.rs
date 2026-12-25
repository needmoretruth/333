//! The local API (spec/messages.md 10): one request line on this module's own
//! socket, and the answer. A plugin's host says for which plugin it asks; such a
//! connection may do what the user allowed that plugin.

use crate::core::{App, Core, Event, now};
use crate::kept::{Kept, State};
use crate::send;
use crate::settings::{Known, RIGHTS, is_word};
use n333_letter::{Class, ItemId, Post};
use n333_run_std::control::API_VERSION;
use n333_wire::hex;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

/// The longest request line.
const LINE_MOST: u64 = 2 << 20;
/// The kind of a file: its name, a new line, its bytes.
pub(crate) const FILE: &str = "file";
/// The first line of an export.
const EXPORT: &[u8] = b"333 mail 1\n";

/// One line of a text: what a terminal or a list must not take as its own is
/// spelled or left out.
pub(crate) fn one_line(text: &[u8]) -> String {
    let mut out = String::new();
    for c in String::from_utf8_lossy(text).chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push(' '),
            c if hides(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// Whether a character moves or hides what is written beside it, or shows nothing
/// itself. The joiner of emoji and of some scripts stays: it is part of a word.
pub(crate) fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}')
        || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}')
        || matches!(c, '\u{e0000}'..='\u{e0fff}')
}

/// The text a request's words spell.
fn unline(text: &str) -> Vec<u8> {
    let mut out = String::new();
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match (c, c == '\\') {
            (_, true) => match it.next() {
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out.into_bytes()
}

/// Who asks.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Asker {
    User,
    /// A plugin, and what it may do.
    Plugin(String, Vec<String>),
}

impl Asker {
    fn may(&self, right: &str) -> bool {
        match self {
            Self::User => true,
            Self::Plugin(_, rights) => rights.iter().any(|r| r == right),
        }
    }

    /// Whether it may read (or, with `send`, write) things of `kind`.
    fn reaches(&self, kind: &str, right: &str) -> bool {
        match self {
            Self::User => true,
            Self::Plugin(name, _) => {
                let own = kind.strip_prefix(name.as_str()).is_some_and(|k| k.starts_with('.'));
                (own && self.may("own")) || (kind == "text" && self.may(right))
            }
        }
    }
}

const NOT_ALLOWED: &str = "error not allowed\n";

/// The number of 16 bytes a request names.
fn number(word: &str) -> Option<[u8; 16]> {
    hex::decode(word)?.try_into().ok()
}

/// How a letter stands, in one word.
fn state(c: &Core, k: &Kept) -> String {
    match k.state {
        State::Unread | State::Read if k.unchecked.is_some() => "unchecked".into(),
        State::Unread if c.is_new(k) => "new".into(),
        // Its reader's keys are here: it is being locked and handed over.
        State::Waiting if !k.copies.is_empty() || c.has_keys(&k.name) => "sending".into(),
        s => s.to_string(),
    }
}

fn letter_line(c: &Core, n: u64) -> Option<String> {
    let k = c.letters.whole(n).filter(|k| !k.gone)?;
    // Of a file its size and its name; the file itself is written with `save`.
    let text = if k.kind == FILE {
        let name = k.text.split(|b| *b == b'\n').next().unwrap_or_default();
        format!("{} {}", k.text.len().saturating_sub(name.len() + 1), one_line(name))
    } else {
        one_line(&k.text)
    };
    Some(format!(
        "letter {n} {} {} {} {} {} {} {} {}\n",
        hex::encode(&k.letter),
        if k.out { "out" } else { "in" },
        k.name.text(),
        c.view.word(&c.settings.now(&k.name)),
        state(c, &k),
        k.at,
        k.kind,
        text
    ))
}

/// A post as a line, when it is shown here.
fn post_line(c: &mut Core, item: &ItemId) -> Option<(String, String)> {
    let n = c.store.items.get(item)?.n;
    let p = Post::read(&c.store.get(item)?)?;
    if c.settings.known(p.name()) == Known::Blocked || !c.is_shown(p.name()) {
        return None;
    }
    let line = format!(
        "post {n} {} {} {} {} {} {}\n",
        hex::encode(item),
        p.name().text(),
        c.view.word(&c.settings.now(p.name())),
        p.at(),
        p.kind(),
        one_line(p.text())
    );
    Some((p.kind().to_string(), line))
}

/// The part of `rest` after a leading `kind=KIND`, and the kind.
fn kind_of(rest: &str) -> (&str, &str) {
    let (first, after) = rest.split_once(' ').unwrap_or((rest, ""));
    first.strip_prefix("kind=").map_or(("text", rest), |k| (k, after))
}

/// The number after which a list begins.
fn after(words: &[&str]) -> u64 {
    words.iter().position(|w| *w == "after").and_then(|i| words.get(i + 1)?.parse().ok()).unwrap_or(0)
}

fn status(c: &Core) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "name {}", c.own.name().map_or("-".into(), |n| n.text()));
    let _ = writeln!(out, "ready {}", u8::from(c.own.name().is_some_and(|n| c.store.names.get(&n).is_some_and(|h| h.keys.is_some()))));
    let _ = writeln!(out, "carriers {}\nlinks {}", c.carrying(), c.links.len());
    let (letters, posts) = (c.store.held(Class::Letter), c.store.held(Class::Post));
    let (cards, keys) = (c.store.held(Class::Card), c.store.held(Class::Keys));
    let _ = writeln!(out, "letters {} {}\nposts {} {}\ncards {} {}", letters.0, letters.1, posts.0, posts.1, cards.0, cards.1 + keys.1);
    let _ = writeln!(out, "room {}\ntraffic {}\nsent {}\ntaken {}\nbits 0\nfloor {}", c.settings.room, c.settings.traffic, c.sent, c.taken, c.store.floor());
    let (unread, new) = c.unread();
    let _ = writeln!(out, "unread {unread}\nnew {new}");
    let on = |b: bool| if b { "on" } else { "off" };
    let _ = writeln!(
        out,
        "show {}\nwork {}\nreceipts {}\ntell {}",
        if c.settings.believers { "believers" } else { "all" },
        c.settings.work,
        on(c.settings.receipts),
        c.settings.tell
    );
    out
}

fn list(c: &Core, who: &Asker, words: &[&str]) -> String {
    let from = after(words);
    let these: Vec<u64> = c
        .letters
        .all
        .range(from.saturating_add(1)..)
        .filter(|(_, k)| !k.gone && who.reaches(&k.kind, "read") && (k.out || c.is_shown(&k.name)))
        .filter(|(_, k)| match words.first() {
            Some(&"new") => c.is_new(k),
            Some(&"sent") => k.out,
            _ => true,
        })
        .map(|(n, _)| *n)
        .collect();
    these.into_iter().filter_map(|n| letter_line(c, n)).collect()
}

/// The box's number of the letter a request names by its own number or the box's.
fn found(c: &Core, who: &Asker, word: &str) -> Option<u64> {
    let k = match number(word) {
        Some(l) => c.letters.all.values().find(|k| k.letter == l && !k.gone)?,
        None => c.letters.all.get(&word.parse().ok()?).filter(|k| !k.gone)?,
    };
    who.reaches(&k.kind, "read").then_some(k.n)
}

fn known(app: &App, who: &Asker, verb: &str, name: &str) -> String {
    if !who.may("names") {
        return NOT_ALLOWED.into();
    }
    let mut c = app.core();
    let Some(id) = c.settings.meant(name) else { return "error no such name\n".into() };
    c.settings.decide(
        id,
        match verb {
            "accept" => Known::Accepted,
            "block" => Known::Blocked,
            _ => Known::Not,
        },
    );
    saved(app, &c)
}

fn saved(app: &App, c: &Core) -> String {
    match c.settings.save(&app.dir) {
        Ok(()) => {
            app.tell(Event::Names);
            "ok\n".into()
        }
        Err(e) => format!("error {e}\n"),
    }
}

/// Answers one request that is not `watch`.
async fn answer(app: &Arc<App>, who: &Asker, line: &str) -> String {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let words: Vec<&str> = rest.split(' ').filter(|w| !w.is_empty()).collect();
    match verb {
        "status" if matches!(who, Asker::Plugin(_, rights) if rights.is_empty()) => NOT_ALLOWED.into(),
        "status" => status(&app.core()),
        "send" => letter_to(app, who, rest),
        "post" => {
            let (kind, text) = kind_of(rest);
            if !who.reaches(kind, "send") {
                return NOT_ALLOWED.into();
            }
            match send::post(app, kind, unline(text)).await {
                Ok(item) => format!("posted {}\n", hex::encode(&item)),
                Err(e) => format!("error {e}\n"),
            }
        }
        "list" => list(&app.core(), who, &words),
        "posts" => {
            let mut c = app.core();
            let these = c.store.posts(after(&words));
            these.into_iter().filter_map(|(_, i)| post_line(&mut c, &i)).filter(|(kind, _)| who.reaches(kind, "read")).map(|(_, l)| l).collect()
        }
        "read" | "delete" => done_with(app, who, verb, rest),
        "accept" | "block" | "unblock" => known(app, who, verb, rest),
        "readers" if who.may("names") => {
            let c = app.core();
            c.store.names.iter().filter(|(_, h)| h.keys.is_some()).map(|(id, _)| format!("reader {}\n", id.text())).collect()
        }
        "names" if who.may("names") => {
            let c = app.core();
            let names = c.settings.names.iter().map(|(id, n)| format!("name {} {} {}\n", id.text(), n.known.word(), n.word.as_deref().unwrap_or("-")));
            names.chain(c.settings.moved.iter().map(|(old, new)| format!("moved {} {}\n", old.text(), new.text()))).collect()
        }
        "send-file" | "save" | "call" | "set" | "allow" | "allowed" | "export" | "import" if *who == Asker::User => of_the_user(app, verb, rest, &words).await,
        "names" | "readers" | "send-file" | "save" | "call" | "set" | "allow" | "allowed" | "export" | "import" => NOT_ALLOWED.into(),
        _ => "error no such request\n".into(),
    }
}

/// Marks one letter read, or deletes it.
fn done_with(app: &Arc<App>, who: &Asker, verb: &str, rest: &str) -> String {
    let mut c = app.core();
    let Some(n) = found(&c, who, rest) else { return "error no such letter\n".into() };
    let done = if verb == "delete" {
        c.letters.delete(n)
    } else if c.letters.all.get(&n).is_some_and(|k| k.state == State::Unread) {
        c.letters.change(n, |k| k.state = State::Read)
    } else {
        Ok(())
    };
    if done.is_ok() {
        app.tell(Event::State(n));
    }
    done.map_or_else(|e| format!("error {e}\n"), |()| if verb == "delete" { "deleted\n".into() } else { "ok\n".into() })
}

fn letter_to(app: &Arc<App>, who: &Asker, rest: &str) -> String {
    let (name, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let (kind, text) = kind_of(rest);
    if !who.reaches(kind, "send") {
        return NOT_ALLOWED.into();
    }
    let Some(to) = app.core().settings.meant(name) else { return "error no such name\n".into() };
    sent(send::letter(app, to, kind, unline(text)))
}

fn sent(made: Result<(u64, [u8; 16]), String>) -> String {
    match made {
        Ok((_, letter)) => format!("sent {}\n", hex::encode(&letter)),
        Err(e) => format!("error {e}\n"),
    }
}

fn send_file(app: &Arc<App>, rest: &str) -> String {
    let Some((name, path)) = rest.split_once(' ') else { return "error send-file NAME PATH\n".into() };
    let Some(to) = app.core().settings.meant(name) else { return "error no such name\n".into() };
    let path = Path::new(path);
    let title: String = path.file_name().unwrap_or_default().to_string_lossy().chars().filter(|c| !hides(*c)).collect();
    match std::fs::read(path) {
        Ok(bytes) => sent(send::letter(app, to, FILE, [title.as_bytes(), b"\n", &bytes].concat())),
        Err(e) => format!("error {}: {e}\n", path.display()),
    }
}

/// Writes what a letter says, or the file in it, to a new file.
fn save(app: &Arc<App>, rest: &str) -> String {
    let Some((letter, path)) = rest.split_once(' ') else { return "error save LETTER PATH\n".into() };
    let c = app.core();
    let Some(k) = found(&c, &Asker::User, letter).and_then(|n| c.letters.whole(n)) else { return "error no such letter\n".into() };
    let bytes = match k.text.iter().position(|b| *b == b'\n').filter(|_| k.kind == FILE) {
        Some(at) => k.text.get(at + 1..).unwrap_or_default(),
        None => &k.text,
    };
    // Never over a file that is there: the letter chose nothing of this.
    let made = std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| std::io::Write::write_all(&mut f, bytes));
    made.map_or_else(|e| format!("error {path}: {e}\n"), |()| "ok\n".into())
}

/// What only the user's own programs may ask.
async fn of_the_user(app: &Arc<App>, verb: &str, rest: &str, words: &[&str]) -> String {
    match verb {
        "send-file" => send_file(app, rest),
        "save" => save(app, rest),
        "call" => {
            let Some((name, called)) = words.split_first() else { return "error call NAME WORD\n".into() };
            let word = called.join(" ");
            if !called.is_empty() && !is_word(&word) {
                return "error at most 32 letters, and not a 333 name\n".into();
            }
            let mut c = app.core();
            let Some(id) = c.settings.meant(name) else { return "error no such name\n".into() };
            c.settings.call(id, Some(word).filter(|w| !w.is_empty()));
            saved(app, &c)
        }
        "set" => {
            let [key, value] = words else { return "error set KEY VALUE\n".into() };
            let mut c = app.core();
            if let Err(e) = c.settings.set(key, value) {
                return format!("error {e}\n");
            }
            if *key == "room" {
                c.fit();
            }
            saved(app, &c)
        }
        "allow" => {
            let Some((plugin, rights)) = words.split_first() else { return "error allow PLUGIN WHAT...\n".into() };
            if !n333_modkit::valid_name(plugin) || rights.iter().any(|r| !RIGHTS.contains(r)) {
                return "error allow PLUGIN with any of own, read, send, names\n".into();
            }
            let mut c = app.core();
            c.settings.allow(plugin, rights);
            saved(app, &c)
        }
        "allowed" => {
            app.core().settings.plugins.iter().map(|(p, r)| format!("allow {p} {}\n", r.iter().map(String::as_str).collect::<Vec<_>>().join(" "))).collect()
        }
        "export" => match export(app, Path::new(rest)) {
            Ok(n) => format!("exported {n}\n"),
            Err(e) => format!("error {rest}: {e}\n"),
        },
        _ => match import(app, Path::new(rest)).await {
            Ok((new, all)) => format!("imported {new} of {all}\n"),
            Err(e) => format!("error {rest}: {e}\n"),
        },
    }
}

/// Writes all that is carried and told to one file.
fn export(app: &App, path: &Path) -> std::io::Result<usize> {
    let all = app.core().store.all();
    let mut w = std::io::BufWriter::new(n333_modkit::os::create_private(path)?);
    std::io::Write::write_all(&mut w, EXPORT)?;
    let mut n = 0;
    for (class, item) in all {
        let Some(bytes) = app.core().store.get(&item) else { continue };
        std::io::Write::write_all(&mut w, &u32::try_from(bytes.len()).unwrap_or(0).to_be_bytes())?;
        std::io::Write::write_all(&mut w, &[class.number()])?;
        std::io::Write::write_all(&mut w, &bytes)?;
        n += 1;
    }
    std::io::Write::flush(&mut w)?;
    Ok(n)
}

/// Takes what another node wrote with `export`, as if it had come over a connection.
async fn import(app: &Arc<App>, path: &Path) -> std::io::Result<(usize, usize)> {
    use std::io::Read as _;
    let mut r = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut first = [0u8; EXPORT.len()];
    r.read_exact(&mut first)?;
    if first != EXPORT {
        return Err(std::io::Error::other("not a file of messages"));
    }
    let (mut new, mut all) = (0, 0);
    let mut head = [0u8; 5];
    while r.read_exact(&mut head).is_ok() {
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let Some(class) = Class::of(head[4]).filter(|_| len <= crate::store::ITEM_MAX) else { return Err(std::io::Error::other("a damaged file")) };
        let mut bytes = vec![0u8; len];
        r.read_exact(&mut bytes)?;
        all += 1;
        new += usize::from(app.take(class, bytes, 0, crate::core::Hold::No).await.1 == crate::core::Taken::New);
    }
    Ok((new, all))
}

/// The line of something that happened, when `who` may see it.
fn told(app: &App, who: &Asker, e: Event) -> Option<String> {
    let mut c = app.core();
    match e {
        Event::Letter(n) => {
            let k = c.letters.all.get(&n).filter(|k| who.reaches(&k.kind, "read") && (k.out || c.is_shown(&k.name)))?.n;
            letter_line(&c, k)
        }
        Event::State(n) => {
            let k = c.letters.all.get(&n).filter(|k| who.reaches(&k.kind, "read"))?;
            Some(format!("state {} {}\n", hex::encode(&k.letter), if k.gone { "deleted".into() } else { state(&c, k) }))
        }
        Event::Names => who.may("names").then(|| "names\n".into()),
        Event::Post(item) => post_line(&mut c, &item).filter(|(kind, _)| who.reaches(kind, "read")).map(|(_, l)| l),
    }
}

/// Serves one connection.
pub(crate) async fn serve<S: AsyncRead + AsyncWrite + Unpin>(app: Arc<App>, stream: S) {
    let (r, mut w) = tokio::io::split(stream);
    let mut r = BufReader::new(r.take(LINE_MOST));
    let mut line = String::new();
    if r.read_line(&mut line).await.is_err() {
        return;
    }
    let mut who = Asker::User;
    if let Some(plugin) = line.trim_end().strip_prefix("as ") {
        let rights = app.core().settings.plugins.get(plugin).map(|r| r.iter().cloned().collect()).unwrap_or_default();
        who = Asker::Plugin(plugin.to_string(), rights);
        line.clear();
        if r.read_line(&mut line).await.is_err() {
            return;
        }
    }
    let line = line.trim_end_matches(['\r', '\n']);
    if line == "watch" {
        let mut events = app.told.subscribe();
        if w.write_all(format!("{API_VERSION}\n").as_bytes()).await.is_err() {
            return;
        }
        let mut one = [0u8; 1];
        loop {
            let e = tokio::select! {
                e = events.recv() => e,
                // It closed.
                _ = r.read(&mut one) => return,
            };
            let said = match e {
                Ok(e) => told(&app, &who, e),
                // It read too slowly: it asks `list after` for what it missed.
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => Some("missed\n".into()),
                Err(_) => return,
            };
            if let Some(l) = said
                && w.write_all(l.as_bytes()).await.is_err()
            {
                return;
            }
        }
    }
    let said = answer(&app, &who, line).await;
    let _ = w.write_all(format!("{API_VERSION}\n{said}").as_bytes()).await;
    let _ = w.shutdown().await;
}

/// How long ago, in a few letters.
pub(crate) fn ago(at: u64) -> String {
    let s = now().saturating_sub(at);
    match s {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", s / 60),
        3600..86_400 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_one_line_and_moves_nothing() {
        assert_eq!(one_line(b"a\nb\\n\x1b[2Jc\td"), "a\\nb\\\\n[2Jc d");
        assert_eq!(one_line("x\u{202e}y".as_bytes()), "xy");
        assert_eq!(unline("a\\nb\\\\n"), b"a\nb\\n");
        for t in ["plain", "two\nlines", "back\\slash", "한글\n둘"] {
            assert_eq!(unline(&one_line(t.as_bytes())), t.as_bytes());
        }
    }

    #[test]
    fn a_plugin_reaches_its_own_kinds_and_what_was_allowed() {
        let p = |rights: &[&str]| Asker::Plugin("anon".into(), rights.iter().map(ToString::to_string).collect());
        assert!(p(&["own"]).reaches("anon.note", "read") && !p(&["own"]).reaches("text", "read"));
        assert!(!p(&["own"]).reaches("anonymous", "read") && !p(&["own"]).reaches("other.note", "read") && !p(&["read"]).reaches("file", "read"));
        assert!(p(&["read"]).reaches("text", "read") && !p(&["read"]).reaches("text", "send"));
        assert!(!p(&[]).reaches("anon.note", "send") && !p(&["own", "read", "send"]).may("names"));
        assert_eq!((kind_of("kind=anon.x hi there"), kind_of("hi kind=x")), (("anon.x", "hi there"), ("text", "hi kind=x")));
    }
}
