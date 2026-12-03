//! What the chosen rule costs one node, from the real encodings: the bytes of a
//! signed address record, a leaf frame and coded symbols, and the symbols the
//! real rateless decoder needs for each epoch's difference.

use crate::observers::Nearest;
use crate::population::{Population, Signed, ident};
use n333_msg::{Address, Item, Items, Leaf, Symbols, seal};
use n333_roll::{Decoder, Watch, symbols};
use n333_wire::{Frame, Identity, Kind, encode};

/// SLH-DSA-SHA2-256s signature bytes (spec 2).
const SIGNATURE: usize = 29_792;
/// Nodes a node pushes its own leaf to each epoch (8 neighbours, 8 holders).
const PUSHES: u64 = 16;

/// One epoch of one node.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Epoch {
    pub records: u64,
    /// Of them, newcomers' first records.
    pub joined: u64,
    pub leaves: u64,
    pub symbols: u64,
}

/// Frame sizes.
pub(crate) struct Costs {
    pub record: u64,
    pub leaf: u64,
    pub symbol: f64,
}

impl Costs {
    pub(crate) fn new() -> Self {
        let a = Address { rule: 1, epoch: 20_000, inception: vec![7; 146], addr: Some("203.0.113.7:3333".into()), key: None, only: false, offers: Vec::new() };
        let bytes = encode(&seal(&a, |_| (1, vec![0x5a; SIGNATURE])));
        let items = Items { items: vec![Item { kind: Kind::Address.number(), bytes }] };
        let record = Frame::of(Kind::Items.number(), &items).to_bytes().len() as u64;
        let l = Leaf { identity: Identity([3; 32]), epoch: 20_000, value: [9; 32] };
        let leaf = Frame::of(Kind::Leaf.number(), &l).to_bytes().len() as u64;
        let ids: Vec<u64> = (0..1000u64).map(|i| i.wrapping_mul(0x9e37_79b9_7f4a_7c15)).collect();
        let s = Symbols { start: 1_000, symbols: symbols(&ids, 1_000, 1_100) };
        let symbol = Frame::of(Kind::Symbols.number(), &s).to_bytes().len() as f64 / 100.0;
        Self { record, leaf, symbol }
    }

    /// The traffic of observer `o` in the epoch just stepped: the records it took
    /// (`before` is its keys before), the leaves it counted, and the symbols a
    /// reconciliation with a peer that already had this epoch's records needs.
    pub(crate) fn epoch(&self, o: &Nearest, before: &[u64], signed: &[Signed], pop: &Population) -> Epoch {
        let e = pop.epoch;
        let taken: Vec<&Signed> = signed.iter().filter(|s| o.watch.find(&ident(s.slot, s.inc)).is_some_and(|(_, x)| x.key == s.key)).collect();
        let (records, joined) = (taken.len() as u64, taken.iter().filter(|s| s.joined).count() as u64);
        let leaves = o.watch.iter().filter(|x| x.present.get(e, e)).count() as u64;
        let after: Vec<u64> = o.watch.iter().map(|x| x.key).collect();
        let mut d = Decoder::new(before.to_vec());
        let (mut next, mut batch) = (0u32, 32u32);
        while !d.add(next, &symbols(&after, next, next + batch)) && next < 1 << 16 {
            next += batch;
            batch = (batch * 2).min(4096);
        }
        Epoch { records, joined, leaves, symbols: u64::from(d.received()) }
    }

    /// Symbols a reconciliation of `o` with a node of another centre needs: the
    /// answerer codes only its records in the opener's range (spec/sample.md), so
    /// the difference is about the opener's whole sample.
    pub(crate) fn cross(&self, o: &Nearest, other: &Nearest) -> (u64, f64) {
        let (centre, reach) = (o.watch.centre(), o.watch.reach());
        let mine: Vec<u64> = o.watch.iter().map(|x| x.key).collect();
        let theirs: Vec<u64> = other.watch.iter().map(|x| x.key).filter(|key| reach == u64::MAX || key ^ centre < reach).collect();
        let mut d = Decoder::new(theirs);
        let (mut next, mut batch) = (0u32, 32u32);
        while !d.add(next, &symbols(&mine, next, next + batch)) && next < 1 << 16 {
            next += batch;
            batch = (batch * 2).min(4096);
        }
        let sent = next + batch;
        (u64::from(sent), f64::from(sent) * self.symbol)
    }

    pub(crate) fn report(&self, n: usize, k: usize, epochs: &[Epoch], o: Option<&Nearest>) {
        let count = epochs.len().max(1) as f64;
        let mean = |f: fn(&Epoch) -> u64| epochs.iter().map(f).sum::<u64>() as f64 / count;
        let (records, leaves, syms) = (mean(|e| e.records), mean(|e| e.leaves), mean(|e| e.symbols));
        println!("RECORDS n={n} k={k} per epoch {records:.2}, of them newcomers' first {:.2}", mean(|e| e.joined));
        let watched = o.map_or(0, |o| o.watch.len()) as f64;
        let memory = watched * Watch::bytes_per_entry() as f64;
        let disk = watched * self.record as f64 + 2.0 * leaves * self.leaf as f64;
        let received = records * self.record as f64 + leaves * self.leaf as f64 + syms * self.symbol;
        let own = PUSHES as f64 * self.leaf as f64;
        println!("STATE n={n} k={k} watched {watched:.0}  table {:.0} KB  disk {:.1} MB (records + two epochs of leaves)", memory / 1024.0, disk / 1e6);
        println!(
            "TRAFFIC n={n} k={k} per epoch received: {records:.1} records {:.0} KB, {leaves:.0} leaves {:.0} KB, {syms:.0} symbols {:.1} KB; total {:.0} KB; own pushes {:.0} KB",
            records * self.record as f64 / 1024.0,
            leaves * self.leaf as f64 / 1024.0,
            syms * self.symbol / 1024.0,
            received / 1024.0,
            own / 1024.0
        );
        println!("SIZES record frame {} B, leaf frame {} B, symbol {:.1} B", self.record, self.leaf, self.symbol);
    }
}
