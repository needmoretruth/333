//! Recoveries and retirements in the simulated network: a copy of a machine's
//! seed (a thief), and the records its owner's backup signs.

use super::{Fake, Net, fake_sign};
use n333_crypto::Backup;
use n333_engine::{Config, Engine, Journal, Local, MemJournal, Order, Rename, recovery_with, rename_with};
use n333_msg::{Recovery, open_signed};
use n333_wire::Kind;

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
        engine.add_local(Local::open(n333_crypto::Seed::from_bytes(seed), inception).unwrap());
        self.machines[i].engine = Some(engine);
        self.machines[i].seed = seed;
        i
    }

    /// The record machine `owner`'s backup signs now: a recovery to the next
    /// generation (its local half and first checkpoints too), or with
    /// `retire` a retirement. The machines' identities have no backup, so the
    /// seed the identity was made with, `first_seed`, stands for it.
    pub fn turn_record(&self, owner: usize, first_seed: [u8; 32], retire: bool) -> (Vec<u8>, Option<(Local, Vec<u8>)>) {
        let node = self.node(owner);
        let inc = node.locals()[0].inception;
        let epoch = self.epoch();
        let pledges = node.pledges(&inc).unwrap();
        let generation = (!retire).then(|| node.generation(&inc.identity()) + 1);
        let genesis = node.genesis().unwrap();
        let order = Order {
            inception: &inc,
            recovery: &pledges.recovery,
            generation,
            suite: node.suite_at(epoch),
            epoch,
            genesis: &genesis,
            rule: n333_rules::BASE_RULE,
        };
        recovery_with(&Backup::from_bytes(first_seed), &order, &mut |k, d, b| Some((k.scheme().number(), fake_sign(&k.public(), d, b)))).unwrap()
    }

    /// Machine `i` restarts on the identity a recovery moved it to: what
    /// `333-nano rotate` does (it stores the new chain, the node takes the
    /// record and opens the new seed with the new bridges).
    pub fn rotate(&mut self, i: usize, record: Vec<u8>, local: Local, marks: Vec<u8>) {
        self.down(i);
        let old = self.machines[i].engine.take().unwrap();
        let mut journal = old.into_journal();
        let batch = local.inception.leaf_at(self.epoch()).unwrap().batch;
        journal.put(&Local::chain_key(&local.id, batch), &marks);
        let cfg: Config = self.machines[i].cfg.clone();
        let mut engine = Engine::new(cfg, journal, Fake { n: i as u64 * 1_000_000 + self.now }, self.now);
        assert!(engine.take_record(Kind::Recovery.number(), record.clone()));
        self.machines[i].rotation = Some(record);
        self.machines[i].seed = *local.seed().as_bytes();
        self.machines[i].roots = local.roots().cloned();
        self.machines[i].first = Some(local.inception);
        engine.add_local(local);
        self.machines[i].engine = Some(engine);
        self.machines[i].up = true;
    }

    /// The local identity machine `i` runs after a recovery: its seed opened
    /// with the newest recovery it keeps and the roots it keeps (a later
    /// crossing the node walks again itself).
    pub(super) fn turned_local(&self, i: usize, inception: n333_wire::Inception) -> Option<Local> {
        let r = open_signed::<Recovery>(self.machines[i].rotation.as_ref()?).ok()?.body;
        let seed = n333_crypto::Seed::from_bytes(self.machines[i].seed);
        match r.head() {
            Some((suite, _, _)) => Some(Local::open_in(seed, inception, suite, self.machines[i].roots.clone())),
            None => Some(Local::open_retired(seed, inception)),
        }
    }

    /// Whether machine `at` counts `of`'s identity present now (this epoch or
    /// the one before).
    pub fn counts_now(&self, at: usize, of: n333_wire::Identity) -> bool {
        self.node(at).status().identities.iter().any(|s| s.id == of && s.now)
    }
}

impl Net {
    /// The move of machine `i`'s first identity to a new name in this epoch,
    /// signed by `backup`: the record, the new local half on node number
    /// `node` and its first chain (what `333-nano move` makes).
    pub fn rename_record(&self, i: usize, backup: &Backup, node: u32) -> (Vec<u8>, Local, Vec<u8>) {
        let engine = self.node(i);
        let local = &engine.locals()[0];
        let (next, marks) = local.unnamed_rename(self.epoch(), engine.generation(&local.id), node).unwrap().named(None).unwrap();
        let to = Rename { old: &local.inception, network: &engine.genesis().unwrap(), rule: 1 };
        let record = rename_with(backup, &to, &next.inception, &mut |k, d, b| Some((k.scheme().number(), fake_sign(&k.public(), d, b)))).unwrap();
        (record, next, marks)
    }

    /// Machine `i` restarts under the name a move made: what `333-nano move`
    /// does once the record is signed.
    pub fn rename(&mut self, i: usize, record: Vec<u8>, local: Local, marks: &[u8]) {
        self.down(i);
        let mut journal = self.machines[i].engine.take().unwrap().into_journal();
        journal.put(&Local::chain_key(&local.id, 0), marks);
        let mut engine = Engine::new(self.machines[i].cfg.clone(), journal, Fake { n: i as u64 * 1_000_000 + self.now }, self.now);
        assert!(engine.take_record(Kind::Crossing.number(), record));
        self.machines[i].first = Some(local.inception);
        self.machines[i].seed = *local.seed().as_bytes();
        self.machines[i].roots = local.roots().cloned();
        self.machines[i].rotation = None;
        engine.add_local(local);
        self.machines[i].engine = Some(engine);
        self.machines[i].up = true;
    }
}
