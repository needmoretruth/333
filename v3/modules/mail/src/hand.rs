//! Whom this node dials (spec/messages.md 6 and 7.2): the connections it keeps to
//! carry together with others, and the short ones by which it hands a thing over.

use crate::core::{App, now};
use crate::own::below;
use crate::peers::{For, Next};
use crate::talk::{Ended, Role, Things, talk};
use n333_letter::{Class, ItemId, id};
use n333_run_std::Home;
use n333_run_std::control::{API_VERSION, Client, connect};
use n333_wire::Identity;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;

/// The connections this node keeps.
const LINKS: usize = 3;
/// How many nodes hold a thing before this one stops handing it over.
pub(crate) const HELD: usize = 3;
/// Seconds a node that was not reached is left alone at first, and at most: one that
/// was off a moment ago is often on the next. One this node was told of and never
/// reached may be nowhere, so it is left alone for longer in the end.
const AWAY: (u64, u64) = (30, 900);
const NOWHERE: (u64, u64) = (30, 4 * 3600);
/// While this node is connected with nobody, it is likely the one that is off the
/// network, and all of them are there when it is back.
const ALONE: (u64, u64) = (30, 60);
/// The same for a node that does not say it carries: its module may be starting, and
/// what it starts later its record says within a round.
const CARRIES_NOT: (u64, u64) = (15, 333 * 60);

/// Dials `to` through the node.
async fn dial(app: &App, to: &Identity) -> Option<BufReader<Client>> {
    // One told by another node is dialled by the record that came with it.
    let record = {
        let c = app.core();
        if c.view.reachable.contains(to) { None } else { c.peers.record(to) }
    };
    let ask = match record {
        Some(r) => format!("carry {} {}\n", to.text(), n333_wire::hex::encode(&r)),
        None => format!("carry {}\n", to.text()),
    };
    let go = async {
        let mut s = BufReader::new(connect(&Home::new(app.node.clone()).control()).await?);
        s.write_all(ask.as_bytes()).await.ok()?;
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
    let began = Instant::now();
    let ended = match dial(app, &to).await {
        Some(s) => Some(talk(app, s, role).await),
        None => None,
    };
    let (known, away) = {
        let c = app.core();
        let own = c.view.reachable.contains(&to) || c.peers.met(&to);
        let away = match c.links.is_empty() {
            _ if !own => NOWHERE,
            true => ALONE,
            false => AWAY,
        };
        (c.carries(&to), away)
    };
    let rest = match ended {
        None => app.missed(to, 3, away),
        Some(e) if e.wrong => app.scaled(3600),
        Some(e) if e.carries => return ended,
        // It carries: it has no room for a connection now, or its module starts.
        Some(_) if known => app.scaled(60),
        Some(_) => {
            // Of a large network where nobody known carries, not everybody is asked at once.
            if app.core().view.reachable.len() > crate::FEW {
                tokio::time::sleep(Duration::from_millis(50 * app.wait)).await;
            }
            app.missed(to, 1, CARRIES_NOT)
        }
    };
    let mut c = app.core();
    // It may have been the one that dialled this node while this went on.
    let again = c.missed.contains_key(&to) && c.stir.last.is_some_and(|at| at > began);
    let rest = if again { 0 } else { rest };
    c.down.insert(to, now() + rest);
    drop(c);
    ended
}

/// The connections this node keeps now, by node: whether it is the one known for
/// longest, and who told of it.
type Kept = Arc<Mutex<HashMap<Identity, (bool, Option<Identity>)>>>;

/// Keeps the connections: one to the node known longest, the others to nodes drawn
/// at random and drawn anew about every hour, so that no one's choice of machines
/// comes to surround this one. One to a node it was only told of ends sooner.
pub(crate) async fn links(app: Arc<App>) {
    let kept = Kept::default();
    loop {
        let held = kept.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let old = !held.values().any(|(old, _)| *old);
        let used: HashSet<Identity> = held.values().filter_map(|(_, by)| *by).collect();
        let next = if held.len() < LINKS { app.core().next(For::Link, old, |id| held.contains_key(id), &used) } else { None };
        let Some(Next { to, by }) = next else {
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        };
        let old = old && by.is_none() && app.core().peers.met(&to);
        kept.lock().unwrap_or_else(PoisonError::into_inner).insert(to, (old, by));
        let (app, kept) = (app.clone(), kept.clone());
        tokio::spawn(async move {
            let began = Instant::now();
            let lasts = match (old, by) {
                (true, _) => 24 * 60 * app.wait,
                (false, None) => 30 * app.wait + below(60 * app.wait),
                (false, Some(_)) => 10 * app.wait + below(20 * app.wait),
            };
            let went = tokio::time::timeout(Duration::from_secs(lasts), visit(&app, to, Role::Link(to))).await;
            // One that ends at once is not dialled again at once.
            if went.is_ok_and(|e| e.is_some_and(|e| e.carries && !e.wrong)) && began.elapsed() < Duration::from_secs(10) {
                app.core().down.insert(to, now() + app.wait);
            }
            kept.lock().unwrap_or_else(PoisonError::into_inner).remove(&to);
        });
        tokio::time::sleep(Duration::from_millis(200)).await;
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

/// Who holds what is handed over.
#[derive(Default)]
struct Holders {
    /// Nodes that have it, or did not take it.
    tried: HashSet<Identity>,
    /// How many hold it that this node knows by itself, and who told of the others:
    /// however many names one node told, they are one holder.
    own: usize,
    told: HashSet<Identity>,
}

impl Holders {
    fn count(&self) -> usize {
        self.own + self.told.len()
    }

    /// Notes what came of a visit; whether there is a holder more.
    fn note(&mut self, Next { to, by }: Next, ended: Option<Ended>, whole: usize) -> bool {
        let before = self.count();
        let Some(e) = ended.filter(|e| e.carries) else { return false };
        // One that was not reached is tried again when it may be there (`down`).
        self.tried.insert(to);
        if e.kept == whole {
            match by {
                Some(t) => drop(self.told.insert(t)),
                None => self.own += 1,
            }
        }
        self.count() > before
    }
}

/// Hands `things` over to `goal` nodes drawn at random, each over a connection of
/// its own: two at once, so that one that is off holds nobody up, then one every ten
/// seconds. `on` hears how many hold them and says whether to go on.
pub(crate) async fn publish(app: Arc<App>, things: Arc<Things>, goal: usize, on: impl Fn(&Arc<App>, usize) -> bool) {
    let ids: Vec<ItemId> = things.iter().map(|(class, bytes)| id(*class, bytes)).collect();
    let mut holders = Holders::default();
    let mut rest = 1u64;
    // Once one holds it, how long others are still looked for: one that was away
    // for a moment comes back, and the one that holds it may lie.
    let mut until: Option<Instant> = None;
    let (turns, pause) = if goal > 1 { (&app.hands, 200) } else { (&app.passes, 1000) };
    let mut out: JoinSet<(Next, Option<Ended>)> = JoinSet::new();
    while on(&app, holders.count()) && holders.count() < goal {
        let most = if goal > 1 && holders.count() < 2 { 2 } else { 1 };
        let way = if out.len() < most { Handing::begin(&app, turns, &holders).await } else { Way::Busy };
        let idle = match way {
            Way::To(to) => {
                let (app, things) = (app.clone(), things.clone());
                out.spawn(async move {
                    let ended = visit(&app, to.to.to, Role::Hand(to.to.to, things)).await;
                    // Until here, the whole of it: the turn, and nothing else to that node.
                    let next = to.to;
                    drop(to);
                    (next, ended)
                });
                continue;
            }
            // While one is slow to answer, another may have come up.
            _ if !out.is_empty() => {
                if let Ok(Some(Ok((to, ended)))) = tokio::time::timeout(Duration::from_secs(2), out.join_next()).await
                    && holders.note(to, ended, things.len())
                    && (2..goal).contains(&holders.count())
                {
                    on(&app, holders.count());
                    tokio::time::sleep(Duration::from_secs(10.min(app.wait))).await;
                }
                continue;
            }
            Way::Busy => Duration::from_millis(pause),
            // Every node there is has it, or did not take it.
            Way::None if until.is_some_and(|u| Instant::now() > u) => return,
            Way::None if holders.count() > 0 => {
                until.get_or_insert_with(|| Instant::now() + Duration::from_secs(30 * app.wait));
                Duration::from_secs(app.wait.min(20))
            }
            Way::None => {
                // Nobody to dial: those who dial this node take it from its list.
                show(&app, &ids);
                holders.tried.clear();
                rest = (rest * 2).min(app.wait.min(20));
                Duration::from_secs(rest)
            }
        };
        tokio::time::sleep(idle).await;
    }
    // Whoever is being handed it still gets it.
    while out.join_next().await.is_some() {}
}

/// Whom to hand something to next.
enum Way {
    To(Handing),
    /// Something else is on its way to each there is.
    Busy,
    None,
}

/// A node something is handed to now, and the turn that takes.
struct Handing {
    app: Arc<App>,
    to: Next,
    _turn: OwnedSemaphorePermit,
}

impl Handing {
    /// One that did not have it, and to which nothing else is handed now.
    async fn begin(app: &Arc<App>, turns: &Arc<Semaphore>, holders: &Holders) -> Way {
        let Ok(turn) = turns.clone().acquire_owned().await else { return Way::Busy };
        let mut busy = app.handing.lock().unwrap_or_else(PoisonError::into_inner);
        let c = app.core();
        let next = |busy: &HashSet<Identity>| c.next(For::Hand, false, |id| holders.tried.contains(id) || busy.contains(id), &holders.told);
        match next(&busy) {
            Some(to) => {
                busy.insert(to.to);
                Way::To(Self { app: app.clone(), to, _turn: turn })
            }
            None if next(&HashSet::new()).is_some() => Way::Busy,
            None => Way::None,
        }
    }
}

impl Drop for Handing {
    fn drop(&mut self) {
        self.app.handing.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.to.to);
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
