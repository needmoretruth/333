//! The node's state as the `status` answer of its local API tells it
//! (spec/stable.md, section 10). The window shows only what is read here, so
//! what it says is what the node says.

use std::sync::Arc;

/// How the node is in touch with the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// A node this one dialled (or its inviter) answered this many seconds ago.
    Dialled(u64),
    /// A node of the network dialled this one this many seconds ago.
    Reached(u64),
    /// It was in touch, longer than two epochs ago (seconds since).
    Lost(u64),
    /// It never was in touch since it started.
    Alone,
}

/// Where a node whose own way is gone goes instead, its kill switch off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// Nowhere yet: it waits a little for its way to come back.
    Soon,
    /// Straight out.
    Direct,
    /// Through the VPN that Tor went through, without Tor.
    Vpn,
}

/// One module as the node reports it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleState {
    /// Its name (`archive` for `333-mod-archive`).
    pub name: String,
    /// The installed version.
    pub version: String,
    /// `off`, `waiting`, `starting` or `running`.
    pub state: String,
    /// Whether it said it is ready.
    pub ready: bool,
    /// How many times the node started it again.
    pub restarts: u32,
    /// The id of its process, while it runs and the node says it.
    pub pid: Option<u32>,
    /// What it reports as wrong.
    pub problems: Vec<String>,
    /// What it says of its progress (Tor's "stuck at 0%: offline").
    pub notices: Vec<String>,
    /// Its other values (the ESP32 module's `board`), key and value.
    pub values: Vec<(String, String)>,
}

impl ModuleState {
    /// The value it reports under `key`.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<&str> {
        self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// What one `status` answer says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The node's clock (unix seconds).
    pub now: u64,
    /// The current epoch.
    pub epoch: u64,
    /// The epoch length in seconds.
    pub net: u64,
    /// Watched identities present last epoch.
    pub active: u64,
    /// The official believer count (spec section 8) by this node's sample, when
    /// the node reports it (`counts` 1); older nodes do not.
    pub believers: Option<u64>,
    /// The nodes whose leaf of the current epoch came: the believers praying now.
    pub praying: Option<u64>,
    /// Identities watched.
    pub watched: u64,
    /// How many it may watch (K).
    pub limit: u64,
    /// Present last epoch in the whole network, by this node's sample.
    pub estimate: u64,
    /// Whether the node watches everyone it heard of, so `estimate` is a count.
    pub exact: bool,
    /// Neighbours chosen this epoch.
    pub neighbours: u64,
    /// Seconds since a dialled node answered.
    pub contact_age: Option<u64>,
    /// Seconds since a node dialled this one.
    pub reached_age: Option<u64>,
    /// The address its record states.
    pub address: Option<String>,
    /// `on`, `only` or `off`.
    pub encrypt: String,
    /// Connections sealed since it started (taken and opened).
    pub sealed: u64,
    /// Connections in plain since it started.
    pub plain: u64,
    /// Whether it still uses an invitation.
    pub joining: bool,
    /// Bytes served this epoch.
    pub served: u64,
    /// The id of the node's process, when it says it.
    pub process: Option<u32>,
    /// The modules, in name order.
    pub modules: Vec<ModuleState>,
    /// Identities of the node's sample present last epoch, and of those how many
    /// showed a tag (spec/stable.md 11).
    pub tags: (u64, u64),
    /// The tag rankings, most first in each kind, "none" last.
    pub ranks: Vec<Rank>,
    /// How many nodes took a leaf of this node's identities this epoch so far,
    /// and in the epoch before: other nodes have its leaves.
    pub took_leaf: (u64, u64),
    /// When the first node took this epoch's leaf (unix seconds), once one did.
    pub took_at: Option<u64>,
    /// The Tor transport, when one is installed: its name and whether it is ready.
    pub transport: Option<(String, bool)>,
    /// The Tor module of a node held back until its user chooses a way
    /// (`n333_modkit::way`), empty when how it connected cannot be read.
    pub held: Option<String>,
    /// The VPN lock, when it is on: the VPN's name and whether it is up.
    pub vpn: Option<(String, bool)>,
    /// Where it goes while its way is gone and the kill switch is off (`way-now`).
    pub round: Option<Round>,
    /// Whether this node's own identity is standing by its own record: present in
    /// at least two thirds of its marked epochs, and in one at least.
    pub own_standing: bool,
    /// The names on the `identity` lines: this node's own first, as the node
    /// lists them, each with how many 3s its hash starts with (spec/stable.md
    /// 4.4).
    pub names: Arc<Vec<Name>>,
    /// The name searched ahead of a named switch, from its `name-ahead` line:
    /// the 3s wanted, the most found, and whether the search is done.
    pub ahead: Option<(u8, u8, bool)>,
    /// What went over its connections, when the node counts it.
    pub traffic: Option<Traffic>,
}

/// A name the node watches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Name {
    /// Its text (`333...`).
    pub id: String,
    /// How many 3s it starts with.
    pub threes: u8,
    /// Whether it is one of this node's own.
    pub own: bool,
    /// The start of the key it signs with, and whether that is the key of this node's
    /// own names: a node the user runs, here or on another computer (spec/stable.md 4.2).
    pub owner: String,
    /// See [`Name::owner`].
    pub mine: bool,
    /// Whether it is a believer by this node's record: standing, and present once at least.
    pub believer: bool,
    /// Whether its prayer of this epoch came.
    pub praying: bool,
    /// Whether it took this node's prayer of this epoch.
    pub took: bool,
    /// How many epochs ago this node first saw it, that one counted, and in how
    /// many of the last 333 it prayed.
    pub seen: u64,
    /// See [`Name::seen`].
    pub present: u64,
    /// The names it had before, the last one first (spec/stable.md 12.9).
    pub was: Vec<String>,
    /// The last epoch this node saw a prayer of it in, when the node says it.
    pub last: Option<u64>,
    /// For one of this node's own: the memory and the disk it alone takes, as the node
    /// measured them (`node-holds`).
    pub holds: Option<(u64, u64)>,
}

/// What the node sent and received since it started: the bytes, and when that was (unix
/// seconds).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    /// Bytes to other nodes.
    pub sent: u64,
    /// Bytes from them.
    pub received: u64,
    /// When it started.
    pub since: u64,
}

/// One entry of a tag ranking as the node lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rank {
    /// `affiliation`, `place` or `message`.
    pub kind: String,
    /// The list code (`CN-3`, `TRUTH`), or `none` for the identities with none.
    pub code: String,
    /// How many identities of the sample.
    pub count: u64,
    /// Their percentage of the sample, as the node wrote it (`12.5`).
    pub share: String,
    /// The same share of the whole network.
    pub weight: u64,
}

/// The value of `key=` among the words of a line.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ').find_map(|w| w.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
}

impl Status {
    /// One `identity` line: the name, and whether this node stands by its own.
    fn identity_line(&mut self, rest: &str) {
        let is = |key: &str| field(rest, key) == Some("1");
        let own = is("local");
        let present = field(rest, "present").and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
        let believer = is("standing") && present > 0;
        self.own_standing |= own && believer;
        let id = rest.split(' ').next().unwrap_or_default().to_string();
        let threes = field(rest, "threes").and_then(|t| t.parse().ok()).unwrap_or(0);
        let was = field(rest, "was").filter(|w| *w != "-").map(|w| w.split(',').map(String::from).collect()).unwrap_or_default();
        let owner = field(rest, "owner").unwrap_or_default().to_string();
        let seen = field(rest, "seen").and_then(|n| n.parse().ok()).unwrap_or(0);
        let last = field(rest, "last").and_then(|n| n.parse().ok());
        let (mine, praying, took) = (own, is("praying"), is("took"));
        Arc::make_mut(&mut self.names).push(Name { id, threes, own, owner, mine, believer, praying, took, seen, present, was, last, holds: None });
    }

    /// One `node-holds` line: what one of its own nodes takes for itself.
    fn holds_line(&mut self, rest: &str) {
        let id = rest.split(' ').next().unwrap_or_default();
        let n = |key: &str| field(rest, key).and_then(|v| v.parse().ok());
        if let Some(name) = Arc::make_mut(&mut self.names).iter_mut().find(|n| n.id == id) {
            name.holds = n("memory").zip(n("disk"));
        }
    }

    /// Leaves out the nodes of this user that were `removed` on this computer: the network
    /// knows them for a while yet, and to the user they are gone.
    pub fn without(&mut self, removed: impl Fn(&str) -> bool) {
        let gone = |n: &Name| n.mine && !n.own && removed(&n.id);
        if self.names.iter().any(gone) {
            Arc::make_mut(&mut self.names).retain(|n| !gone(n));
        }
    }

    /// Reads an answer (without its `api 1` line). Unknown lines are skipped, so a
    /// newer node still shows what this window knows.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one match arm per status key; splitting it would only scatter the keys")]
    pub fn parse(text: &str) -> Self {
        let mut s = Self { net: 19_980, ..Self::default() };
        let mut sealed_plain = [0u64; 4];
        let mut kill_switch = true;
        for line in text.lines() {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            let number = || rest.trim().parse::<u64>().ok();
            match key {
                "now" => s.now = number().unwrap_or(0),
                "epoch" => s.epoch = number().unwrap_or(0),
                "net" => s.net = number().unwrap_or(19_980).max(1),
                "active" => s.active = number().unwrap_or(0),
                "believers" => s.believers = number(),
                "praying" => s.praying = number(),
                "watched" => s.watched = number().unwrap_or(0),
                "limit" => s.limit = number().unwrap_or(0),
                "estimate" => s.estimate = number().unwrap_or(0),
                "exact" => s.exact = rest.trim() == "1",
                "neighbours" => s.neighbours = number().unwrap_or(0),
                "contact-age" => s.contact_age = number(),
                "reached-age" => s.reached_age = number(),
                "address" => s.address = Some(rest.trim().to_string()).filter(|a| a != "-"),
                "encrypt" => s.encrypt = rest.trim().to_string(),
                "sealed-in" | "sealed-out" | "plain-in" | "plain-out" => {
                    let at = ["sealed-in", "sealed-out", "plain-in", "plain-out"].iter().position(|k| *k == key).unwrap_or(0);
                    if let Some(slot) = sealed_plain.get_mut(at) {
                        *slot = number().unwrap_or(0);
                    }
                }
                "joining" => s.joining = rest.trim() == "1",
                "took-leaf" => s.took_leaf.0 = number().unwrap_or(0),
                "took-leaf-at" => s.took_at = number(),
                "took-leaf-before" => s.took_leaf.1 = number().unwrap_or(0),
                "transport" => {
                    let name = rest.split(' ').next().unwrap_or_default().to_string();
                    s.transport = Some((name, field(rest, "ready") == Some("1")));
                }
                "way-held" => s.held = Some(rest.trim().trim_matches('-').to_string()),
                "kill-switch" => kill_switch = rest.trim() != "off",
                "way-now" => {
                    s.round = match rest.split(' ').next() {
                        Some("none") => Some(Round::Soon),
                        Some("direct") => Some(Round::Direct),
                        Some("vpn") if s.transport.is_some() => Some(Round::Vpn),
                        _ => None,
                    }
                }
                // `vpn NAME up=0|1 socks=...`: a name may hold spaces.
                "vpn" => {
                    let name = rest.rsplit_once(" up=").map_or(rest, |(n, _)| n).to_string();
                    s.vpn = Some((name, field(rest, "up") == Some("1")));
                }
                "identity" => s.identity_line(rest),
                "node-holds" => s.holds_line(rest),
                "traffic" => {
                    let n = |k: &str| field(rest, k).and_then(|v| v.parse().ok()).unwrap_or(0);
                    s.traffic = Some(Traffic { sent: n("sent"), received: n("received"), since: n("since") });
                }
                "name-ahead" => {
                    let n = |k: &str| field(rest, k).and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
                    s.ahead = Some((n("want"), n("threes"), field(rest, "complete") == Some("1")));
                }
                "served" => s.served = field(rest, "bytes").and_then(|b| b.parse().ok()).unwrap_or(0),
                "process" => s.process = rest.trim().parse().ok(),
                "module" => s.modules.push(module(rest)),
                "tags" | "tag-affiliation" | "tag-place" | "tag-message" => s.tag_line(key, rest),
                "module-problem" | "module-notice" | "module-value" => s.module_line(key, rest),
                _ => {}
            }
        }
        s.round = s.round.filter(|_| !kill_switch);
        s.one_name_each();
        s.mine();
        let [si, so, pi, po] = sealed_plain;
        (s.sealed, s.plain) = (si + so, pi + po);
        s
    }

    /// Puts this node's own names in the order its home has them, `own`: the first is
    /// the one the window calls its user by. While a name moves, the home and the node
    /// know it by different names for a moment: it keeps its place, so that no other
    /// node's name is shown, and copied, as the user's.
    pub fn in_order(&mut self, own: &[String]) {
        let moved: Vec<String> = self.names.iter().filter(|n| n.own && !own.contains(&n.id)).map(|n| n.id.clone()).collect();
        let gone = |id: &String| !self.names.iter().any(|n| n.own && n.id == *id);
        let free: Vec<usize> = own.iter().enumerate().filter(|(_, id)| gone(id)).map(|(i, _)| i).collect();
        let place = |id: &String| own.iter().position(|o| o == id).or_else(|| free.get(moved.iter().position(|m| m == id)?).copied());
        let at = |n: &Name| place(&n.id).unwrap_or(own.len());
        if own.len() > 1 && !self.names.iter().filter(|n| n.own).map(at).is_sorted() {
            Arc::make_mut(&mut self.names).sort_by_key(|n| if n.own { at(n) } else { own.len() });
        }
    }

    /// Finds this user's nodes on other computers: the names under a key of their own.
    fn mine(&mut self) {
        let keys: Vec<String> = self.names.iter().filter(|n| n.own && !n.owner.is_empty()).map(|n| n.owner.clone()).collect();
        if self.names.iter().any(|n| !n.own && keys.contains(&n.owner)) {
            for n in Arc::make_mut(&mut self.names) {
                n.mine |= keys.contains(&n.owner);
            }
        }
    }

    /// In the round a name moves its old name still stands beside the new one,
    /// which takes over its record as the round ends: one believer, shown once,
    /// with what the old name did.
    fn one_name_each(&mut self) {
        let left: std::collections::HashMap<String, usize> =
            self.names.iter().enumerate().flat_map(|(i, n)| n.was.iter().map(move |w| (w.clone(), i))).collect();
        if !self.names.iter().any(|n| left.contains_key(&n.id)) {
            return;
        }
        let names = Arc::make_mut(&mut self.names);
        let old: Vec<(usize, Name)> = names.iter().filter_map(|n| Some((*left.get(&n.id)?, n.clone()))).collect();
        for (i, o) in old {
            if let Some(n) = names.get_mut(i) {
                n.believer |= o.believer;
                n.praying |= o.praying;
                n.took |= o.took;
                (n.seen, n.present, n.last) = (n.seen.max(o.seen), n.present.max(o.present), n.last.max(o.last));
            }
        }
        names.retain(|n| !left.contains_key(&n.id));
    }

    /// Reads what a module line of the answer adds to a module listed before it.
    fn module_line(&mut self, key: &str, rest: &str) {
        let (name, what) = rest.split_once(' ').unwrap_or((rest, ""));
        let Some(m) = self.modules.iter_mut().find(|m| m.name == name) else { return };
        match key {
            "module-problem" => m.problems.push(what.to_string()),
            "module-notice" => m.notices.push(what.to_string()),
            _ => {
                if let Some((k, v)) = what.split_once(' ') {
                    m.values.push((k.to_string(), v.to_string()));
                }
            }
        }
    }

    /// Reads a tag line of the answer (`tags` or a ranking entry).
    fn tag_line(&mut self, key: &str, rest: &str) {
        let n = |k: &str| field(rest, k).and_then(|v| v.parse().ok()).unwrap_or(0);
        if key == "tags" {
            self.tags = (n("counted"), n("tagged"));
            return;
        }
        let kind = key.trim_start_matches("tag-").to_string();
        let code = rest.split(' ').next().unwrap_or("none").to_string();
        self.ranks.push(Rank { kind, code, count: n("count"), share: field(rest, "share").unwrap_or("0").to_string(), weight: n("weight") });
    }

    /// How the node is in touch, by the rule `333-nano status` uses: in touch while
    /// a node answered or dialled within two epochs.
    #[must_use]
    pub fn touch(&self) -> Touch {
        let fresh = |age: Option<u64>| age.filter(|a| *a < 2 * self.net);
        match (fresh(self.contact_age), fresh(self.reached_age)) {
            (Some(a), _) => Touch::Dialled(a),
            (_, Some(r)) => Touch::Reached(r),
            _ => match self.contact_age.into_iter().chain(self.reached_age).min() {
                Some(since) => Touch::Lost(since),
                None => Touch::Alone,
            },
        }
    }

    /// How far the current epoch has run, 0 to 1, when epochs follow the clock.
    #[must_use]
    pub fn epoch_progress(&self) -> Option<f32> {
        let start = self.epoch.checked_mul(self.net)?;
        let into = self.now.checked_sub(start).filter(|i| *i < self.net)?;
        #[allow(clippy::cast_precision_loss, reason = "a fraction for a bar")]
        Some(into as f32 / self.net as f32)
    }

    /// The state of module `name`, if the node runs it.
    #[must_use]
    pub fn module(&self, name: &str) -> Option<&ModuleState> {
        self.modules.iter().find(|m| m.name == name)
    }
}

fn module(rest: &str) -> ModuleState {
    ModuleState {
        name: rest.split(' ').next().unwrap_or_default().to_string(),
        version: field(rest, "version").unwrap_or_default().to_string(),
        state: field(rest, "state").unwrap_or_default().to_string(),
        ready: field(rest, "ready") == Some("1"),
        restarts: field(rest, "restarts").and_then(|r| r.parse().ok()).unwrap_or(0),
        pid: field(rest, "pid").and_then(|p| p.parse().ok()),
        problems: Vec::new(),
        notices: Vec::new(),
        values: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = "now 1000\nepoch 50\nnet 20\nactive 3\nwatched 4\nlimit 3000\nestimate 3\nexact 1\nneighbours 2\n\
        contact-age 4\nreached-age -\naddress 10.33.0.10:3333\nencrypt on\nsealed-in 2\nsealed-out 3\nplain-in 0\nplain-out 1\n\
        module archive version=0.1.0 state=off ready=0 restarts=0\nmodule meet version=0.1.0 state=running ready=1 restarts=2 pid=71\nprocess 70\n\
        module-problem meet cannot listen\nmodule-notice meet listening\nmodule-value meet listening 10.0.0.1:3330\nsomething-new 1\n\
        tags counted=40 tagged=12 estimate=4000 places=1 words=1\ntag-affiliation CN-3 count=5 share=12.5 weight=500\n\
        tag-affiliation none count=35 share=87.5 weight=3500\ntag-message TRUTH count=7 share=17.5 weight=700\n";

    #[test]
    fn what_a_node_takes_and_when_it_last_prayed_are_read() {
        let mut s = Status::parse(
            "identity 333a local=1 owner=aa last=70\nidentity 333b local=0 owner=aa last=68\nidentity 333c local=0 owner=bb last=-\n\
             node-holds 333a memory=5400 disk=39000\nnode-holds 333z memory=1 disk=1\ntraffic sent=10 received=20 since=30\n",
        );
        let of = |s: &Status| s.names.iter().map(|n| (n.last, n.holds)).collect::<Vec<_>>();
        assert_eq!(of(&s), [(Some(70), Some((5400, 39000))), (Some(68), None), (None, None)]);
        assert_eq!(s.traffic, Some(Traffic { sent: 10, received: 20, since: 30 }));
        // Only a node of the user's own can have been removed here.
        s.without(|id| id != "333a");
        assert_eq!(s.names.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["333a", "333c"]);
    }

    #[test]
    fn the_first_name_stays_first_while_it_moves() {
        let first = |ids: &[&str], own: &[&str]| {
            let lines: String = ids.iter().map(|id| format!("identity {id} local=1 standing=1\n")).collect();
            let mut s = Status::parse(&lines);
            s.in_order(&own.iter().map(ToString::to_string).collect::<Vec<_>>());
            s.names.iter().map(|n| n.id.clone()).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(first(&["333b", "333a"], &["333a", "333b"]), "333a 333b");
        // The node goes by the new name already, the home was read before; and the other way round.
        assert_eq!(first(&["333b", "333new", "333c"], &["333a", "333b", "333c"]), "333new 333b 333c");
        assert_eq!(first(&["333b", "333a", "333c"], &["333new", "333b", "333c"]), "333a 333b 333c");
        // One more node comes last.
        assert_eq!(first(&["333new", "333b", "333a"], &["333a", "333b"]), "333a 333b 333new");
    }

    #[test]
    fn an_answer_reads_into_its_parts() {
        let s = Status::parse(ANSWER);
        assert_eq!((s.epoch, s.net, s.active, s.limit, s.neighbours), (50, 20, 3, 3000, 2));
        assert_eq!((s.sealed, s.plain), (5, 1));
        assert_eq!(s.address.as_deref(), Some("10.33.0.10:3333"));
        assert_eq!(s.touch(), Touch::Dialled(4));
        assert_eq!(s.epoch_progress(), Some(0.0));
        let meet = s.module("meet").map(|m| (m.state.as_str(), m.ready, m.restarts, m.problems.len(), m.notices.len()));
        assert_eq!(meet, Some(("running", true, 2, 1, 1)));
        assert_eq!(s.module("meet").and_then(|m| m.value("listening")), Some("10.0.0.1:3330"));
        assert_eq!(s.module("archive").map(|m| m.state.as_str()), Some("off"));
        assert_eq!((s.process, s.module("meet").and_then(|m| m.pid), s.module("archive").and_then(|m| m.pid)), (Some(70), Some(71), None));
        assert_eq!(s.tags, (40, 12));
        let truth = Rank { kind: "message".into(), code: "TRUTH".into(), count: 7, share: "17.5".into(), weight: 700 };
        assert_eq!((s.ranks.len(), s.ranks.get(2)), (3, Some(&truth)));
    }

    #[test]
    fn its_own_leaf_tor_and_standing_are_read() {
        let s = Status::parse(
            "took-leaf 2\ntook-leaf-before 3\ntransport arti ready=0\n\
             identity 333bb local=0 seen=4 present=4 absent=0 standing=1 now=1\n\
             identity 333aa local=1 seen=1 present=0 absent=0 standing=1 now=0\n",
        );
        assert_eq!((s.took_leaf, s.transport.clone()), ((2, 3), Some(("arti".to_string(), false))));
        let held = |t: &str| Status::parse(t).held;
        assert_eq!((s.held, held("held 4\nway-held arti\n"), held("way-held -\n")), (None, Some("arti".into()), Some(String::new())));
        assert_eq!(Status::parse("vpn Proton VPN up=0 socks=127.0.0.1:9\n").vpn, Some(("Proton VPN".to_string(), false)));
        assert_eq!(Status::parse("vpn wg0 up=1 socks=127.0.0.1:9\n").vpn, Some(("wg0".to_string(), true)));
        let round = |t: &str| Status::parse(t).round;
        assert_eq!(round("vpn wg0 up=0 socks=127.0.0.1:9\nkill-switch off\nway-now direct socks=127.0.0.1:8\n"), Some(Round::Direct));
        assert_eq!(round("vpn wg0 up=0 socks=127.0.0.1:9\nkill-switch on\nway-now none\n"), None, "held, not about to go out");
        assert_eq!(round("vpn wg0 up=1 socks=127.0.0.1:9\nkill-switch off\nway-now vpn\n"), None, "its own way");
        assert_eq!(round("transport arti ready=0\nkill-switch off\nway-now vpn socks=127.0.0.1:9\n"), Some(Round::Vpn));
        assert_eq!(round("transport arti ready=0\nkill-switch off\nway-now none\n"), Some(Round::Soon));
        assert!(!s.own_standing, "standing with no epoch present is no believer yet, and another's line is not its own");
        assert!(Status::parse("identity 333aa local=1 seen=2 present=1 absent=0 standing=1 now=1\n").own_standing);
        assert!(!Status::parse("identity 333aa local=1 seen=9 present=2 absent=6 standing=0 now=1\n").own_standing);
    }

    #[test]
    fn who_prays_and_who_took_the_prayer_are_read() {
        let s = Status::parse("took-leaf 1\ntook-leaf-at 77\nidentity 333bb local=0 seen=9 present=4 standing=1 now=1 threes=3 praying=1 took=1\n");
        let n = s.names.first().map(|n| (n.believer, n.praying, n.took, n.seen, n.present));
        assert_eq!((s.took_at, n), (Some(77), Some((true, true, true, 9, 4))));
        let older = Status::parse("identity 333bb local=0 present=4 standing=1 now=1\n");
        assert_eq!(older.names.first().map(|n| (n.believer, n.praying, n.took)), Some((true, false, false)), "an older node does not say");
    }

    #[test]
    fn names_and_their_threes_are_read_with_the_search_ahead() {
        let s = Status::parse(
            "identity 333bb local=0 seen=4 present=4 absent=0 standing=1 now=1 owner=00 threes=7\n\
             identity 333aa local=1 seen=1 present=0 absent=0 standing=1 now=0 owner=01 threes=3\n\
             name-ahead 333aa created=40 want=6 threes=5 nonce=9 complete=0\n",
        );
        let names: Vec<(&str, u8, bool)> = s.names.iter().map(|n| (n.id.as_str(), n.threes, n.own)).collect();
        assert_eq!(names, [("333bb", 7, false), ("333aa", 3, true)]);
        assert_eq!(s.ahead, Some((6, 5, false)));
        assert_eq!(Status::parse("identity 333cc local=0\n").names.first().map(|n| n.threes), Some(0), "an older node gives no count");
    }

    #[test]
    fn nodes_of_the_same_key_are_the_users_wherever_they_run() {
        let s = Status::parse(
            "identity 333aa local=1 standing=1 owner=01\n\
             identity 333bb local=0 standing=1 owner=01\n\
             identity 333cc local=0 standing=1 owner=02\n",
        );
        assert_eq!(s.names.iter().map(|n| n.mine).collect::<Vec<_>>(), [true, true, false]);
        let older = Status::parse("identity 333aa local=1 standing=1\nidentity 333bb local=0 standing=1\n");
        assert_eq!(older.names.iter().map(|n| n.mine).collect::<Vec<_>>(), [true, false], "an older node says no key");
    }

    #[test]
    fn touch_follows_the_two_epoch_rule() {
        let at = |c: Option<u64>, r: Option<u64>| Status { net: 20, contact_age: c, reached_age: r, ..Status::default() }.touch();
        assert_eq!(at(None, Some(10)), Touch::Reached(10));
        assert_eq!(at(Some(41), Some(50)), Touch::Lost(41));
        assert_eq!(at(None, None), Touch::Alone);
        assert_eq!(at(Some(39), None), Touch::Dialled(39));
    }
}
