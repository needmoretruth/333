//! A connection between two nodes that carry (spec/messages.md 7): each tells the
//! other its list, asks for what it lacks, and takes what it is handed.

use crate::core::{App, Core, Hold, Taken, now};
use crate::own::{below, random};
use crate::purse::Lane;
use n333_letter::{Class, ItemId, NEAR_MAX, NEWS_MAX, New, Say, Slot, WANT_MAX, day, id};
use n333_wire::{Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{Notify, mpsc};

/// The most bytes asked for in one `Want`.
const WANT_BYTES: usize = 1 << 20;
/// How often something is said, so that the connection stays.
const PING: Duration = Duration::from_secs(25);
/// The most answers that wait to be sent: who asks for more at once is cut off.
const QUEUE: usize = 4 * WANT_MAX;
/// How long nothing may come of something handed over.
const HAND: Duration = Duration::from_secs(90);

/// Items to hand over, each with its class.
pub(crate) type Things = Vec<(Class, Vec<u8>)>;

/// The most things in a row a node may hand over that are not kept.
const VAIN: usize = 16;

/// Why a connection was made.
pub(crate) enum Role {
    /// Another node dialled, from the address of this number.
    Taken(u64),
    /// To carry together with this node, as long as it lasts.
    Link(Identity),
    /// To hand these over and go.
    Hand(Identity, Arc<Things>),
}

/// How a connection ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ended {
    /// The other side carries: it said Open.
    pub carries: bool,
    /// Of what was handed over, how many it holds.
    pub kept: usize,
    /// It said what no honest node says.
    pub wrong: bool,
}

/// What waits to be sent.
enum Out {
    Say(Say),
    /// An item it asked for.
    Give(ItemId),
    /// The nth thing to hand over.
    Hand(usize),
}

struct Shared {
    out: Mutex<Queue>,
    kick: Notify,
}

#[derive(Default)]
struct Queue {
    out: VecDeque<Out>,
    /// It waits for this node's list from after this number.
    after: Option<u64>,
    theirs: Slot,
    /// It asked for the list, so it stays: a node it dialled tells it of others.
    stays: bool,
    /// The names told on this connection, and whether it asked where each is.
    near: HashMap<Identity, bool>,
}

impl Shared {
    fn queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.out.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn push(&self, o: Out) -> io::Result<()> {
        let mut q = self.queue();
        if q.out.len() >= QUEUE + 256 {
            return Err(bad("asked for too much at once"));
        }
        q.out.push_back(o);
        drop(q);
        self.kick.notify_one();
        Ok(())
    }
}

fn bad(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// The reading side of a connection.
struct Reading {
    app: Arc<App>,
    number: u64,
    /// The name of its list.
    list: [u8; 16],
    /// A page of its list: how far it goes, and what of it was not asked for yet.
    page: Option<u64>,
    later: Vec<New>,
    /// Asked for and not here yet.
    pending: HashMap<ItemId, New>,
    /// Names whose card and keys were asked for.
    asking: HashSet<Identity>,
    /// The node this one dialled to stay with, and the names it told that this one
    /// asked it about.
    dialled: Option<Identity>,
    told: HashSet<Identity>,
    heard: usize,
    /// What waits for a card: class, bytes, and whether it was handed over.
    again: Vec<(Class, Vec<u8>, bool)>,
    /// How many things in a row it handed over that were not kept.
    vain: usize,
}

impl Drop for Reading {
    fn drop(&mut self) {
        let mut c = self.app.core();
        c.links.remove(&self.number);
        for i in self.pending.keys() {
            c.asked.remove(i);
        }
    }
}

/// Reads one frame's `Say`.
async fn read_say<R: AsyncRead + Unpin>(app: &App, lane: Lane, r: &mut R) -> io::Result<Say> {
    let mut prefix = [0u8; LENGTH_LEN];
    r.read_exact(&mut prefix).await?;
    let n = frame_length(prefix).filter(|n| *n <= n333_run_std::carry::CARRY_MAX).ok_or_else(|| bad("too long"))?;
    let mut body = vec![0u8; n];
    r.read_exact(&mut body).await?;
    app.spend(lane, 0, n + LENGTH_LEN);
    let frame = Frame::from_bytes(body).filter(|f| f.kind == Kind::Carry.number()).ok_or_else(|| bad("another kind"))?;
    Say::read(&frame.body).ok_or_else(|| bad("not a message of this version"))
}

async fn write_say<W: AsyncWrite + Unpin>(app: &App, lane: Lane, w: &mut W, say: &Say) -> io::Result<()> {
    let bytes = Frame { kind: Kind::Carry.number(), body: say.body() }.to_bytes();
    app.spend(lane, bytes.len(), 0);
    w.write_all(&bytes).await?;
    w.flush().await
}

/// Talks over `stream` until either side ends it or what was to hand over is.
pub(crate) async fn talk<S: AsyncRead + AsyncWrite>(app: &Arc<App>, stream: S, role: Role) -> Ended {
    let (mut r, mut w) = tokio::io::split(stream);
    let shared = Shared { out: Mutex::default(), kick: Notify::new() };
    let mut ended = Ended::default();
    let (to, mut came) = mpsc::channel::<Say>(1);
    let lane = match &role {
        Role::Taken(source) => Lane::Of(*source),
        Role::Link(id) => Lane::Of(id.0.first_chunk::<8>().map_or(0, |b| u64::from_be_bytes(*b))),
        Role::Hand(..) => Lane::Hands,
    };
    let app_read = app.clone();
    let reads = async move {
        loop {
            // Past the day's traffic nothing is read, so the other side waits too.
            app_read.afford(lane).await;
            let say = read_say(&app_read, lane, &mut r).await?;
            if to.send(say).await.is_err() {
                return io::Result::<()>::Ok(());
            }
        }
    };
    let hands = if let Role::Hand(_, h) = &role { Some(h.clone()) } else { None };
    let (dialled, link) = match &role {
        Role::Taken(_) => (None, true),
        Role::Link(id) => (Some(*id), true),
        Role::Hand(id, _) => (Some(*id), false),
    };
    let writes = write_side(app, &mut w, &shared, (lane, dialled, link), hands.clone());
    let speaks = read_side(app, &mut came, &shared, dialled, hands.as_deref().map(Vec::as_slice), &mut ended);
    // Whichever ends first ends the connection; nothing is left half done but
    // the connection itself.
    let how = tokio::select! {
        r = reads => r,
        r = writes => r,
        r = speaks => r,
    };
    ended.wrong = how.is_err_and(|e| e.kind() == io::ErrorKind::InvalidData);
    let _ = w.shutdown().await;
    ended
}

/// The item another node asked for, or that it is not here.
fn given(app: &App, item: ItemId) -> Say {
    let mut c = app.core();
    // What is held back is not here for others.
    let class = c.store.items.get(&item).filter(|e| e.seq > 0).map(|e| e.class);
    let found = class.and_then(|class| Some((class, c.store.get(&item)?)));
    found.map_or(Say::Took { id: item, kept: false }, |(class, bytes)| Say::Item { class: class.number(), bytes })
}

/// The nodes to tell the other side of now, noted as told.
fn near(app: &App, shared: &Shared) -> Option<Vec<Identity>> {
    let mut q = shared.queue();
    if !q.stays || q.near.len() >= NEAR_MAX {
        return None;
    }
    let said = q.near.keys().copied().collect();
    let names = app.core().near(&said);
    q.near.extend(names.iter().map(|n| (*n, false)));
    (!names.is_empty()).then_some(names)
}

/// The first thing said.
fn open(app: &App, dialled: Option<Identity>, link: bool) -> Say {
    let mut c = app.core();
    let today = day(now());
    // One name of the list for each node dialled, and for a day.
    let store = dialled.map_or(app.list, |d| if link { c.given.entry(d).or_insert_with(|| (today, random())).1 } else { random() });
    Say::Open { store, bits: 0, place: 0, floor: c.store.floor() }
}

async fn write_side<W: AsyncWrite + Unpin>(
    app: &Arc<App>,
    w: &mut W,
    shared: &Shared,
    (lane, dialled, link): (Lane, Option<Identity>, bool),
    hands: Option<Arc<Things>>,
) -> io::Result<()> {
    let (mut news, mut met) = (app.news.subscribe(), app.met.subscribe());
    write_say(app, lane, w, &open(app, dialled, link)).await?;
    loop {
        let (next, after, theirs) = {
            let mut q = shared.queue();
            (q.out.pop_front(), q.after, q.theirs)
        };
        match next {
            Some(Out::Say(say)) => write_say(app, lane, w, &say).await?,
            Some(Out::Give(item)) => {
                app.afford(lane).await;
                let say = given(app, item);
                write_say(app, lane, w, &say).await?;
            }
            Some(Out::Hand(n)) => {
                let Some((class, bytes)) = hands.as_ref().and_then(|h| h.get(n)) else { continue };
                app.afford(lane).await;
                write_say(app, lane, w, &Say::Hand { class: class.number(), bytes: bytes.clone() }).await?;
            }
            None => {
                news.mark_unchanged();
                met.mark_unchanged();
                // Only the one that was dialled says whom it knows: nobody who comes
                // to a node chooses for it whom it dials, and one that dials is not
                // known again by the nodes it names.
                if let Some(names) = near(app, shared).filter(|_| dialled.is_none()) {
                    write_say(app, lane, w, &Say::Near { names }).await?;
                    continue;
                }
                if let Some(seq) = after.filter(|_| link) {
                    let (last, items) = app.core().store.page(seq, NEWS_MAX, theirs);
                    if last > seq {
                        shared.queue().after = None;
                        write_say(app, lane, w, &Say::News { seq: last, items }).await?;
                        continue;
                    }
                }
                tokio::select! {
                    () = shared.kick.notified() => {}
                    _ = news.changed(), if after.is_some() => {}
                    _ = met.changed(), if dialled.is_none() => {}
                    () = tokio::time::sleep(PING) => write_say(app, lane, w, &Say::Ping).await?,
                }
            }
        }
    }
}

/// The first the other side says: its list, its part and its floor.
async fn opened(came: &mut mpsc::Receiver<Say>) -> io::Result<([u8; 16], Slot, u8)> {
    let first = tokio::time::timeout(Duration::from_secs(30), came.recv()).await.ok().flatten().ok_or(io::ErrorKind::TimedOut)?;
    let Say::Open { store, bits, place, floor } = first else { return Err(bad("no Open")) };
    Ok((store, Slot { bits: bits.min(32), place }, floor))
}

async fn read_side(
    app: &Arc<App>,
    came: &mut mpsc::Receiver<Say>,
    shared: &Shared,
    dialled: Option<Identity>,
    hands: Option<&[(Class, Vec<u8>)]>,
    ended: &mut Ended,
) -> io::Result<()> {
    let (list, theirs, floor) = opened(came).await?;
    ended.carries = true;
    if let Some(id) = dialled {
        app.reached(id);
    } else {
        app.stir();
    }
    shared.queue().theirs = theirs;
    let number = below(u64::MAX);
    let seq = {
        let mut c = app.core();
        c.links.insert(number, (dialled.filter(|_| hands.is_none()), floor));
        c.read_to(&list)
    };
    let mut r = Reading::new(app, number, list, dialled.filter(|_| hands.is_none()));
    // Counted by its last answer: what is not here can come again.
    let mut waits: HashSet<ItemId> = hands.unwrap_or_default().iter().map(|(class, bytes)| id(*class, bytes)).collect();
    if let Some(h) = hands {
        (0..h.len()).try_for_each(|n| shared.push(Out::Hand(n)))?;
    } else {
        shared.push(Out::Say(Say::After { store: list, seq }))?;
        // Who wrote a letter that waits: it may know.
        let ask = app.core().unchecked();
        ask.into_iter().take(16).try_for_each(|name| r.ask(shared, name))?;
    }
    let mut last = Instant::now();
    loop {
        let say = tokio::select! {
            s = came.recv() => s,
            // Something another connection asked for did not come there.
            () = tokio::time::sleep(Duration::from_secs(5)) => {
                if hands.is_some() && last.elapsed() > HAND {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                r.advance(shared)?;
                continue;
            }
        };
        let Some(say) = say else { return Ok(()) };
        if let Say::Took { id, kept } = &say
            && waits.remove(id)
        {
            last = Instant::now();
            ended.kept += usize::from(*kept);
            if waits.is_empty() {
                return Ok(());
            }
            continue;
        }
        r.hear(shared, say).await?;
    }
}

impl Reading {
    fn new(app: &Arc<App>, number: u64, list: [u8; 16], dialled: Option<Identity>) -> Self {
        Self {
            app: app.clone(),
            number,
            list,
            page: None,
            later: Vec::new(),
            pending: HashMap::new(),
            asking: HashSet::new(),
            dialled,
            told: HashSet::new(),
            heard: 0,
            again: Vec::new(),
            vain: 0,
        }
    }

    fn ask(&mut self, shared: &Shared, name: Identity) -> io::Result<()> {
        if self.asking.insert(name) { shared.push(Out::Say(Say::Ask { name })) } else { Ok(()) }
    }

    async fn hear(&mut self, shared: &Shared, say: Say) -> io::Result<()> {
        match say {
            Say::Open { .. } => return Err(bad("Open twice")),
            Say::After { store, seq } => {
                // A list it read under another name starts again.
                let mine = store == self.app.list || self.app.core().given.values().any(|(_, s)| *s == store);
                let mut q = shared.queue();
                (q.after, q.stays) = (Some(if mine { seq } else { 0 }), true);
                drop(q);
                shared.kick.notify_one();
            }
            Say::News { seq: 0, items } if items.is_empty() => {
                // The end of what an Ask brought: what waited for a card is tried once more.
                self.asking.clear();
                for (class, bytes, handed) in std::mem::take(&mut self.again) {
                    self.take(shared, (class, bytes, handed), 0, false).await?;
                }
                self.advance(shared)?;
            }
            Say::News { seq, items } => self.page(shared, seq, items)?,
            Say::Want { ids } => {
                if shared.queue().out.len() > QUEUE {
                    return Err(bad("asked for too much at once"));
                }
                ids.into_iter().try_for_each(|i| shared.push(Out::Give(i)))?;
            }
            Say::Item { class, bytes } => self.item(shared, class, bytes).await?,
            Say::Hand { class, bytes } => {
                let class = Class::of(class).ok_or_else(|| bad("an unknown class"))?;
                self.take(shared, (class, bytes, true), 0, true).await?;
            }
            Say::Took { id, .. } => {
                // It has no such item any more.
                self.pending.remove(&id);
                self.app.core().asked.remove(&id);
                self.advance(shared)?;
            }
            Say::Ask { name } => self.tell_of(shared, &name)?,
            Say::Ping => {}
            Say::Near { names } => self.near(shared, names)?,
            Say::Where { name } => self.told_where(shared, name).await?,
            Say::Here { name, record } => self.learn(name, &record).await?,
        }
        Ok(())
    }

    /// Says where a node is that the other side was told of, once.
    async fn told_where(&self, shared: &Shared, name: Identity) -> io::Result<()> {
        if shared.queue().near.insert(name, true) != Some(false) {
            return Err(bad("where a node is that it was not told of"));
        }
        let record = crate::view::record(&self.app, &name).await.unwrap_or_default();
        shared.push(Out::Say(Say::Here { name, record }))
    }

    /// Keeps where a node is that this one asked for. One that this node does not get
    /// through to is no use to it.
    async fn learn(&mut self, name: Identity, record: &[u8]) -> io::Result<()> {
        let from = self.dialled.filter(|_| self.told.remove(&name)).ok_or_else(|| bad("a node nobody asked for"))?;
        if !record.is_empty() && crate::view::holds(&self.app.node, &name, record).await {
            self.app.core().peers.learn(from, name, record);
        }
        Ok(())
    }

    /// Asks where the nodes are that the other side reached and this node does not
    /// know, as far as it takes names from one node.
    fn near(&mut self, shared: &Shared, names: Vec<Identity>) -> io::Result<()> {
        let Some(from) = self.dialled else { return Err(bad("names from a node that dialled")) };
        self.heard += names.len();
        if self.heard > NEAR_MAX {
            return Err(bad("too many names"));
        }
        for name in names {
            let ask = {
                let mut c = self.app.core();
                !c.view.is_own(&name) && !c.own.is(&name) && !c.view.reachable.contains(&name) && c.peers.hear(from, name)
            };
            if ask && self.told.insert(name) {
                shared.push(Out::Say(Say::Where { name }))?;
            }
        }
        Ok(())
    }

    /// Takes a page of its list.
    fn page(&mut self, shared: &Shared, seq: u64, items: Vec<New>) -> io::Result<()> {
        if self.page.is_some() {
            return Err(bad("a page nobody asked for"));
        }
        self.page = Some(seq);
        self.later = items;
        // A card before the keys under it, then what others worked for most.
        let rank = |n: &New| (Class::of(n.class).filter(|c| !c.earns()), std::cmp::Reverse(n.work));
        self.later.sort_by(|a, b| {
            let ((ca, wa), (cb, wb)) = (rank(a), rank(b));
            ca.is_none().cmp(&cb.is_none()).then(ca.cmp(&cb)).then(wa.cmp(&wb))
        });
        self.show_what_came_back();
        self.advance(shared)
    }

    /// Takes an item this node asked for.
    async fn item(&mut self, shared: &Shared, class: u8, bytes: Vec<u8>) -> io::Result<()> {
        let class = Class::of(class).ok_or_else(|| bad("an unknown class"))?;
        let item = id(class, &bytes);
        let mut claimed = 0;
        if let Some(new) = self.pending.remove(&item) {
            if new.size as usize != bytes.len() {
                return Err(bad("an item of another size"));
            }
            claimed = new.work;
        } else if class.earns() || self.asking.is_empty() {
            return Err(bad("an item nobody asked for"));
        }
        self.take(shared, (class, bytes, false), claimed, true).await?;
        self.app.core().asked.remove(&item);
        self.advance(shared)?;
        Ok(())
    }

    /// Gives the card and the keys of `name`, and says that this is all.
    fn tell_of(&self, shared: &Shared, name: &Identity) -> io::Result<()> {
        let held = {
            let mut c = self.app.core();
            let ids = c.store.names.get(name).map(|h| [Some((Class::Card, h.card)), h.keys.map(|(k, _)| (Class::Keys, k))]);
            ids.into_iter().flatten().flatten().filter_map(|(class, i)| Some((class, c.store.get(&i)?))).collect::<Vec<_>>()
        };
        for (class, bytes) in held {
            shared.push(Out::Say(Say::Item { class: class.number(), bytes }))?;
        }
        shared.push(Out::Say(Say::News { seq: 0, items: Vec::new() }))
    }

    /// Takes one item; one whose card is not here waits for it, once.
    async fn take(&mut self, shared: &Shared, (class, bytes, handed): (Class, Vec<u8>, bool), claimed: u8, ask: bool) -> io::Result<()> {
        let again = (handed || matches!(class, Class::Keys | Class::Post)).then(|| bytes.clone());
        // Whoever hands it over may be its source: others hear of it a little later,
        // from whoever that is.
        let hold = if handed { Hold::For(if below(2) == 0 { 1 } else { 1 + below(2 * self.app.wait) }) } else { Hold::No };
        let (item, taken) = self.app.take(class, bytes, claimed, hold).await;
        match taken {
            Taken::Bad => return Err(bad("an item that does not hold")),
            Taken::Lacks(name) if ask && self.again.len() < WANT_MAX => {
                if let Some(bytes) = again {
                    self.again.push((class, bytes, handed));
                }
                self.ask(shared, name)?;
                return Ok(());
            }
            _ => {}
        }
        if handed {
            self.vain = if taken == Taken::Refused { self.vain + 1 } else { 0 };
            if self.vain > VAIN {
                return Err(bad("one thing after another that is not kept"));
            }
            shared.push(Out::Say(Say::Took { id: item, kept: matches!(taken, Taken::New | Taken::Here) }))?;
            if let (Taken::New, Hold::For(s), Some(bytes)) = (taken, hold, again)
                && s > 1
            {
                crate::hand::relay(&self.app, class, bytes);
            }
        }
        Ok(())
    }

    /// What this node held back, and the other lists: it is told from now on.
    fn show_what_came_back(&self) {
        let mut c = self.app.core();
        let shown = self.later.iter().filter(|n| c.store.show(&n.id)).count();
        drop(c);
        if shown > 0 {
            self.app.grew();
        }
    }

    /// Asks for the next of the page, or for the next page.
    fn advance(&mut self, shared: &Shared) -> io::Result<()> {
        let Some(seq) = self.page.filter(|_| self.pending.is_empty()) else { return Ok(()) };
        let mut guard = self.app.core();
        let c: &mut Core = &mut guard;
        let old = |at: &Instant| at.elapsed() > Duration::from_secs(60);
        self.later.retain(|n| !c.is_refused(&n.id) && c.store.wants(n));
        let (mut ids, mut bytes) = (Vec::new(), 0usize);
        self.later.retain(|n| {
            let free = c.asked.get(&n.id).is_none_or(old) && ids.len() < WANT_MAX && (ids.is_empty() || bytes + n.size as usize <= WANT_BYTES);
            if free {
                bytes += n.size as usize;
                ids.push(n.id);
                c.asked.insert(n.id, Instant::now());
                self.pending.insert(n.id, *n);
            }
            !free
        });
        if !ids.is_empty() {
            return shared.push(Out::Say(Say::Want { ids }));
        }
        if self.later.is_empty() {
            self.page = None;
            c.read.insert(self.list, seq);
            return shared.push(Out::Say(Say::After { store: self.list, seq }));
        }
        Ok(())
    }
}
