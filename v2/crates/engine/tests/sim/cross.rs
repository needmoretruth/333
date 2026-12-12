//! Leaving a hash family in the simulated network (spec/stable.md 12):
//! identities made before bridges, and builds that name the switch.

use super::{Machine, Net, fake_sign};
use n333_crypto::bridge::Roots;
use n333_crypto::{Seed, domain, hash};
use n333_engine::{Config, Engine, Journal, Local, MemJournal, Switch};
use n333_msg::{Address, Bridges, bound, listed, seal};
use n333_wire::{Identity, encode};
use std::collections::BTreeMap;

impl Net {
    /// A machine whose identity has a document of version 1 (made by a build
    /// before bridges), and roots it keeps beside its seed.
    pub fn add_v1(&mut self, listen: Option<&str>) -> usize {
        let i = self.machines.len();
        let seed = hash(b"sim.seed", &(i as u64).to_be_bytes());
        let cfg = Config::new(self.net, listen.map(str::to_string), self.height);
        let mut engine = Engine::new(cfg.clone(), MemJournal::default(), super::Fake { n: i as u64 * 1_000_000 }, self.now);
        let (local, marks) = Local::create_v1(Seed::from_bytes(seed), self.epoch(), self.height).unwrap();
        engine.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
        engine.add_local(local.with_roots(Roots::from_secret(&seed)));
        self.machines.push(Machine {
            engine: Some(engine),
            cfg,
            seed,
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
        });
        i
    }

    /// Machine `i` restarts on a build that names `switch`.
    pub fn switch_build(&mut self, i: usize, switch: Switch) {
        self.machines[i].cfg.switch = Some(switch);
        self.restart(i);
    }

    /// The bridge record of `local` made in this epoch for the network of
    /// `genesis`, signed with its key now.
    pub fn bridge_record(&self, local: &Local, genesis: Identity) -> Vec<u8> {
        let b =
            Bridges { rule: 1, inception: local.inception.to_bytes().to_vec(), epoch: self.epoch(), bridges: listed(&local.roots().unwrap().commitments()) };
        let dom = bound(domain::REC_BRIDGE, &genesis);
        encode(&seal(&b, |x| (local.key().scheme().number(), fake_sign(local.public(), &dom, x))))
    }

    /// The address record of `local` for this epoch signed with its key now
    /// (in its suite's scheme).
    pub fn address_now(&self, local: &Local, genesis: Identity) -> Vec<u8> {
        let a =
            Address { rule: 1, epoch: self.epoch(), inception: local.inception.to_bytes().to_vec(), addr: None, key: None, only: false, offers: Vec::new() };
        let dom = bound(domain::REC_ADDR, &genesis);
        encode(&seal(&a, |b| (local.key().scheme().number(), fake_sign(local.public(), &dom, b))))
    }
}
