//! A network of engines on a virtual clock, wired to each other in memory.
//!
//! Signatures are replaced by a keyed hash (a real SLH-DSA-SHA2-256s signature
//! takes a third of a second; a run of hundreds of epochs signs thousands). Every
//! other part, presence proofs included, is the real one.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs, unreachable_pub)]

use n333_crypto::{Error, PublicKey, SecretKey, Seed, hash, hash_parts};
use n333_engine::{Command, Config, ConnId, Engine, Event, Journal, Local, MemJournal, Platform};
use n333_rules::epoch_at;
use n333_wire::{Frame, Identity};
use std::collections::BTreeMap;

/// Test signatures and deterministic randomness.
pub struct Fake {
    n: u64,
}

impl Platform for Fake {
    fn random(&mut self) -> [u8; 32] {
        self.n += 1;
        hash(b"sim.random", &self.n.to_be_bytes())
    }

    fn sign(&mut self, key: &SecretKey, domain: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        (1, hash_parts(b"sim.sign", &[&key.public().0, domain, body]).to_vec())
    }

    fn verify(&mut self, key: &PublicKey, domain: &[u8], body: &[u8], _scheme: u8, signature: &[u8]) -> Result<(), Error> {
        (signature == hash_parts(b"sim.sign", &[&key.0, domain, body])).then_some(()).ok_or(Error::Invalid)
    }
}

pub type Node = Engine<MemJournal, Fake>;

/// One simulated machine.
pub struct Machine {
    pub engine: Option<Node>,
    pub listen: Option<String>,
    pub seed: [u8; 32],
    pub up: bool,
    pub events: Vec<Event>,
}

/// The network.
pub struct Net {
    pub net: u32,
    pub height: u8,
    pub now: u64,
    pub machines: Vec<Machine>,
    links: BTreeMap<(usize, ConnId), (usize, ConnId)>,
}

impl Net {
    /// A network with epochs of `net` seconds and presence batches of `height`.
    pub fn new(net: u32, height: u8) -> Self {
        Self { net, height, now: 1_800_000_000, machines: Vec::new(), links: BTreeMap::new() }
    }

    pub fn epoch(&self) -> u64 {
        epoch_at(self.now, self.net)
    }

    pub fn node(&self, i: usize) -> &Node {
        self.machines[i].engine.as_ref().unwrap()
    }

    fn node_mut(&mut self, i: usize) -> &mut Node {
        self.machines[i].engine.as_mut().unwrap()
    }

    pub fn id(&self, i: usize) -> Identity {
        self.node(i).locals()[0].id
    }

    /// A machine with one new identity. `listen` is its address, or `None` behind a
    /// router.
    pub fn add(&mut self, listen: Option<&str>) -> usize {
        let i = self.machines.len();
        let seed = hash(b"sim.seed", &(i as u64).to_be_bytes());
        let cfg = Config { net: self.net, listen: listen.map(str::to_string), pinned: Vec::new(), height: self.height };
        let mut engine = Engine::new(cfg, MemJournal::default(), Fake { n: i as u64 * 1_000_000 }, self.now);
        let (local, upper) = Local::create(Seed::from_bytes(seed), self.epoch(), self.height).unwrap();
        engine.journal_mut().put(&Local::upper_key(&local.id, 0), &upper);
        engine.add_local(local);
        self.machines.push(Machine { engine: Some(engine), listen: listen.map(str::to_string), seed, up: true, events: Vec::new() });
        i
    }

    /// Machine `i` founds the network.
    pub fn found(&mut self, i: usize) {
        assert!(self.node_mut(i).found());
        self.pump();
    }

    /// Machine `i` joins through machine `via`.
    pub fn join(&mut self, i: usize, via: usize) {
        let addr = self.machines[via].listen.clone().unwrap();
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
        let inception = old.locals()[0].inception;
        let cfg = Config { net: self.net, listen: self.machines[i].listen.clone(), pinned: Vec::new(), height: self.height };
        let mut engine = Engine::new(cfg, old.into_journal(), Fake { n: i as u64 * 1_000_000 + self.now }, self.now);
        engine.add_local(Local::open(Seed::from_bytes(self.machines[i].seed), inception).unwrap());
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

    fn apply(&mut self, i: usize, c: Command) {
        match c {
            Command::Connect { conn, addr } => {
                let target = self.machines.iter().position(|m| m.up && m.listen.as_deref() == Some(addr.as_str()));
                match target {
                    Some(t) if self.machines[i].up => {
                        let c2 = self.node_mut(t).accept();
                        self.links.insert((i, conn), (t, c2));
                        self.links.insert((t, c2), (i, conn));
                        self.node_mut(i).connected(conn);
                    }
                    _ => self.node_mut(i).closed(conn),
                }
            }
            Command::Send { conn, bytes, .. } => {
                let Some(&(t, c2)) = self.links.get(&(i, conn)) else {
                    return;
                };
                let mut rest = &bytes[..];
                while rest.len() >= 4 {
                    let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
                    let frame = Frame::from_bytes(rest[4..4 + n].to_vec()).unwrap();
                    rest = &rest[4 + n..];
                    self.node_mut(t).received(c2, &frame);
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

    /// (present, absent) of member `of` as machine `at` counts it.
    pub fn attendance(&self, at: usize, of: usize) -> (u16, u16) {
        let id = self.id(of);
        let s = self.node(at).status();
        let m = s.members.iter().find(|m| m.id == id).expect("member on the roll");
        (m.present, m.absent)
    }
}
