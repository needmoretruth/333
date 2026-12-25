//! What the module knows, and what it does with an item that came: check it, open
//! it with the user's keys, keep it (spec/messages.md 3, 4 and 8).

use crate::kept::{Kept, Letters, State};
use crate::own::{Os, Own, below};
use crate::peers::Peers;
use crate::purse::{Lane, Purse};
use crate::settings::{Known, Settings};
use crate::store::{Rank, Store};
use crate::view::View;
use n333_letter::{Card, Class, DAY, Inside, ItemId, Keys, Letter, POST_TEXT, Post, SIZES, Worker, day, id, in_time, work_of};
use n333_run_std::beside::{Now, key_now};
use n333_wire::{Identity, decode};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{Notify, Semaphore, broadcast, watch};

/// The kind of an answer that letters came.
pub(crate) const RECEIPT: &str = "receipt";

/// The work of all this node sends, letters and answers alike, so that they look
/// the same: a second or two of one core.
pub(crate) const USUAL: u8 = 11;

/// How many letters of strangers wait before the next one costs its writer more.
const CROWD: usize = 8;

/// The most the user's keys ask of strangers by themselves: some two minutes of one core.
const ASKS_MOST: u8 = 17;

/// The work of each part of a long message, a file most often.
pub(crate) const LONG: u8 = 8;

/// The most work done because nodes say they are full: under a minute.
const FULL_MOST: u8 = 16;

/// The most items remembered as refused, so that a list asks for none twice.
const REFUSED_MOST: usize = 20_000;

/// Unix time.
pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Something a program that watches is told.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Event {
    /// A letter of the box, by its number: it came or was sent.
    Letter(u64),
    /// A letter that goes out stands otherwise.
    State(u64),
    Post(ItemId),
    /// What the user decided or calls a name, or a choice, is another now.
    Names,
}

/// The state behind the lock.
pub(crate) struct Core {
    pub store: Store,
    pub own: Own,
    pub letters: Letters,
    pub settings: Settings,
    pub view: View,
    /// Items not worth asking for again, until when.
    refused: HashMap<ItemId, u64>,
    /// Items asked for on some connection, so that no other asks too.
    pub asked: HashMap<ItemId, Instant>,
    /// How far each other list was read, by its name.
    pub read: HashMap<[u8; 16], u64>,
    /// The names this node's list has for the nodes it dials, by day.
    pub given: HashMap<Identity, (u32, [u8; 16])>,
    /// Nodes that did not answer or do not carry, until when.
    pub down: HashMap<Identity, u64>,
    /// Since when a node was not reached, however often it was dialled.
    pub missed: HashMap<Identity, Instant>,
    pub stir: Stir,
    pub peers: Peers,
    /// The open connections: whom this node dialled, and the least work kept there.
    pub links: BTreeMap<u64, (Option<Identity>, u8)>,
    /// Names that wait for the answer that their letters came: when, and which.
    pub answers: BTreeMap<Identity, (u64, Vec<[u8; 16]>)>,
    pub sent: u64,
    pub taken: u64,
    purse: Purse,
}

/// Trying nodes left alone again because another dialled this one.
#[derive(Debug, Default)]
pub(crate) struct Stir {
    /// Another did since it was last done.
    pub wanted: bool,
    pub last: Option<Instant>,
    /// How often it was done since one was reached for the first time.
    pub times: u32,
}

/// What the order of dropping goes by, beside the store it orders.
pub(crate) struct Ranks<'a>(pub &'a View, pub &'a Settings, pub &'a Own);

impl Rank for Ranks<'_> {
    fn believes(&self, name: &Identity) -> bool {
        self.0.believes(name)
    }
    fn watched(&self, name: &Identity) -> bool {
        self.0.watched(name)
    }
    fn mine(&self, name: &Identity) -> bool {
        self.1.known(name) == Known::Accepted || self.2.is(name)
    }
}

/// The running module.
pub(crate) struct App {
    pub node: PathBuf,
    pub dir: PathBuf,
    /// Seconds a thing just made or just handed is held back from others, more or
    /// less; the other waits go by it (the lab makes it short).
    pub wait: u64,
    core: Mutex<Core>,
    /// Counts what was added to the list others read.
    pub news: watch::Sender<u64>,
    pub told: broadcast::Sender<Event>,
    /// Counts the nodes this one reached, for those it tells of them.
    pub met: watch::Sender<u64>,
    /// Something to send, or the network looks otherwise.
    pub wake: Notify,
    /// How many connections hand things over at once.
    pub hands: Arc<Semaphore>,
    /// The same for what others handed to it, so that a flood of it takes no turn of
    /// the user's.
    pub passes: Arc<Semaphore>,
    /// Whom it hands something to now: one thing at a time, or it would take all the
    /// connections that node has for one address.
    pub handing: Mutex<HashSet<Identity>>,
    /// How many things of others this node hands on at once.
    pub relays: Arc<Semaphore>,
    checker: Mutex<Worker>,
    /// The name of this node's list for those who dial it.
    pub list: [u8; 16],
}

/// What became of an item that came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    New,
    /// It was here.
    Here,
    /// Not kept, by no fault of who sent it.
    Refused,
    /// The card of this name is needed to check it.
    Lacks(Identity),
    /// It is not what an honest node sends.
    Bad,
}

/// How an item is held back from others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    /// Told at once.
    No,
    /// Told after this many seconds, or once another node has it.
    For(u64),
}

/// The most seconds between two times that nodes left alone are tried again because
/// another dialled this one, and how many are known to carry where that ends.
const STIR: u64 = 300;
const STIR_BELOW: usize = 8;

impl App {
    pub(crate) fn open(node: PathBuf, dir: PathBuf, wait: u64) -> io::Result<Arc<Self>> {
        std::fs::create_dir_all(&dir)?;
        n333_modkit::os::make_private_dir(&dir)?;
        let today = day(now());
        let settings = Settings::load(&dir);
        let mut core = Core {
            store: Store::load(&dir.join("carried"), settings.room, today)?,
            own: Own::load(&dir)?,
            letters: Letters::load(&dir, today)?,
            purse: Purse::new(settings.traffic),
            settings,
            view: View::default(),
            refused: HashMap::new(),
            asked: HashMap::new(),
            read: HashMap::new(),
            given: HashMap::new(),
            down: HashMap::new(),
            missed: HashMap::new(),
            stir: Stir::default(),
            peers: Peers::load(&dir),
            links: BTreeMap::new(),
            answers: BTreeMap::new(),
            sent: 0,
            taken: 0,
        };
        // Those whose answer did not go out before the last end.
        let owed: Vec<(Identity, [u8; 16])> = core.letters.all.values().filter(|k| !k.out && !k.answered && !k.gone).map(|k| (k.name, k.letter)).collect();
        owed.into_iter().for_each(|(name, letter)| core.owe(name, letter, wait));
        Ok(Arc::new(Self {
            node,
            dir,
            wait,
            core: Mutex::new(core),
            news: watch::Sender::new(0),
            told: broadcast::Sender::new(256),
            met: watch::Sender::new(0),
            wake: Notify::new(),
            hands: Arc::new(Semaphore::new(4)),
            passes: Arc::new(Semaphore::new(2)),
            handing: Mutex::default(),
            relays: Arc::new(Semaphore::new(16)),
            checker: Mutex::new(Worker::new()),
            list: crate::own::random(),
        }))
    }

    pub(crate) fn core(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says that the list others read grew.
    pub(crate) fn grew(&self) {
        self.news.send_modify(|n| *n += 1);
    }

    pub(crate) fn tell(&self, e: Event) {
        // Nobody may be watching.
        let _ = self.told.send(e);
    }

    /// Notes bytes that went or came.
    pub(crate) fn spend(&self, lane: Lane, sent: usize, taken: usize) {
        let mut c = self.core();
        c.sent += sent as u64;
        c.taken += taken as u64;
        let traffic = c.settings.traffic;
        c.purse.spend(lane, traffic, sent + taken);
    }

    /// Waits until the day's traffic has room for one more on this account.
    pub(crate) async fn afford(&self, lane: Lane) {
        loop {
            let short = {
                let mut c = self.core();
                let traffic = c.settings.traffic;
                c.purse.short(lane, traffic)
            };
            if short <= 0.0 {
                return;
            }
            tokio::time::sleep(Duration::from_secs_f64(short.clamp(0.1, 60.0))).await;
        }
    }

    /// Notes that nothing came of dialling `to`; the seconds it is left alone: the
    /// time since that was so first over `part`, `first` at least and `most` at most.
    /// So what was away for a while is found again within a part of that while.
    pub(crate) fn missed(&self, to: Identity, part: u64, (first, most): (u64, u64)) -> u64 {
        let mut c = self.core();
        if c.missed.len() > 4096 {
            c.missed.clear();
        }
        let since = c.missed.entry(to).or_insert_with(Instant::now).elapsed().as_secs();
        (since / part).clamp(self.scaled(first), self.scaled(most))
    }

    /// A node this one does not know has dialled it and carries. Where few are known
    /// to, it may be one that was off or did not carry when this one tried, and only
    /// one that is reached is told to others: so those are tried again soon.
    pub(crate) fn stir(&self) {
        self.core().stir.wanted = true;
        self.stirred();
    }

    /// Tries them again when it is time.
    pub(crate) fn stirred(&self) {
        let mut c = self.core();
        let c = &mut *c;
        // Whoever does it for nothing makes this node dial ever more rarely.
        let rest = (1u64 << c.stir.times.min(16)).min(STIR);
        if !c.stir.wanted || c.stir.last.is_some_and(|at| at.elapsed().as_secs() < rest) {
            return;
        }
        c.stir.wanted = false;
        if c.carrying() < STIR_BELOW {
            c.stir.last = Some(Instant::now());
            c.stir.times = c.stir.times.saturating_add(1);
            c.down.retain(|id, _| !c.missed.contains_key(id));
        }
    }

    /// `seconds` as they are with the usual `wait`; the lab makes them shorter.
    pub(crate) const fn scaled(&self, seconds: u64) -> u64 {
        let s = seconds * self.wait / crate::WAIT;
        if s == 0 { 1 } else { s }
    }

    /// Notes that `to`, which this node dialled, carries.
    pub(crate) fn reached(&self, to: Identity) {
        let mut c = self.core();
        c.missed.remove(&to);
        c.down.remove(&to);
        let new = !c.peers.met(&to);
        c.peers.meet(to);
        if new {
            c.stir.times = 0;
        }
        drop(c);
        if new {
            self.met.send_modify(|n| *n += 1);
        }
    }

    /// Whether there is enough left of what this node hands over to hand on what
    /// others wrote: the user's own go first when somebody floods it.
    pub(crate) fn spare(&self) -> bool {
        let mut c = self.core();
        let traffic = c.settings.traffic;
        c.purse.spare(traffic)
    }

    /// Checks an item another node sent, whose list said `claimed` work, and keeps
    /// it; a letter for the user goes to the box.
    pub(crate) async fn take(self: &Arc<Self>, class: Class, bytes: Vec<u8>, claimed: u8, hold: Hold) -> (ItemId, Taken) {
        let item = id(class, &bytes);
        {
            let mut c = self.core();
            if c.store.items.contains_key(&item) {
                return (item, Taken::Here);
            }
            if c.is_refused(&item) {
                return (item, Taken::Refused);
            }
        }
        let key = match (class, Card::read(&bytes).and_then(|c| c.name())) {
            (Class::Card, Some(name)) => key_now(&self.node, &name).await,
            _ => Now::Unknown,
        };
        let app = self.clone();
        let done = tokio::task::spawn_blocking(move || {
            let (work, opened) = match app.check(class, &bytes, key) {
                Ok(o) => o,
                Err(t) => return t,
            };
            // A list that promises more work than there is brings what nobody would ask for.
            if work < claimed { Taken::Bad } else { app.keep(class, &bytes, work, opened, hold) }
        });
        let taken = done.await.unwrap_or(Taken::Refused);
        if taken == Taken::Refused {
            let mut c = self.core();
            if c.refused.len() >= REFUSED_MOST {
                c.refused.clear();
            }
            c.refused.insert(item, now() + 3600);
        }
        (item, taken)
    }

    /// Whether an item is what it says: its work, and what opens of a letter.
    #[allow(clippy::type_complexity)]
    fn check(&self, class: Class, bytes: &[u8], key: Now) -> Result<(u8, Option<(Inside, [u8; 32], bool)>), Taken> {
        let time = now();
        let card_of = |name: &Identity, card: &ItemId| {
            let mut c = self.core();
            c.store.names.get(name).filter(|h| h.card == *card)?;
            Card::read(&c.store.get(card)?)
        };
        match class {
            Class::Card => {
                let card = Card::read(bytes).ok_or(Taken::Bad)?;
                let name = card.name().ok_or(Taken::Bad)?;
                if card.made() > time + DAY || self.core().store.names.get(&name).is_some_and(|h| h.made >= card.made()) {
                    return Err(Taken::Refused);
                }
                let key = match key {
                    Now::Key(_, key) => key,
                    Now::Unknown => card.document().ok_or(Taken::Bad)?.key,
                    Now::Retired => return Err(Taken::Refused),
                };
                if card.holds(&key) { Ok((0, None)) } else { Err(Taken::Refused) }
            }
            Class::Keys => {
                let keys = Keys::read(bytes).ok_or(Taken::Bad)?;
                let card = card_of(keys.name(), keys.card()).ok_or(Taken::Lacks(*keys.name()))?;
                if keys.holds(&card) { Ok((0, None)) } else { Err(Taken::Bad) }
            }
            Class::Letter => {
                let letter = Letter::read(bytes).ok_or(Taken::Bad)?;
                if !in_time(letter.day, day(time), n333_letter::LETTER_DAYS) {
                    return Err(Taken::Refused);
                }
                let work = work_of(&mut self.checker.lock().unwrap_or_else(PoisonError::into_inner), class, bytes);
                // From a name the user does not know it is taken only with the work the keys it
                // is locked to asked for.
                Ok((work, self.core().own.open(bytes).map(|(inside, shown, asked)| (inside, shown, work >= asked))))
            }
            Class::Post => {
                let post = Post::read(bytes).ok_or(Taken::Bad)?;
                if !in_time(post.day(), day(time), n333_letter::LETTER_DAYS) || self.core().settings.known(post.name()) == Known::Blocked {
                    return Err(Taken::Refused);
                }
                let card = card_of(post.name(), post.card()).ok_or(Taken::Lacks(*post.name()))?;
                if !post.holds(&card) {
                    return Err(Taken::Bad);
                }
                Ok((work_of(&mut self.checker.lock().unwrap_or_else(PoisonError::into_inner), class, bytes), None))
            }
        }
    }

    fn keep(&self, class: Class, bytes: &[u8], work: u8, opened: Option<(Inside, [u8; 32], bool)>, hold: Hold) -> Taken {
        let time = now();
        let mut guard = self.core();
        let c = &mut *guard;
        if let Some((inside, shown, earned)) = &opened {
            // The box first: a letter kept only among those carried would not be opened again.
            match c.deliver(inside, *shown, *earned, time, self.wait) {
                Ok(e) => e.into_iter().for_each(|e| self.tell(e)),
                // No room on the disk: it is asked for again.
                Err(_) => return Taken::Refused,
            }
            self.wake.notify_one();
        }
        let show_at = match hold {
            Hold::No => 0,
            Hold::For(s) => time + s,
        };
        if !c.store.insert(class, bytes, work, show_at, day(time), &Ranks(&c.view, &c.settings, &c.own)) {
            return Taken::Refused;
        }
        if class == Class::Card
            && let Some(card) = Card::read(bytes)
        {
            c.checked(&card).into_iter().for_each(|e| self.tell(e));
        }
        if class == Class::Keys {
            // A letter may have waited for them.
            self.wake.notify_one();
        }
        drop(guard);
        if class == Class::Post {
            self.tell(Event::Post(id(class, bytes)));
        }
        if show_at == 0 {
            self.grew();
        }
        Taken::New
    }
}

impl Core {
    /// How far the list `list` was read.
    pub(crate) fn read_to(&mut self, list: &[u8; 16]) -> u64 {
        if self.read.len() > 500 {
            self.read.clear();
        }
        self.read.get(list).copied().unwrap_or(0)
    }

    pub(crate) fn is_refused(&mut self, item: &ItemId) -> bool {
        self.refused.get(item).is_some_and(|until| *until > now())
    }

    /// Keeps something of the user's own to carry. `false` when there is no room.
    pub(crate) fn put(&mut self, class: Class, bytes: &[u8], work: u8, hold: u64) -> bool {
        let time = now();
        self.store.insert(class, bytes, work, time + hold.max(1), day(time), &Ranks(&self.view, &self.settings, &self.own))
    }

    /// Keeps to the room the user gives now.
    pub(crate) fn fit(&mut self) {
        self.store.room = self.settings.room;
        self.store.shrink(&Ranks(&self.view, &self.settings, &self.own));
    }

    /// The least work a letter of the user's needs to be kept: the middle of what
    /// this node and those it is connected with say, so that one that lies sets nobody
    /// to work.
    pub(crate) fn floor(&self) -> u8 {
        let mut all: Vec<u8> = self.links.values().map(|(_, f)| *f).chain([self.store.floor()]).collect();
        all.sort_unstable();
        all.get((all.len() - 1) / 2).copied().unwrap_or(0)
    }

    /// The least work, and no more than this program does, of something this node sends.
    pub(crate) fn work(&self, asked: u8) -> u8 {
        let floor = self.floor();
        let over = if floor > 0 { floor.saturating_add(2).min(FULL_MOST) } else { 0 };
        over.max(asked).clamp(USUAL, crate::settings::WORK_MOST)
    }

    /// The work the user's keys ask of a name they do not know. It is what every node of
    /// this program does anyway, and one bit more, twice the work, each time the letters
    /// that wait to be accepted double from [`CROWD`] on: a flood pays for itself, and
    /// who writes once feels nothing. 0 asks nothing.
    pub(crate) fn asks(&self) -> u8 {
        asked(self.settings.work, self.letters.all.values().filter(|k| !k.gone && self.is_new(k)).count())
    }

    /// The work a letter to `name` needs, whose keys ask for `asked`: none of its own when
    /// that name wrote here, for writing accepts.
    pub(crate) fn owes(&self, name: &Identity, asked: u8) -> u8 {
        let now = self.settings.now(name);
        if self.letters.all.values().any(|k| !k.out && self.settings.now(&k.name) == now) { 0 } else { asked }
    }

    /// Whether letters of `name` are shown as those of one the user knows. Names of
    /// one identity stand together.
    pub(crate) fn known(&self, name: &Identity) -> Known {
        match self.settings.known(name) {
            Known::Not if self.view.same(name).iter().any(|n| self.settings.known(n) == Known::Accepted) => Known::Accepted,
            k => k,
        }
    }

    fn owe(&mut self, name: Identity, letter: [u8; 16], wait: u64) {
        let due = now() + below(wait / 2 + 1);
        let owed = self.answers.entry(name).or_insert_with(|| (due, Vec::new()));
        if !owed.1.contains(&letter) {
            owed.1.push(letter);
        }
    }

    /// Takes what a letter for the user said.
    fn deliver(&mut self, i: &Inside, shown: [u8; 32], earned: bool, time: u64, wait: u64) -> io::Result<Vec<Event>> {
        let known = self.known(&i.from);
        if !self.own.is(&i.to) || known == Known::Blocked || (known == Known::Not && !earned) {
            return Ok(Vec::new());
        }
        let theirs = self.store.names.get(&i.from).is_some_and(|h| h.seal == shown || h.before == Some(shown));
        if i.kind == RECEIPT {
            return if theirs { self.arrived(&i.from, &i.text) } else { Ok(Vec::new()) };
        }
        if let Some(k) = self.letters.came(&i.from, &i.letter) {
            // Sent again: its writer did not hear that it came.
            if !k.gone && self.settings.receipts {
                self.owe(i.from, i.letter, wait);
            }
            return Ok(Vec::new());
        }
        let text = if i.parts == 1 { Some(i.text.clone()) } else { self.letters.part(i, day(time))? };
        self.trim(known);
        let Some(text) = text else { return Ok(Vec::new()) };
        let mut k = Kept::new(false, i.from, i.letter, i.at, time, &i.kind, text);
        k.unchecked = (!theirs).then_some(shown);
        k.answered = !self.settings.receipts;
        let n = self.letters.add(k)?;
        if self.settings.receipts {
            self.owe(i.from, i.letter, wait);
        }
        self.trim(known);
        Ok(vec![Event::Letter(n)])
    }

    /// Names nobody accepted fill at most an eighth of the user's room.
    fn trim(&mut self, known: Known) {
        if known != Known::Accepted {
            let (settings, view) = (&self.settings, &self.view);
            let accepted = |n: &Identity| settings.known(n) == Known::Accepted || view.same(n).iter().any(|n| settings.known(n) == Known::Accepted);
            self.letters.bound(settings.room / 8, |n| !accepted(n));
        }
    }

    /// Notes that letters of the user's came to `from`.
    fn arrived(&mut self, from: &Identity, text: &[u8]) -> io::Result<Vec<Event>> {
        let Ok(letters) = decode::<Vec<[u8; 16]>>(text) else { return Ok(Vec::new()) };
        let mut out = Vec::new();
        for l in letters {
            let Some(k) = self.letters.find(true, &l) else { continue };
            // Only one the letter went to can say that it came.
            if k.state == State::Arrived || !(k.name == *from || k.copies.iter().any(|c| c.to == *from)) {
                continue;
            }
            let n = k.n;
            self.letters.change(n, |k| (k.state, k.copies) = (State::Arrived, Vec::new()))?;
            out.push(Event::State(n));
        }
        Ok(out)
    }

    /// Letters whose writer was not known: the card that came says who wrote them.
    fn checked(&mut self, card: &Card) -> Vec<Event> {
        let Some(name) = card.name() else { return Vec::new() };
        let these: Vec<u64> = self.letters.all.values().filter(|k| k.name == name && k.unchecked == Some(*card.seal())).map(|k| k.n).collect();
        these.into_iter().filter(|n| self.letters.change(*n, |k| k.unchecked = None).is_ok()).map(Event::Letter).collect()
    }

    /// Names whose card is needed to say who wrote a letter.
    pub(crate) fn unchecked(&self) -> HashSet<Identity> {
        self.letters.all.values().filter(|k| k.unchecked.is_some() && !k.gone).map(|k| k.name).collect()
    }

    /// Whether a letter can be locked to `name` now.
    pub(crate) fn has_keys(&self, name: &Identity) -> bool {
        self.store.names.get(name).is_some_and(|h| h.keys.is_some())
    }

    /// Whether a letter of the box is kept apart, as from a name nobody accepted.
    pub(crate) fn is_new(&self, k: &Kept) -> bool {
        !k.out && self.known(&k.name) == Known::Not
    }

    /// Unread letters: of accepted names, and of others.
    pub(crate) fn unread(&self) -> (usize, usize) {
        let of =
            |new: bool| self.letters.all.values().filter(|k| !k.gone && k.state == State::Unread && self.is_shown(&k.name) && self.is_new(k) == new).count();
        (of(false), of(true))
    }

    /// Whether what a name writes is shown.
    pub(crate) fn is_shown(&self, name: &Identity) -> bool {
        !self.settings.believers || self.view.believes(name) || self.own.is(name)
    }

    /// Drops what is too old, once in a while.
    pub(crate) fn expire(&mut self) -> io::Result<()> {
        let (time, today) = (now(), day(now()));
        self.store.expire(today);
        self.peers.expire();
        self.refused.retain(|_, u| *u > time);
        self.down.retain(|_, u| *u > time);
        self.given.retain(|_, (d, _)| *d == today);
        self.asked.retain(|_, at| at.elapsed() < Duration::from_secs(120));
        self.own.expire(today)
    }
}

/// Looks for the nonce of `bytes` with `bits` bits of work, writes it, and gives
/// the work found.
pub(crate) fn earn(class: Class, bytes: &mut [u8], bits: u8) -> u8 {
    let mut worker = Worker::new();
    let item = id(class, bytes);
    let nonce = worker.find(&item, bits, u64::from(u32::from_be_bytes(crate::own::random())), 1 << 26).unwrap_or(0);
    n333_letter::set_nonce(bytes, nonce);
    worker.work(&item, nonce)
}

/// The largest text of a post, and of one letter of a kind.
pub(crate) const POST_MOST: usize = POST_TEXT;

/// How much text of `kind` one letter takes when the message is `len` long: the
/// largest size when it must be cut.
pub(crate) fn cut(kind: &str) -> usize {
    n333_letter::room(SIZES.last().copied().unwrap_or(0), kind)
}

/// What is asked of strangers while `waiting` letters of theirs wait ([`Core::asks`]).
fn asked(least: u8, waiting: usize) -> u8 {
    if least == 0 {
        return 0;
    }
    let more = u8::try_from((1 + waiting / CROWD).ilog2()).unwrap_or(u8::MAX);
    least.saturating_add(more).min(ASKS_MOST.max(least))
}

/// Locks `inside` to `keys` and earns its work: the item, and its work.
pub(crate) fn lock(keys: &Keys, sender: &n333_letter::CardSecret, inside: &Inside, today: u32, bits: u8) -> Option<(Vec<u8>, u8)> {
    let mut bytes = n333_letter::lock(&mut Os::default(), keys, sender, inside, today, n333_letter::Slot::default())?;
    let work = earn(Class::Letter, &mut bytes, bits);
    Some((bytes, work))
}

#[cfg(test)]
mod tests {
    use super::{USUAL, asked};

    #[test]
    fn a_flood_of_first_letters_pays_for_itself() {
        let at = |waiting| asked(USUAL, waiting);
        assert_eq!([0, 7, 8, 23, 24, 56, 120, 248, 504, 100_000].map(at), [11, 11, 12, 12, 13, 14, 15, 16, 17, 17]);
        assert_eq!((asked(0, 504), asked(20, 504), asked(16, 24)), (0, 20, 17), "what its user set is the least");
    }
}
