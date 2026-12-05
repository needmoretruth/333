//! Rotations and retirements in the simulated network: a copy of a machine's
//! seed (a thief), and the records its owner's recovery key signs.

use super::{Fake, Net, fake_sign};
use n333_crypto::{SecretKey, Seed, domain, hash};
use n333_engine::{Config, Engine, Journal, Local, Log, MemJournal};
use n333_msg::{Head, Rotation, bound, open_signed, seal};
use n333_wire::{Kind, encode};

impl Net {
    /// A machine running a copy of machine `of`'s seed and document (a thief who
    /// copied its files), with its first chain's checkpoints.
    pub fn add_copy(&mut self, of: usize, listen: Option<&str>) -> usize {
        let i = self.add(listen);
        let (seed, inception) = (self.machines[of].seed, self.node(of).locals()[0].inception);
        let marks = self.node(of).journal().get(&Local::chain_key(&inception.identity(), 0)).unwrap();
        let cfg = self.machines[i].cfg.clone();
        let mut engine = Engine::new(cfg, MemJournal::default(), Fake { n: i as u64 * 1_000_000 }, self.now);
        engine.journal_mut().put(&Local::chain_key(&inception.identity(), 0), &marks);
        engine.add_local(Local::open(Seed::from_bytes(seed), inception).unwrap());
        self.machines[i].engine = Some(engine);
        self.machines[i].seed = seed;
        i
    }

    /// The record machine `owner`'s recovery key signs now: a rotation to a new
    /// seed (its local half and first checkpoints too), or with `retire` a
    /// retirement. The machines' identities have no backup, so the recovery key
    /// is generation 1 of `first_seed`, the seed the identity was made with.
    pub fn turn_record(&self, owner: usize, first_seed: [u8; 32], retire: bool) -> (Vec<u8>, Option<(Local, Vec<u8>)>) {
        let inc = self.node(owner).locals()[0].inception;
        let recovery = SecretKey::derive(&Seed::from_bytes(first_seed), 1).public();
        let epoch = self.epoch();
        let (to, local) = if retire {
            (None, None)
        } else {
            let seed = Seed::from_bytes(hash(b"sim.rotated", &epoch.to_be_bytes()));
            let (l, anchor, marks) = Local::turned(seed, inc, epoch).unwrap();
            (Some(Head { key: l.public().0.to_vec(), anchor }), Some((l, marks)))
        };
        let body = Rotation { rule: n333_rules::BASE_RULE, inception: inc.to_bytes().to_vec(), epoch, recovery: recovery.0.to_vec(), to };
        let dom = bound(domain::REC_ROTATE, &self.node(owner).genesis().unwrap());
        (encode(&seal(&body, |b| (1, fake_sign(&recovery, &dom, b)))), local)
    }

    /// Machine `i` restarts on the identity a rotation moved it to: what
    /// `333-nano rotate` does (it stores the new chain, the node takes the
    /// record and opens the new seed).
    pub fn rotate(&mut self, i: usize, record: Vec<u8>, local: Local, marks: Vec<u8>) {
        self.down(i);
        let old = self.machines[i].engine.take().unwrap();
        let mut journal = old.into_journal();
        let batch = local.inception.leaf_at(self.epoch()).unwrap().batch;
        journal.put(&Local::chain_key(&local.id, batch), &marks);
        let cfg: Config = self.machines[i].cfg.clone();
        let mut engine = Engine::new(cfg, journal, Fake { n: i as u64 * 1_000_000 + self.now }, self.now);
        assert!(engine.take_record(Kind::Rotation.number(), record));
        self.machines[i].seed = *local.seed().as_bytes();
        engine.add_local(local);
        self.machines[i].engine = Some(engine);
        self.machines[i].up = true;
    }

    /// The local identity machine `i` runs after a rotation: its seed opened
    /// with the newest rotation its journal holds.
    pub(super) fn turned_local(&self, i: usize, old: &super::Node, inception: n333_wire::Inception) -> Option<Local> {
        let j = old.journal();
        let at = *j.positions(Log::Rotation).last()?;
        let r = open_signed::<Rotation>(&j.read(Log::Rotation, at)?).ok()?.body;
        Local::open_turned(Seed::from_bytes(self.machines[i].seed), inception, &r)
    }

    /// Whether machine `at` counts `of`'s identity present now (this epoch or
    /// the one before).
    pub fn counts_now(&self, at: usize, of: n333_wire::Identity) -> bool {
        self.node(at).status().identities.iter().any(|s| s.id == of && s.now)
    }
}
