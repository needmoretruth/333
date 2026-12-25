//! On the computer without the internet: the prayers it makes ahead, and what it
//! signs for a request (spec/offline.md 5 and 6).
//!
//! The one that asked may be broken into, so a request is a wish and nothing more.
//! What this home signed before is what holds: a request that knows less gets the
//! last answer again, and one that proves more says that somebody else has the
//! backup.

use crate::own::{Own, network, proven};
use crate::pack::{Answer, Pack, word};
use crate::say::{Said, Trouble};
use crate::{files, own};
use n333_engine::{Journal, Local, Platform};
use n333_modkit::kept::{self, Place};
use n333_offline::ask::{Ask, Wish};
use n333_offline::kit::{self, Kit, Making};
use n333_offline::signature::Printer;
use n333_rules::epoch_at;
use n333_run_std::{Home, OsPlatform, unix_now};
use n333_wire::{Identity, Inception, hex};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Days a file of prayers holds when nobody says.
pub(crate) const DAYS: u32 = 366;
/// The most: a kit is read up to 32 MB, and a computer is hardly the same in ten years.
pub(crate) const DAYS_MOST: u32 = 3660;
/// The most rounds: what those days have on the network of 333. One of short rounds
/// would else have files of a million.
const ROUNDS_MOST: u64 = DAYS_MOST as u64 * 86_400 / n333_rules::MAIN_EPOCH_SECONDS as u64;
/// What a file of prayers and an answer end in.
pub(crate) const END: &str = "333pray";
/// Seconds the clocks of the two computers may lie apart before a person is asked to look.
const APART: u64 = 86_400;

/// A platform that tells how many of the signatures are made: each takes seconds.
struct Steps<'a> {
    inner: OsPlatform,
    done: u64,
    all: u64,
    tell: &'a dyn Fn(u64, u64),
}

impl Platform for Steps<'_> {
    fn random(&mut self) -> [u8; 32] {
        self.inner.random()
    }

    fn sign(&mut self, key: &n333_crypto::SecretKey, domain: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        let out = self.inner.sign(key, domain, body);
        self.done += 1;
        (self.tell)(self.done, self.all);
        out
    }
}

/// The kits of the names of `own`, of `days` from now.
fn kits(own: &mut Own, days: u32, tell: &dyn Fn(u64, u64)) -> Result<Vec<Kit>, Trouble> {
    let (net, genesis, now) = (own.net, own.genesis, unix_now());
    let rounds = u64::from(days.clamp(1, DAYS_MOST)) * 86_400 / u64::from(net.max(1));
    let count = u32::try_from(rounds.clamp(1, ROUNDS_MOST)).unwrap_or(u32::MAX);
    let making = Making { net, genesis, contacts: &[], now, count };
    let first = epoch_at(now, net);
    let engine = own.engine().ok_or_else(|| Trouble::new("not-offline", ""))?;
    let nodes = engine.locals().len();
    let all = u64::from(count).div_ceil(n333_zero::ahead::AHEAD) * nodes as u64;
    let mut steps = Steps { inner: OsPlatform::default(), done: 0, all, tell };
    let mut out = Vec::new();
    for n in 0..nodes {
        let broken = || Trouble::new("files", "the presence chain");
        let marks = engine.locals().get(n).and_then(|l| Some(Local::chain_key(&l.id, l.inception.leaf_at(first)?.batch))).ok_or_else(broken)?;
        let marks = engine.journal_mut().get(&marks).ok_or_else(broken)?;
        out.push(engine.locals().get(n).and_then(|l| kit::of(l, &marks, &making, &mut steps)).ok_or_else(broken)?);
    }
    Ok(out)
}

/// When the last file of prayers made here ends, and whether the name still has the key
/// it is of.
pub(crate) fn until(home: &Path) -> Option<(u64, bool)> {
    let text = std::fs::read_to_string(files::data(home).join("until")).ok()?;
    let (until, of) = text.split_once(' ')?;
    Some((until.parse().ok()?, Own::still(home).is_ok_and(|own| standing(&own) == of)))
}

/// The days the last file held.
fn days_before(home: &Path) -> u32 {
    std::fs::read_to_string(files::data(home).join("days")).ok().and_then(|d| d.trim().parse().ok()).unwrap_or(DAYS)
}

/// The name of a file for `id`, made today: its first letters after the threes, and the day.
fn called(id: &Identity, what: &str) -> String {
    let text = id.text();
    let own: String = text.trim_start_matches('3').chars().take(6).collect();
    format!("{what}-{own}-{}", crate::say::day(unix_now()))
}

/// Writes the prayers of now, and `answer` with them; what it says of the file.
fn write(home: &Path, days: Option<u32>, out: Option<&Path>, answer: Option<Answer>, tell: &dyn Fn(u64, u64)) -> Result<Said, Trouble> {
    let mut own = Own::still(home)?;
    let records = files::keep_records(home, &own.records)?;
    let days = days.unwrap_or_else(|| days_before(home)).clamp(1, DAYS_MOST);
    let kits = if own.ended() { Vec::new() } else { kits(&mut own, days, tell)? };
    let _ = std::fs::write(files::data(home).join("days"), days.to_string());
    let what = if answer.is_some() { "answer" } else { "prayers" };
    let out = files::place(out, &format!("{}.{END}", called(&own.name(), what)));
    let pack = Pack { kits, records, answer };
    let bytes = pack.to_bytes()?;
    files::put(&out, &bytes)?;
    let mut said = Said::one(what, out.display()).with("name", own.name().text()).with("size", bytes.len());
    if let Some(k) = pack.reads().first() {
        let until = k.end().saturating_mul(u64::from(own.net));
        said = said.with("from", k.made).with("until", until);
        files::folder(&files::data(home))?;
        let _ = std::fs::write(files::data(home).join("until"), format!("{until} {}", standing(&own)));
    }
    Ok(said)
}

/// `prayers`: a file of the prayers of `days` from now.
pub(crate) fn prayers(home: &Path, days: Option<u32>, out: Option<&Path>, tell: &dyn Fn(u64, u64)) -> Result<Said, Trouble> {
    if !Home::new(home.to_path_buf()).offline() {
        return Err(Trouble::new("not-offline", ""));
    }
    files::folder(&files::data(home))?;
    if Own::still(home)?.ended() {
        return Err(Trouble::new("ended", ""));
    }
    write(home, days, out, None, tell)
}

/// What answering a request takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// The backup, to sign for the name here with a new key.
    Restore(Vec<(Inception, u8)>),
    /// The backup signs a new key, a new name or the end.
    Turn,
    /// Nothing new is signed: the prayers and records of now, because more prayers
    /// were wished (`more`), this request had its answer (`again`), or the other
    /// computer has not taken the last one (`behind`).
    Export(&'static str),
}

/// The file a request's first turn is noted in: how the name stood before it.
fn note(home: &Path, ask: &Ask) -> PathBuf {
    files::data(home).join("answered").join(hex::encode(&ask.id))
}

fn standing(own: &Own) -> String {
    format!("{} {}{}", own.name().text(), own.generation(), if own.ended() { " ended" } else { "" })
}

/// Whether `ask` may be answered here, and by what.
pub(crate) fn judge(home: &Path, ask: &Ask) -> Result<Act, Trouble> {
    let offline = Home::new(home.to_path_buf()).offline();
    let stored = Home::new(home.to_path_buf()).stored().map_err(|e| Trouble::files(home, &e))?;
    if !offline && !stored.is_empty() {
        return Err(Trouble::new("for-the-other", ""));
    }
    let (net, genesis) = network(home)?;
    if ask.net != net || genesis.is_some_and(|g| g != ask.genesis) {
        return Err(Trouble::new("other-network", ""));
    }
    let documents = ask.documents();
    let name = ask.name().unwrap_or(Identity([0; 32]));
    if stored.is_empty() {
        return if ask.wish() == Some(Wish::Bring) { bring(ask, &documents) } else { Err(Trouble::new("not-here", name.text())) };
    }
    let own = Own::still(home)?;
    let mine: Vec<Inception> = own.documents.iter().map(|(d, _)| *d).collect();
    let before = before(&own, &files::records(home));
    // What the request's records prove of this home's name.
    let told = proven(ask.net, ask.genesis, unix_now(), &mine, &ask.records);
    let id = own.name();
    if told.name_now(&id).is_some() || told.generation(&id) > own.generation() || (told.is_retired(&id) && !own.ended()) {
        return Err(Trouble::new("leaked", id.text()));
    }
    if name != id && !before.contains(&name) {
        return Err(Trouble::new("other-name", id.text()));
    }
    let noted = std::fs::read_to_string(note(home, ask)).ok();
    if own.ended() || noted.is_some_and(|n| n != standing(&own)) {
        return Ok(Act::Export("again"));
    }
    let claimed = documents.first().map_or(0, |(_, g)| *g);
    if name == id && claimed > own.generation() {
        return Err(Trouble::new("false", id.text()));
    }
    Ok(match ask.wish() {
        Some(Wish::Prayers | Wish::Bring) => Act::Export("more"),
        _ if name != id || claimed < own.generation() => Act::Export("behind"),
        _ => Act::Turn,
    })
}

/// The names `own` had before.
fn before(own: &Own, records: &[n333_msg::Item]) -> Vec<Identity> {
    let mut out: Vec<Identity> = Vec::new();
    let mut at = own.name();
    let moves: Vec<(Identity, Identity)> = records
        .iter()
        .filter(|i| i.kind == n333_wire::Kind::Crossing.number())
        .filter_map(|i| n333_msg::open_canonical::<n333_msg::Crossing>(&i.bytes).ok())
        .filter_map(|o| Some((o.body.document()?.identity(), o.body.next()?.identity())))
        .collect();
    while let Some((old, _)) = moves.iter().find(|(old, new)| *new == at && !out.contains(old)) {
        out.push(*old);
        at = *old;
    }
    out
}

/// A name that comes here: the generation of each key as its records prove it, not as
/// the request says. A made up one would use up the backup's signatures.
fn bring(ask: &Ask, documents: &[(Inception, u8)]) -> Result<Act, Trouble> {
    let docs: Vec<Inception> = documents.iter().map(|(d, _)| *d).collect();
    let told = proven(ask.net, ask.genesis, unix_now(), &docs, &ask.records);
    if docs.iter().any(|d| told.is_retired(&d.identity())) {
        return Err(Trouble::new("ended", ask.name().map(|n| n.text()).unwrap_or_default()));
    }
    if documents.iter().any(|(d, g)| told.generation(&d.identity()) != *g) {
        return Err(Trouble::new("false", ask.name().map(|n| n.text()).unwrap_or_default()));
    }
    Ok(Act::Restore(documents.to_vec()))
}

/// Reads the request at `path`.
pub(crate) fn read(path: &Path) -> Result<Ask, Trouble> {
    Ask::from_bytes(&files::read(path, n333_offline::ask::MOST)?).map_err(|f| crate::sign::fault(f, path))
}

/// What a request says and what this computer would do with it.
pub(crate) fn look(home: &Path, ask: &Ask) -> Said {
    let now = unix_now();
    let mut said = Said::one("kind", "request").with("wish", ask.wish().map_or("newer", word)).with("name", ask.name().map(|n| n.text()).unwrap_or_default());
    if let Some(Wish::Move(threes)) = ask.wish() {
        said.push("threes", threes);
    }
    said = said.with("made", ask.made).with("today", now);
    if now.abs_diff(ask.made) > APART {
        said.push("clock", if now < ask.made { "behind" } else { "later" });
    }
    said.push("days", days_before(home));
    match judge(home, ask) {
        Ok(act) => {
            said.push(
                "act",
                match act {
                    Act::Restore(_) => "restore",
                    Act::Turn => "sign",
                    Act::Export(why) => why,
                },
            );
            let kept = kept::read(home).is_some_and(|(p, _)| p != Place::Nowhere);
            said.push("backup", if !matches!(act, Act::Export(_)) && !kept { "ask" } else { "kept" });
        }
        Err(t) => said.trouble(t),
    }
    said
}

/// Where a word for the backup's work comes from: a person at the terminal, asked by
/// `333-nano` itself, or a line a window wrote.
pub(crate) enum Hand {
    Terminal,
    Line(String),
}

/// Runs `333-nano` on this home; what it said when it fails.
fn nano(home: &Path, words: &[&str], hand: &Hand) -> Result<(), Trouble> {
    let program = std::env::var_os(n333_modkit::NANO).ok_or_else(|| Trouble::new("files", "333-nano offline runs this"))?;
    let mut c = Command::new(program);
    n333_modkit::os::no_window(&mut c).arg("--home").arg(home).args(words);
    let fault = |e: std::io::Error| Trouble::new("files", e);
    let (ok, said) = match hand {
        Hand::Terminal => (c.status().map_err(fault)?.success(), String::new()),
        Hand::Line(line) => {
            let mut child = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).env_remove("N333_WINDOW_INPUT").spawn().map_err(fault)?;
            // Dropped at once: the end of its input, which no search for a name minds.
            if let Some(mut i) = child.stdin.take()
                && !line.is_empty()
            {
                let _ = writeln!(i, "{line}");
            }
            let mut said = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = e.read_to_string(&mut said);
            }
            (child.wait().map_err(fault)?.success(), said)
        }
    };
    if ok { Ok(()) } else { Err(Trouble::new("nano", said.trim())) }
}

/// Signs what `ask` wishes and writes the answer.
pub(crate) fn answer(home: &Path, ask: &Ask, days: Option<u32>, out: Option<&Path>, hand: &Hand, tell: &dyn Fn(u64, u64)) -> Result<Said, Trouble> {
    let act = judge(home, ask)?;
    let data = files::data(home);
    let was = match act {
        Act::Restore(documents) => {
            // Before anything of the name is here: no node of this home ever starts.
            Home::new(home.to_path_buf()).set_offline(true).map_err(|e| Trouble::files(home, &e))?;
            files::folder(&data)?;
            files::keep_records(home, &ask.records)?;
            let lines: String = documents.iter().map(|(d, g)| format!("document {} {g}\n", hex::encode(&d.to_bytes()))).collect();
            let list = data.join("bring");
            files::put(&list, lines.as_bytes())?;
            let (at, genesis, net) = (list.display().to_string(), ask.genesis.text(), ask.net.to_string());
            let mut words = vec!["--offline", "--from", at.as_str()];
            // A build for a test network has none of its own.
            if network(home)?.1.is_none() {
                words.extend(["--genesis", genesis.as_str(), "--epoch-seconds", net.as_str()]);
            }
            words.push("restore");
            let done = nano(home, &words, hand);
            let _ = std::fs::remove_file(&list);
            done?;
            documents.iter().map(|(d, _)| d.identity()).collect()
        }
        Act::Turn => {
            let own = Own::still(home)?;
            files::folder(&data.join("answered"))?;
            // The record of a key before a move is no longer in the node's own files after it.
            files::keep_records(home, &own.records)?;
            files::put(&note(home, ask), standing(&own).as_bytes())?;
            let was = own.documents.iter().map(|(d, _)| d.identity()).collect();
            let name = own.name().text();
            drop(own);
            turn(home, ask, name, hand)?;
            was
        }
        Act::Export(_) => {
            files::folder(&data)?;
            before(&Own::still(home)?, &files::records(home))
        }
    };
    let now = own::Own::still(home)?;
    let goes_on = |id: &Identity| !now.ended() && now.documents.iter().any(|(d, _)| d.identity() == *id);
    let was: Vec<Identity> = was;
    let was = was.into_iter().filter(|id| !goes_on(id)).collect();
    drop(now);
    let wish = ask.wish().ok_or_else(|| Trouble::new("newer", ""))?;
    Ok(write(home, days, out, Some(Answer { ask: ask.id, wish, was }), tell)?.with("wish", word(wish)))
}

fn turn(home: &Path, ask: &Ask, name: String, hand: &Hand) -> Result<(), Trouble> {
    let threes = if let Some(Wish::Move(n)) = ask.wish() { n } else { 0 }.to_string();
    let words: &[&str] = match ask.wish() {
        Some(Wish::Key) => &["rotate"],
        Some(Wish::Move(0)) => &["move"],
        Some(Wish::Move(_)) => &["--threes", &threes, "move"],
        _ => &["retire"],
    };
    // A kept backup is used unasked, but for an end: that is confirmed by the name,
    // which whoever pressed the button read. A line to a search for a name stops it.
    let kept = kept::read(home).is_some_and(|(p, _)| p != Place::Nowhere);
    let own = Hand::Line(if ask.wish() == Some(Wish::End) { name } else { String::new() });
    nano(home, words, if matches!(hand, Hand::Line(_)) && kept { &own } else { hand })
}

/// The number of a new request.
pub(crate) fn number() -> [u8; 16] {
    let mut p = Printer::default();
    p.update(&OsPlatform::default().random());
    let mut out = [0; 16];
    out.iter_mut().zip(p.finish().sha256).for_each(|(o, b)| *o = b);
    out
}
