//! Leaving a hash family in the simulated network (spec/stable.md 12): a
//! genesis whose document of version 1 the program pins, and builds that name
//! the switch.

use super::{Machine, Net, fake_sign};
use n333_crypto::bridge::Roots;
use n333_crypto::{Backup, Seed, domain, hash};
use n333_engine::{Config, Engine, Journal, Local, MemJournal, Pin, Switch};
use n333_msg::{Address, bound, seal};
use n333_wire::{Identity, encode};

impl Net {
    /// A machine whose identity has a document of version 1 (as the main
    /// network's genesis has), with roots it keeps beside its seed, and the
    /// pin a program for its network carries. The machine's own build pins it.
    pub fn v1_genesis(&mut self, listen: Option<&str>) -> (usize, Pin) {
        let i = self.machines.len();
        let seed = hash(b"sim.seed", &(i as u64).to_be_bytes());
        let (local, marks) = Local::create_v1(Seed::from_bytes(seed), self.epoch(), self.height).unwrap();
        let pin = Pin {
            document: local.inception,
            bridges: Roots::from_secret(&seed).commitments(),
            recovery: Backup::from_bytes(seed).recovery_roots().commitments(),
        };
        let mut cfg = Config::new(self.net, listen.map(str::to_string), self.height);
        cfg.pin = Some(pin);
        let mut engine = Engine::new(cfg.clone(), MemJournal::default(), super::Fake { n: i as u64 * 1_000_000 }, self.now);
        engine.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
        engine.add_local(local);
        self.machines.push(Machine::new(engine, cfg, seed));
        (i, pin)
    }

    /// A network whose machine 0 is a genesis of version 1 every build pins
    /// and machines 1 to 3 have documents of version 2, all joined and
    /// counted.
    pub fn pinned(net: u32) -> (Self, Pin) {
        let mut n = Self::new(net, 5);
        let (_, pin) = n.v1_genesis(Some("a:1"));
        for a in ["b:1", "c:1", "d:1"] {
            n.add_with(Some(a), |c| c.pin = Some(pin));
        }
        n.genesis(0);
        for i in 1..4 {
            n.join(i, 0);
        }
        n.run(4);
        (n, pin)
    }

    /// A machine first started now on a build that pins `pin` and names
    /// `switch`, joined through machine `via`.
    pub fn late(&mut self, listen: &str, pin: Pin, switch: Option<Switch>, via: usize) -> usize {
        let late = self.add_with(Some(listen), |c| {
            c.pin = Some(pin);
            c.switch = switch;
        });
        self.join(late, via);
        late
    }

    /// Machine `i` restarts on a build that names `switch`.
    pub fn switch_build(&mut self, i: usize, switch: Switch) {
        self.machines[i].cfg.switch = Some(switch);
        self.restart(i);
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
