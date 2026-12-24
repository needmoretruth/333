//! Whom this node dials (spec/messages.md 6 and 7.2): the connections it keeps to
//! carry together with others, and the short ones by which it hands a thing over.

use crate::core::{App, now};
use crate::own::below;
use crate::talk::{Ended, Role, Things, talk};
use n333_letter::{Class, ItemId, id};
use n333_run_std::Home;
use n333_run_std::control::{API_VERSION, Client, connect};
use n333_wire::Identity;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// The connections this node keeps.
const LINKS: usize = 3;
/// How many nodes hold a thing before this one stops handing it over.
pub(crate) const HELD: usize = 3;
/// The most nodes remembered by how long they have been known.
const KNOWN_MOST: usize = 64;

/// Dials `to` through the node.
async fn dial(app: &App, to: &Identity) -> Option<BufReader<Client>> {
    let go = async {
        let mut s = BufReader::new(connect(&Home::new(app.node.clone()).control()).await?);
        s.write_all(format!("carry {}\n", to.text()).as_bytes()).await.ok()?;
        for want in [API_VERSION, "carry ok"] {
            let mut line = String::new();
            s.read_line(&mut line).await.ok()?;
            if line.trim_end() != want {
                return None;
            }
        }
        Some(s)
    };
    // Through Tor a connection may take most of this.
    tokio::time::timeout(Duration::from_secs(60), go).await.ok().flatten()
}

/// Dials `to` and talks; what came of it. A node that does not answer, or does not
/// carry, is left alone for a while.
async fn visit(app: &Arc<App>, to: Identity, role: Role) -> Option<Ended> {
    let ended = match dial(app, &to).await {
        Some(s) => Some(talk(app, s, role).await),
        None => None,
    };
    let rest = match ended {
        // One that was off a moment ago is often on the next, so not for long at first.
        None => app.missed(to, 1, 15),
        Some(e) if e.wrong => 60 * app.wait,
        // It says it carries: it has no room for a connection now.
        Some(e) if !e.carries && app.core().view.carriers.contains(&to) => 2 * app.wait,
        Some(e) if !e.carries => {
            // Of a large network where nobody known carries, not everybody is asked at once.
            tokio::time::sleep(Duration::from_millis(50 * app.wait)).await;
            app.missed(to, 4, 60)
        }
        Some(_) => {
            app.core().missed.remove(&to);
            return ended;
        }
    };
    app.core().down.insert(to, now() + rest);
    ended
}

/// The nodes this one may dial now: those that say they carry, and while none of
/// them answers, any other that says an address (its record may be older than its
/// module).
fn candidates(app: &App) -> Vec<Identity> {
    let c = app.core();
    let time = now();
    let up = |id: &&Identity| c.down.get(*id).is_none_or(|u| *u <= time);
    let carriers: Vec<Identity> = c.view.carriers.iter().filter(up).copied().collect();
    if carriers.is_empty() { c.view.reachable.iter().filter(up).copied().collect() } else { carriers }
}

fn draw(mut from: Vec<Identity>) -> Option<Identity> {
    (!from.is_empty()).then(|| from.swap_remove(usize::try_from(below(from.len() as u64)).unwrap_or(0)))
}

/// Since when each node that carried with this one is known: the file `peers`.
struct Peers {
    path: PathBuf,
    since: HashMap<Identity, u64>,
}

impl Peers {
    fn load(path: PathBuf) -> Self {
        let line = |l: &str| l.split_once(' ').and_then(|(id, at)| Some((Identity::parse(id)?, at.parse().ok()?)));
        let since = std::fs::read_to_string(&path).unwrap_or_default().lines().filter_map(line).collect();
        Self { path, since }
    }

    fn met(&mut self, id: Identity) {
        if self.since.contains_key(&id) || self.since.len() >= KNOWN_MOST {
            return;
        }
        self.since.insert(id, now());
        let text: String = self.since.iter().map(|(id, at)| format!("{} {at}\n", id.text())).collect();
        // Only the order of dialling is lost without it.
        let _ = crate::own::write_private(&self.path, text.as_bytes());
    }

    fn oldest(&self, of: &[Identity]) -> Option<Identity> {
        of.iter().filter_map(|id| self.since.get(id).map(|at| (*at, *id))).min_by_key(|(at, id)| (*at, id.0)).map(|(_, id)| id)
    }
}

/// Keeps the connections: one to the node known longest, the others to nodes drawn
/// at random and drawn anew about every hour, so that no one's choice of machines
/// comes to surround this one.
pub(crate) async fn links(app: Arc<App>) {
    let peers = Arc::new(Mutex::new(Peers::load(app.dir.join("peers"))));
    let open: Arc<Mutex<HashMap<Identity, bool>>> = Arc::default();
    let lock = |m: &Arc<Mutex<HashMap<Identity, bool>>>| m.lock().unwrap_or_else(PoisonError::into_inner).clone();
    loop {
        let held = lock(&open);
        if held.len() < LINKS {
            let free: Vec<Identity> = candidates(&app).into_iter().filter(|id| !held.contains_key(id)).collect();
            let old = if held.values().any(|old| *old) { None } else { peers.lock().unwrap_or_else(PoisonError::into_inner).oldest(&free) };
            if let Some(to) = old.or_else(|| draw(free)) {
                open.lock().unwrap_or_else(PoisonError::into_inner).insert(to, old.is_some());
                let (app, open, peers) = (app.clone(), open.clone(), peers.clone());
                tokio::spawn(async move {
                    let began = Instant::now();
                    let lasts = if old.is_some() { 24 * 60 * app.wait } else { 30 * app.wait + below(60 * app.wait) };
                    let went = tokio::time::timeout(Duration::from_secs(lasts), visit(&app, to, Role::Link(to))).await;
                    let long = began.elapsed() > Duration::from_secs(10);
                    if went.is_err() || went.is_ok_and(|e| e.is_some_and(|e| e.carries)) {
                        peers.lock().unwrap_or_else(PoisonError::into_inner).met(to);
                        if !long {
                            app.core().down.insert(to, now() + app.wait);
                        }
                    }
                    open.lock().unwrap_or_else(PoisonError::into_inner).remove(&to);
                });
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        }
        tokio::time::sleep(Duration::from_secs(app.wait.min(20)).max(Duration::from_secs(1))).await;
    }
}

/// Tells others of things held back, from now on.
fn show(app: &App, items: &[ItemId]) {
    let mut c = app.core();
    let shown = items.iter().filter(|i| c.store.show(i)).count();
    drop(c);
    if shown > 0 {
        app.grew();
    }
}

/// Hands `things` over to `goal` nodes drawn at random, each over a connection of
/// its own: two at once, then one every ten seconds. `on` hears how many hold them
/// and says whether to go on.
pub(crate) async fn publish(app: Arc<App>, things: Arc<Things>, goal: usize, on: impl Fn(&Arc<App>, usize) -> bool) {
    let ids: Vec<ItemId> = things.iter().map(|(class, bytes)| id(*class, bytes)).collect();
    let mut tried: HashSet<Identity> = HashSet::new();
    let (mut held, mut rest) = (0usize, 1u64);
    // Once one holds it, how long others are still looked for: one that was away
    // for a moment comes back, and the one that holds it may lie.
    let mut until: Option<Instant> = None;
    let (turns, pause) = if goal > 1 { (&app.hands, 200) } else { (&app.passes, 1000) };
    while on(&app, held) && held < goal {
        let Ok(turn) = turns.acquire().await else { return };
        let left: Vec<Identity> = candidates(&app).into_iter().filter(|id| !tried.contains(id)).collect();
        if left.is_empty() {
            drop(turn);
            if held > 0 {
                if Instant::now() > *until.get_or_insert_with(|| Instant::now() + Duration::from_secs(30 * app.wait)) {
                    // Every node there is has it, or did not take it.
                    return;
                }
                tokio::time::sleep(Duration::from_secs(app.wait.min(20))).await;
                continue;
            }
            // Nobody to dial: those who dial this node take it from its list.
            show(&app, &ids);
            tried.clear();
            tokio::time::sleep(Duration::from_secs(rest)).await;
            rest = (rest * 2).min(10 * app.wait);
            continue;
        }
        let Some(to) = Handing::begin(&app, left) else {
            drop(turn);
            tokio::time::sleep(Duration::from_millis(pause)).await;
            continue;
        };
        let ended = visit(&app, to.1, Role::Hand(to.1, things.clone())).await;
        // One that was not reached is tried again when it may be there (`down`).
        if ended.is_some_and(|e| e.carries) {
            tried.insert(to.1);
        }
        drop((to, turn));
        if ended.is_some_and(|e| e.kept == things.len()) {
            held += 1;
            if held >= 2 && held < goal {
                on(&app, held);
                tokio::time::sleep(Duration::from_secs(10.min(app.wait))).await;
            }
        }
    }
}

/// A node something is handed to now.
struct Handing(Arc<App>, Identity);

impl Handing {
    /// One drawn from `left` to which nothing is handed now.
    fn begin(app: &Arc<App>, left: Vec<Identity>) -> Option<Self> {
        let mut now = app.handing.lock().unwrap_or_else(PoisonError::into_inner);
        let to = draw(left.into_iter().filter(|id| !now.contains(id)).collect())?;
        now.insert(to);
        Some(Self(app.clone(), to))
    }
}

impl Drop for Handing {
    fn drop(&mut self) {
        self.0.handing.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.1);
    }
}

/// Hands on, to one more node, what another handed over to this one: so whoever is
/// handed a thing does not know whether it comes from its source. In a flood it is
/// only told to others a little later, like all that is held back.
pub(crate) fn relay(app: &Arc<App>, class: Class, bytes: Vec<u8>) {
    let Some(place) = app.relays.clone().try_acquire_owned().ok().filter(|_| app.spare()) else { return };
    let (app, until) = (app.clone(), Instant::now() + Duration::from_secs(4 * app.wait));
    tokio::spawn(async move {
        publish(app, Arc::new(vec![(class, bytes)]), 1, move |_, _| Instant::now() < until).await;
        drop(place);
    });
}
