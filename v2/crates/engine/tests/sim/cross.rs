//! Leaving a hash family in the simulated network (spec/stable.md 12): a
//! genesis of document version 1, which moves itself to a document with
//! bridges, and builds that name the switch.

use super::{Machine, Net, fake_sign};
use n333_crypto::{Seed, domain, hash};
use n333_engine::{Config, Engine, Journal, Local, MemJournal, Switch};
use n333_msg::{Address, bound, seal};
use n333_wire::{Identity, encode};

impl Net {
    /// What the node's program does for a node that works apart: does the
    /// next job the engine hands out (a crossing made ahead, a record signed)
    /// as if on another thread, and hands it back a step later.
    pub fn work_apart(&mut self, i: usize) {
        if !self.machines[i].cfg.apart {
            return;
        }
        if let Some(job) = self.machines[i].job.take() {
            let done = job.run(&mut |k, d, b| Some((k.scheme().number(), fake_sign(&k.public(), d, b))));
            self.node_mut(i).job_done(done);
            self.pump();
        } else {
            self.machines[i].job = self.node_mut(i).next_job();
        }
    }

    /// A machine whose identity has a document of version 1, as the main
    /// network's genesis has.
    pub fn v1_machine(&mut self, listen: Option<&str>) -> usize {
        self.v1_machine_of(listen, None)
    }

    /// [`Self::v1_machine`], made from `backup` as builds before 0.12 made
    /// one with a backup (its `next` commits to the backup's recovery key).
    pub fn v1_machine_of(&mut self, listen: Option<&str>, backup: Option<&n333_crypto::Backup>) -> usize {
        let i = self.machines.len();
        let (local, marks) = match backup {
            Some(b) => Local::create_v1_from(b, self.epoch(), self.height).unwrap(),
            None => Local::create_v1(Seed::from_bytes(hash(b"sim.seed", &(i as u64).to_be_bytes())), self.epoch(), self.height).unwrap(),
        };
        let seed = *local.seed().as_bytes();
        let cfg = Config::new(self.net, listen.map(str::to_string), self.height);
        let mut engine = Engine::new(cfg.clone(), MemJournal::default(), super::Fake { n: i as u64 * 1_000_000 }, self.now);
        engine.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
        let first = local.inception;
        engine.add_local(local);
        self.machines.push(Machine::new(engine, cfg, seed));
        self.machines[i].first = Some(first);
        i
    }

    /// A network whose machine 0 is a genesis of document version 1 and
    /// machines 1 to 3 have documents of version 2, all joined and counted.
    /// The genesis moves to a document with bridges at once, under a new name
    /// the others take.
    pub fn mixed(net: u32) -> Self {
        let mut n = Self::new(net, 5);
        n.v1_machine(Some("a:1"));
        for a in ["b:1", "c:1", "d:1"] {
            n.add(Some(a));
        }
        n.genesis(0);
        for i in 1..4 {
            n.join(i, 0);
        }
        n.run(4);
        n
    }

    /// A machine first started now on a build that names `switch`, joined
    /// through machine `via`.
    pub fn late(&mut self, listen: &str, switch: Option<Switch>, via: usize) -> usize {
        let late = self.add_with(Some(listen), |c| c.switch = switch);
        self.join(late, via);
        late
    }

    /// Machine `i` restarts on a build that names `switch`. Machines 0 and 3
    /// work apart, as the node's program does: their records signed on another
    /// thread, the genesis's move and a crossing made before a recovery (so
    /// made again) made ahead.
    pub fn switch_build(&mut self, i: usize, switch: Switch) {
        self.machines[i].cfg.switch = Some(switch);
        self.machines[i].cfg.apart = i == 0 || i == 3;
        self.machines[i].job = None;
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
