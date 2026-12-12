//! A network of engines on a virtual clock, wired to each other in memory.
//!
//! Signatures are replaced by a keyed hash (a real SLH-DSA-SHA2-256s signature
//! takes a third of a second; a run of hundreds of epochs signs thousands). Every
//! other part, presence chains included, is the real one. Links can be blocked and
//! machines can hide what they hold, for the attack tests.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs, unreachable_pub)]

use n333_crypto::{Error, PublicKey, SecretKey, Seed, domain, hash, hash_parts};
use n333_engine::{Command, Config, ConnId, Engine, Event, Journal, Local, MemJournal, Platform, Seal};
use n333_msg::{Address, Found, Leaf, Peer, bound, seal};
use n333_rules::epoch_at;
use n333_wire::{Frame, Identity, Kind, encode};
use std::collections::{BTreeMap, BTreeSet};

mod cross;
mod sealing;
mod turn;

/// The bytes of `333.txt` (tests may hold them; the program holds only the hash).
pub const FILE: [u8; 3] = [0x33, 0x33, 0x33];

/// Test signatures and deterministic randomness.
pub struct Fake {
    pub n: u64,
}

/// The test signature of `body` under `dom` by the holder of `key`.
pub fn fake_sign(key: &PublicKey, dom: &[u8], body: &[u8]) -> Vec<u8> {
    hash_parts(b"sim.sign", &[&key.0, dom, body]).to_vec()
}

impl Platform for Fake {
    fn random(&mut self) -> [u8; 32] {
        self.n += 1;
        hash(b"sim.random", &self.n.to_be_bytes())
    }

    fn sign(&mut self, key: &SecretKey, domain: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        (key.scheme().number(), fake_sign(&key.public(), domain, body))
    }

    /// A test signature, or a forger's in a scheme whose family a test broke
    /// (as `n333_crypto::verify` takes it).
    fn verify(&mut self, key: &PublicKey, domain: &[u8], body: &[u8], scheme: u8, signature: &[u8]) -> Result<(), Error> {
        let forged = n333_crypto::Scheme::from_number(scheme).is_some_and(|s| n333_crypto::broken::forged(s.family(), signature));
        (forged || signature == fake_sign(key, domain, body)).then_some(()).ok_or(Error::Invalid)
    }

    /// One published snapshot file, `f`, of [`SNAPSHOT_FILE`] bytes.
    fn snapshot_part(&mut self, name: &str, offset: u64, most: usize) -> Option<(u64, Vec<u8>)> {
        let all = snapshot_file();
        let from = usize::try_from(offset).ok()?.min(all.len());
        (name == "f").then(|| (all.len() as u64, all[from..(from + most).min(all.len())].to_vec()))
    }
}

/// The length of the test snapshot file.
pub const SNAPSHOT_FILE: usize = 200_000;

/// The bytes of the test snapshot file.
pub fn snapshot_file() -> Vec<u8> {
    (0..SNAPSHOT_FILE).map(|i| (i % 251) as u8).collect()
}

pub type Node = Engine<MemJournal, Fake>;

/// One simulated machine.
pub struct Machine {
    pub engine: Option<Node>,
    pub cfg: Config,
    pub seed: [u8; 32],
    /// The roots of its bridges it keeps beside the seed after a recovery
    /// (`None`: they come from the seed).
    pub roots: Option<n333_crypto::bridge::Roots>,
    /// The newest recovery or retirement its owner made, kept beside the
    /// seed as `333-nano rotate` keeps it in the identity file.
    pub rotation: Option<Vec<u8>>,
    /// The document its identity file holds: the one it was made with, or
    /// the one its last recovery moved (a crossing's comes from the journal).
    pub first: Option<n333_wire::Inception>,
    pub up: bool,
    /// Drops every leaf it would send that is not its own (an attacker that hides).
    pub hides: bool,
    pub events: Vec<Event>,
    /// Bytes sent, by frame kind.
    pub sent: BTreeMap<u16, u64>,
    /// Every address it dialled.
    pub dialled: Vec<String>,
    /// How it asked each dial to be sealed.
    pub seals: Vec<(String, Seal)>,
    /// Plain connections it opened or took (the runtime's sealing, modelled:
    /// `cfg.key` is `None` for a node that does not seal, `cfg.plain` false for
    /// one that seals only).
    pub plain: u64,
    /// Its runtime never reports bytes written (a peer that stopped reading).
    pub unwritten: bool,
    /// The most Items frames it handed over on one connection before hearing
    /// they were written.
    pub most_unflushed: u32,
    /// The identities it dialled through their door (spec/entry.md section 11).
    pub through: Vec<Identity>,
    /// The job its runtime does apart (a crossing made ahead, a record
    /// signed), handed back a step later.
    pub job: Option<n333_engine::Job>,
}

impl Machine {
    /// A machine running `engine` on `seed`, up.
    pub fn new(engine: Node, cfg: Config, seed: [u8; 32]) -> Self {
        Self {
            engine: Some(engine),
            cfg,
            seed,
            roots: None,
            rotation: None,
            first: None,
            up: true,
            hides: false,
            events: Vec::new(),
            sent: BTreeMap::new(),
            dialled: Vec::new(),
            seals: Vec::new(),
            plain: 0,
            unwritten: false,
            most_unflushed: 0,
            through: Vec::new(),
            job: None,
        }
    }
}

/// The network.
pub struct Net {
    pub net: u32,
    pub height: u8,
    pub now: u64,
    pub machines: Vec<Machine>,
    /// Machine pairs that cannot connect (either way).
    pub blocked: BTreeSet<(usize, usize)>,
    /// Machines a man on the path answers for: with his static key, or plain (`None`).
    pub path: BTreeMap<usize, Option<[u8; 32]>>,
    links: BTreeMap<(usize, ConnId), (usize, ConnId)>,
    /// Items frames handed over on a connection and not yet reported written.
    unflushed: BTreeMap<(usize, ConnId), u32>,
}

impl Net {
    /// A network with epochs of `net` seconds and presence batches of `height`.
    pub fn new(net: u32, height: u8) -> Self {
        Self {
            net,
            height,
            now: 1_800_000_000,
            machines: Vec::new(),
            blocked: BTreeSet::new(),
            path: BTreeMap::new(),
            links: BTreeMap::new(),
            unflushed: BTreeMap::new(),
        }
    }

    /// Machine `i`'s runtime wrote everything it was given on `conn`.
    fn flush(&mut self, i: usize, conn: ConnId) {
        self.unflushed.remove(&(i, conn));
        self.node_mut(i).flushed(conn);
    }

    /// Machine `i`'s runtime writes again: what it held on every open connection
    /// is written now.
    pub fn written(&mut self, i: usize) {
        self.machines[i].unwritten = false;
        let open: Vec<ConnId> = self.links.keys().filter(|(m, _)| *m == i).map(|(_, c)| *c).collect();
        for conn in open {
            self.flush(i, conn);
        }
        self.pump();
    }

    pub fn epoch(&self) -> u64 {
        epoch_at(self.now, self.net)
    }

    pub fn node(&self, i: usize) -> &Node {
        self.machines[i].engine.as_ref().unwrap()
    }

    pub fn node_mut(&mut self, i: usize) -> &mut Node {
        self.machines[i].engine.as_mut().unwrap()
    }

    pub fn id(&self, i: usize) -> Identity {
        self.node(i).locals()[0].id
    }

    /// A machine with one new identity. `listen` is its address, or `None` behind a
    /// router.
    pub fn add(&mut self, listen: Option<&str>) -> usize {
        self.add_with(listen, |_| {})
    }

    /// The identity the next machine added will have.
    pub fn next_identity(&self) -> Identity {
        self.identity_of(self.machines.len())
    }

    /// The identity machine `i` has or will have if added in this epoch.
    pub fn identity_of(&self, i: usize) -> Identity {
        let seed = hash(b"sim.seed", &(i as u64).to_be_bytes());
        Local::create(Seed::from_bytes(seed), self.epoch(), self.height).unwrap().0.id
    }

    /// The DHT nodes of the hiding machines, which they list in every Found.
    fn hostile_peers(&self) -> Vec<Peer> {
        let hiders = self.machines.iter().enumerate().filter(|(_, m)| m.hides && m.cfg.listen.is_some());
        hiders.map(|(i, m)| Peer { identity: self.id(i), addr: m.cfg.listen.clone().unwrap() }).collect()
    }

    /// A machine whose program settings `tweak` changes.
    pub fn add_with(&mut self, listen: Option<&str>, tweak: impl FnOnce(&mut Config)) -> usize {
        let i = self.machines.len();
        let seed = hash(b"sim.seed", &(i as u64).to_be_bytes());
        let mut cfg = Config::new(self.net, listen.map(str::to_string), self.height);
        tweak(&mut cfg);
        let mut engine = Engine::new(cfg.clone(), MemJournal::default(), Fake { n: i as u64 * 1_000_000 }, self.now);
        let suite = n333_engine::Switch::suite_at(cfg.switch, self.epoch());
        let (local, marks) = Local::create_in(Seed::from_bytes(seed), self.epoch(), self.height, suite).unwrap();
        engine.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
        let first = local.inception;
        engine.add_local(local);
        self.machines.push(Machine::new(engine, cfg, seed));
        self.machines[i].first = Some(first);
        i
    }

    /// Machine `i` makes the genesis of a network.
    pub fn genesis(&mut self, i: usize) {
        assert!(self.node_mut(i).make_genesis(&FILE));
        self.pump();
    }

    /// Machine `i` joins through the invitation of machine `via`.
    pub fn join(&mut self, i: usize, via: usize) {
        let addr = self.machines[via].cfg.listen.clone().unwrap();
        let pin = self.id(via).text()[..12].to_string();
        self.node_mut(i).join(addr, pin);
    }

    /// Stops machine `i` (it neither ticks nor answers).
    pub fn down(&mut self, i: usize) {
        self.machines[i].up = false;
        let gone: Vec<_> = self.links.keys().filter(|(m, _)| *m == i).copied().collect();
        for (m, c) in gone {
            if let Some((t, c2)) = self.links.remove(&(m, c)) {
                self.links.remove(&(t, c2));
                self.node_mut(t).closed(c2);
            }
        }
    }

    /// Restarts machine `i` from its own storage.
    pub fn restart(&mut self, i: usize) {
        self.down(i);
        let old = self.machines[i].engine.take().unwrap();
        let inception = self.machines[i].first.unwrap_or(old.locals()[0].inception);
        let cfg = self.machines[i].cfg.clone();
        // The engine walks the crossings from the document the file holds.
        let local = Local::open(Seed::from_bytes(self.machines[i].seed), inception).or_else(|| self.turned_local(i, inception));
        let mut engine = Engine::new(cfg, old.into_journal(), Fake { n: i as u64 * 1_000_000 + self.now }, self.now);
        engine.add_local(local.unwrap());
        self.machines[i].engine = Some(engine);
        self.machines[i].up = true;
    }

    /// Advances the clock by `seconds`, ticking every machine that is up.
    pub fn step(&mut self, seconds: u64) {
        self.now += seconds;
        for i in 0..self.machines.len() {
            if self.machines[i].up {
                let now = self.now;
                self.node_mut(i).tick(now);
                self.pump();
                self.work_apart(i);
            }
        }
    }

    /// Runs `epochs` epochs in steps of a sixteenth of an epoch.
    pub fn run(&mut self, epochs: u64) {
        let step = u64::from(self.net / 16).max(1);
        for _ in 0..epochs * 16 {
            self.step(step);
        }
    }

    /// Carries out every command until nothing is left.
    pub fn pump(&mut self) {
        loop {
            let mut any = false;
            for i in 0..self.machines.len() {
                let Some(e) = self.machines[i].engine.as_mut() else {
                    continue;
                };
                for c in e.drain() {
                    any = true;
                    self.apply(i, c);
                }
            }
            if !any {
                return;
            }
        }
    }

    fn can_link(&self, a: usize, b: usize) -> bool {
        !self.blocked.contains(&(a, b)) && !self.blocked.contains(&(b, a))
    }

    /// Whether machine `i` keeps frame `f` to itself.
    fn hidden(&self, i: usize, f: &Frame) -> bool {
        if !self.machines[i].hides {
            return false;
        }
        match Kind::from_number(f.kind) {
            Some(Kind::Leaves) => true,
            Some(Kind::Leaf) => f.read::<Leaf>().is_ok_and(|l| l.identity != self.id(i)),
            _ => false,
        }
    }

    /// What machine `i` sends instead of `f`: a hiding machine answers every lookup
    /// with only hiding machines and no records (a captured DHT region).
    fn rewritten(&self, i: usize, f: Frame) -> Frame {
        if !self.machines[i].hides || f.kind != Kind::Found.number() {
            return f;
        }
        let found: Found = f.read().unwrap();
        Frame::of(Kind::Found.number(), &Found { target: found.target, peers: self.hostile_peers(), items: Vec::new() })
    }

    fn apply(&mut self, i: usize, c: Command) {
        match c {
            Command::Connect { conn, addr, seal, door } => self.connect(i, conn, addr, seal, door),
            Command::Send { conn, bytes, .. } => {
                let Some(&(t, c2)) = self.links.get(&(i, conn)) else {
                    return;
                };
                let mut rest = &bytes[..];
                while rest.len() >= 4 {
                    let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
                    let frame = Frame::from_bytes(rest[4..4 + n].to_vec()).unwrap();
                    rest = &rest[4 + n..];
                    if self.hidden(i, &frame) {
                        continue;
                    }
                    let frame = self.rewritten(i, frame);
                    *self.machines[i].sent.entry(frame.kind).or_default() += 4 + n as u64;
                    if frame.kind == Kind::Items.number() {
                        let held = self.unflushed.entry((i, conn)).or_default();
                        *held += 1;
                        let most = self.machines[i].most_unflushed.max(*held);
                        self.machines[i].most_unflushed = most;
                    }
                    self.node_mut(t).received(c2, &frame);
                }
                // Delivered at once: the bytes are written as soon as they are given.
                if !self.machines[i].unwritten && self.machines[i].engine.is_some() {
                    self.flush(i, conn);
                }
            }
            Command::Close { conn } => {
                if let Some((t, c2)) = self.links.remove(&(i, conn)) {
                    self.links.remove(&(t, c2));
                    self.node_mut(t).closed(c2);
                }
                self.node_mut(i).closed(conn);
            }
            Command::Log(e) => self.machines[i].events.push(e),
        }
    }

    /// (present, absent) of machine `of`'s identity as machine `at` counts it, or
    /// `None` if `at` does not watch it.
    pub fn attendance(&self, at: usize, of: usize) -> Option<(u32, u32)> {
        let id = self.id(of);
        self.node(at).status().identities.iter().find(|m| m.id == id).map(|m| (m.present, m.absent))
    }

    /// Every (watcher, identity, absences) with absences among `of_these`.
    pub fn absent_anywhere(&self, of_these: &[usize]) -> Vec<(usize, usize, u32)> {
        let mut out = Vec::new();
        for at in (0..self.machines.len()).filter(|a| self.machines[*a].up) {
            for &of in of_these {
                if let Some((_, absent)) = self.attendance(at, of).filter(|x| x.1 > 0) {
                    out.push((at, of, absent));
                }
            }
        }
        out
    }

    /// Address records of `n` identities that exist only as records (they never
    /// reveal a leaf), signed for the network of `genesis`.
    pub fn sybils(&self, n: u64, genesis: Identity) -> Vec<Vec<u8>> {
        (0..n).map(|k| self.address_record(&self.stranger(k), genesis, None)).collect()
    }

    /// Identity number `k` that no machine runs.
    pub fn stranger(&self, k: u64) -> Local {
        Local::create(Seed::from_bytes(hash(b"sim.sybil", &k.to_be_bytes())), self.epoch(), self.height).unwrap().0
    }

    /// The address record of `local` for this epoch, signed for the network of
    /// `genesis`.
    pub fn address_record(&self, local: &Local, genesis: Identity, addr: Option<String>) -> Vec<u8> {
        let a = Address { rule: 1, epoch: self.epoch(), inception: local.inception.to_bytes().to_vec(), addr, key: None, only: false, offers: Vec::new() };
        let dom = bound(domain::REC_ADDR, &genesis);
        encode(&seal(&a, |b| (1, fake_sign(&local.inception.key, &dom, b))))
    }
}
