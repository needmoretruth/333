//! The nodes this one carried with, and those that such nodes told it of
//! (spec/messages.md 7.2 and 7.5): in a network where everybody came a moment ago,
//! the address records that say who carries are hours away.
//!
//! What a node is told is a guess of that node's. So it is asked only of nodes this
//! one chose to dial, a few names of each a day, and a name told goes after those
//! this node knows by itself, wherever one of them is there.

use crate::core::Core;
use crate::core::now;
use crate::own::{below, write_private};
use n333_letter::{NEAR_MAX, day};
use n333_wire::Identity;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The most nodes remembered that this node knows by itself, and that it was told.
const MET_MOST: usize = 64;
const TOLD_MOST: usize = 32;
/// The most names taken from one node in a day.
const TELLS_MOST: usize = 4;
/// The most nodes remembered as having told one name.
const TELLERS: usize = 4;
/// How long a node is remembered without being reached.
const FORGET: u64 = 7 * 86_400;
/// How long after it was reached a node is told to others.
const FRESH: u64 = 86_400;

/// One node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Peer {
    /// When it first carried with this one; 0 when it never did.
    since: u64,
    /// When it last did, or when it was told.
    seen: u64,
    /// Who told of it.
    by: Vec<Identity>,
}

/// The file `peers`, and the address records told, a file each in `records`.
pub(crate) struct Peers {
    dir: PathBuf,
    all: BTreeMap<Identity, Peer>,
    /// The day, and how many names each node told in it.
    told: (u32, HashMap<Identity, usize>),
}

/// A node to dial, and of the nodes that told of it the one it is counted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Next {
    pub to: Identity,
    pub by: Option<Identity>,
}

/// What a node to dial is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum For {
    /// To stay connected with.
    Link,
    /// To hand something to.
    Hand,
}

fn line(p: (&Identity, &Peer)) -> String {
    let by: Vec<String> = p.1.by.iter().map(Identity::text).collect();
    format!("{} {} {} {}\n", p.0.text(), p.1.since, p.1.seen, if by.is_empty() { "-".into() } else { by.join(",") })
}

fn parse(line: &str) -> Option<(Identity, Peer)> {
    let mut words = line.split(' ');
    let id = Identity::parse(words.next()?)?;
    let (since, seen) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    Some((id, Peer { since, seen, by: words.next()?.split(',').filter_map(Identity::parse).take(TELLERS).collect() }))
}

impl Peers {
    pub(crate) fn load(dir: &Path) -> Self {
        let text = std::fs::read_to_string(dir.join("peers")).unwrap_or_default();
        Self { dir: dir.to_path_buf(), all: text.lines().filter_map(parse).take(MET_MOST + TOLD_MOST).collect(), told: (0, HashMap::new()) }
    }

    fn save(&self) {
        let text: String = self.all.iter().map(line).collect();
        // Without it only what was learned since is lost.
        let _ = write_private(&self.dir.join("peers"), text.as_bytes());
    }

    fn file(&self, id: &Identity) -> PathBuf {
        self.dir.join("records").join(id.text())
    }

    /// The address record of `id` as another node told it.
    pub(crate) fn record(&self, id: &Identity) -> Option<Vec<u8>> {
        self.all.contains_key(id).then(|| std::fs::read(self.file(id)).ok()).flatten()
    }

    /// Whether `id` carried with this node.
    pub(crate) fn met(&self, id: &Identity) -> bool {
        self.all.get(id).is_some_and(|p| p.since > 0)
    }

    fn drop_one(&mut self, id: &Identity) {
        self.all.remove(id);
        let _ = std::fs::remove_file(self.file(id));
    }

    /// Makes room for one more that was told, or that was not.
    fn room(&mut self, told: bool) -> bool {
        let most = if told { TOLD_MOST } else { MET_MOST };
        let of = |p: &Peer| p.by.is_empty() != told;
        if self.all.values().filter(|p| of(p)).count() < most {
            return true;
        }
        // One never reached goes first, then the one not reached for longest; of
        // those that are still there none makes room.
        let worst = self.all.iter().filter(|(_, p)| of(p) && (p.since == 0 || p.seen + FRESH < now())).min_by_key(|(_, p)| (p.since > 0, p.seen));
        let Some(worst) = worst.map(|(id, _)| *id) else { return false };
        self.drop_one(&worst);
        true
    }

    /// Notes that `id` carries with this node now.
    pub(crate) fn meet(&mut self, id: Identity) {
        let time = now();
        if !self.all.contains_key(&id) && !self.room(false) {
            return;
        }
        let p = self.all.entry(id).or_default();
        let old = p.seen;
        if p.since == 0 {
            p.since = time;
        } else if old + 3600 > time {
            return;
        }
        p.seen = time;
        self.save();
    }

    /// Whether to ask `teller` where `id` is, which it says it reached.
    pub(crate) fn hear(&mut self, teller: Identity, id: Identity) -> bool {
        if let Some(p) = self.all.get_mut(&id) {
            if !p.by.is_empty() && p.by.len() < TELLERS && !p.by.contains(&teller) {
                p.by.push(teller);
                self.save();
            }
            return false;
        }
        let today = day(now());
        if self.told.0 != today {
            self.told = (today, HashMap::new());
        }
        let n = self.told.1.entry(teller).or_insert(0);
        *n += 1;
        *n <= TELLS_MOST
    }

    /// Keeps `id`, told by `teller` with `record`, which holds.
    pub(crate) fn learn(&mut self, teller: Identity, id: Identity, record: &[u8]) {
        if self.all.contains_key(&id) || !self.room(true) {
            return;
        }
        let kept = std::fs::create_dir_all(self.dir.join("records")).and_then(|()| write_private(&self.file(&id), record));
        if kept.is_ok() {
            self.all.insert(id, Peer { since: 0, seen: now(), by: vec![teller] });
            self.save();
        }
    }

    /// Of `these`, the one this node has carried with for longest.
    fn oldest(&self, these: &[Identity]) -> Option<Identity> {
        these.iter().filter_map(|id| self.all.get(id).filter(|p| p.since > 0).map(|p| (p.since, *id))).min_by_key(|(at, id)| (*at, id.0)).map(|(_, id)| id)
    }

    /// Forgets those not reached for long.
    pub(crate) fn expire(&mut self) {
        let time = now();
        let gone: Vec<Identity> = self.all.iter().filter(|(_, p)| p.seen + FORGET < time).map(|(id, _)| *id).collect();
        if !gone.is_empty() {
            gone.iter().for_each(|id| self.drop_one(id));
            self.save();
        }
    }
}

fn draw(from: &[Identity]) -> Option<Identity> {
    from.get(usize::try_from(below(from.len() as u64)).ok()?).copied()
}

impl Core {
    /// Whether `id` carries, by its own record or because it did with this node.
    pub(crate) fn carries(&self, id: &Identity) -> bool {
        self.view.carriers.contains(id) || self.peers.met(id)
    }

    /// The nodes known to carry that were not told.
    fn carriers(&self) -> impl Iterator<Item = &Identity> {
        let met = self.peers.all.iter().filter(|(id, p)| p.since > 0 && self.view.reachable.contains(id)).map(|(id, _)| id);
        self.view.carriers.iter().chain(met.filter(|id| !self.view.carriers.contains(id)))
    }

    /// How many nodes are known to carry.
    pub(crate) fn carrying(&self) -> usize {
        self.carriers().count() + self.peers.all.iter().filter(|(id, p)| p.since > 0 && !self.view.reachable.contains(id)).count()
    }

    /// A node to dial that is not `out`: one that this node knows to carry (for a
    /// connection to keep, the one known for longest when `old`); else one it was
    /// told of; else any that says an address, for its record may be older than its
    /// module. `used` are the nodes one of whose names serves already: a second
    /// connection goes to a name that was told only when there is nobody else, and
    /// then to another's.
    pub(crate) fn next(&self, what: For, old: bool, out: impl Fn(&Identity) -> bool, used: &HashSet<Identity>) -> Option<Next> {
        let time = now();
        let up = |id: &&Identity| !out(id) && self.down.get(*id).is_none_or(|u| *u <= time);
        let own: Vec<Identity> = self.carriers().filter(up).copied().collect();
        if let Some(to) = if old { self.peers.oldest(&own) } else { None }.or_else(|| draw(&own)) {
            return Some(Next { to, by: None });
        }
        let told = |again: bool| {
            let these = self.peers.all.iter().filter(|(id, p)| !p.by.is_empty() && !self.view.reachable.contains(id) && up(id));
            let by = |p: &Peer| p.by.iter().find(|t| !used.contains(t)).or_else(|| p.by.first().filter(|_| again)).copied();
            let mut these: Vec<Next> = these.filter_map(|(id, p)| Some(Next { to: *id, by: Some(by(p)?) })).collect();
            (!these.is_empty()).then(|| these.swap_remove(usize::try_from(below(these.len() as u64)).unwrap_or(0)))
        };
        let any = || {
            let these: Vec<Identity> = self.view.reachable.iter().filter(up).copied().collect();
            draw(&these).map(|to| Next { to, by: None })
        };
        match what {
            For::Link if used.is_empty() => told(false).or_else(any),
            For::Link => any().or_else(|| told(false)),
            // What is handed over is with this node as well: no harm in giving it to all.
            For::Hand => told(false).or_else(|| told(true)).or_else(any),
        }
    }

    /// What this node tells one that dialled it: nodes it reached itself within a
    /// day, those it knows by itself first, and none of `said`.
    pub(crate) fn near(&self, said: &HashSet<Identity>) -> Vec<Identity> {
        let time = now();
        let mut these: Vec<(bool, u64, Identity)> = (self.peers.all.iter())
            .filter(|(id, p)| p.since > 0 && p.seen + FRESH > time && !said.contains(id))
            .map(|(id, _)| (!self.view.reachable.contains(id), below(u64::MAX), *id))
            .collect();
        these.sort_unstable();
        these.into_iter().take(NEAR_MAX.saturating_sub(said.len())).map(|(_, _, id)| id).collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::core::App;

    fn id(n: u8) -> Identity {
        Identity([n; 32])
    }

    /// A module with nothing beside it that knows `own` to say an address.
    fn app(name: &str, own: &[u8]) -> std::sync::Arc<App> {
        let dir = std::env::temp_dir().join(format!("n333-peers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::open(dir.join("node"), dir.join("mail"), 60).unwrap();
        app.core().view.reachable = own.iter().map(|n| id(*n)).collect();
        app
    }

    fn next(c: &Core, what: For, out: &[Identity], used: &[Identity]) -> Option<Next> {
        c.next(what, false, |i| out.contains(i), &used.iter().copied().collect())
    }

    #[test]
    fn one_that_tells_many_names_fills_no_place() {
        let app = app("many", &[1, 9]);
        let mut c = app.core();
        // 1 carries, and tells of thirty nodes: its own machines.
        c.peers.meet(id(1));
        let asked: Vec<u8> = (30..60).filter(|n| c.peers.hear(id(1), id(*n))).collect();
        assert_eq!(asked.len(), TELLS_MOST);
        asked.iter().for_each(|n| c.peers.learn(id(1), id(*n), b"record"));
        // The one it knows by itself comes first, however many were told.
        assert!((0..50).all(|_| next(&c, For::Link, &[], &[]) == Some(Next { to: id(1), by: None })));
        let told = next(&c, For::Link, &[id(1)], &[]).unwrap();
        assert_eq!(told.by, Some(id(1)));
        // Then any node that says an address, and never two names of one teller.
        assert_eq!(next(&c, For::Link, &[id(1), told.to], &[id(1)]), Some(Next { to: id(9), by: None }));
        assert_eq!(next(&c, For::Link, &[id(1), told.to, id(9)], &[id(1)]), None);
        // Another node tells the same name: it may serve for that one.
        let same = *c.peers.all.keys().find(|k| c.peers.all[*k].since == 0 && **k != told.to).unwrap();
        assert!(!c.peers.hear(id(2), same), "its record is here");
        assert_eq!(next(&c, For::Link, &[id(1), told.to, id(9)], &[id(1)]), Some(Next { to: same, by: Some(id(2)) }));
        // More tellers than there is room for: a name never reached goes.
        for t in 100..140 {
            assert!(c.peers.hear(id(t), id(t + 100)));
            c.peers.learn(id(t), id(t + 100), b"record");
        }
        assert_eq!(c.peers.all.values().filter(|p| !p.by.is_empty()).count(), TOLD_MOST);
        assert_eq!(std::fs::read_dir(app.dir.join("records")).unwrap().count(), TOLD_MOST);
        assert!(c.peers.met(&id(1)));
        drop(c);
        let _ = std::fs::remove_dir_all(app.dir.parent().unwrap());
    }

    #[test]
    fn what_was_learned_is_there_after_a_restart_and_only_what_was_reached_is_told() {
        let app = app("again", &[1]);
        let mut c = app.core();
        c.peers.meet(id(1));
        for n in [7, 8] {
            assert!(c.peers.hear(id(1), id(n)));
            c.peers.learn(id(1), id(n), &[n; 9]);
        }
        assert_eq!(c.near(&HashSet::new()), [id(1)], "nothing it only heard");
        c.peers.meet(id(7));
        assert_eq!(c.near(&HashSet::new()), [id(1), id(7)], "the ones known by itself first");
        assert_eq!(c.near(&HashSet::from([id(1)])), [id(7)]);
        let again = Peers::load(&app.dir);
        assert_eq!((again.all.clone(), again.record(&id(7))), (c.peers.all.clone(), Some(vec![7; 9])));
        // Once its own record is here it is a node like any other.
        c.view.reachable.insert(id(7));
        assert_eq!(next(&c, For::Link, &[id(1)], &[id(1)]), Some(Next { to: id(7), by: None }));
        drop(c);
        let _ = std::fs::remove_dir_all(app.dir.parent().unwrap());
    }

    #[test]
    fn one_that_was_off_is_dialled_again_within_a_part_of_that_and_when_another_dials_this_node() {
        let app = app("stir", &[1, 2]);
        assert_eq!(app.missed(id(1), 3, (30, 900)), 30);
        let ago = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(600)).unwrap();
        app.core().missed.insert(id(1), ago);
        assert_eq!(app.missed(id(1), 3, (30, 900)), 200);
        assert_eq!(app.missed(id(1), 3, (30, 60)), 60);
        // 2 said what no honest node says: it stays alone.
        app.core().down.extend([(id(1), u64::MAX), (id(2), u64::MAX)]);
        app.stir();
        assert_eq!(app.core().down.keys().copied().collect::<Vec<_>>(), [id(2)]);
        // Whoever dials again and again makes this node dial no more often.
        app.core().down.insert(id(1), u64::MAX);
        app.stir();
        assert_eq!(app.core().down.len(), 2);
        assert_eq!(app.core().stir.times, 1);
        app.reached(id(1));
        assert_eq!(app.core().stir.times, 0);
        let _ = std::fs::remove_dir_all(app.dir.parent().unwrap());
    }
}
