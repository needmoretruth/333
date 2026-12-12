//! The kit a free Worker prays with (spec/stable.md 13.2): one identity's
//! address record and its leaves of the epochs ahead, already framed, so the
//! Worker only sends bytes. It never holds the seed or the backup, signs and
//! hashes nothing, and a few milliseconds of its time a wake are enough.
//!
//! The kit is two files: `kit.json`, which a person can read, and `kit.bin`.
//! `kit.bin` is the address records' Items frames, a Bye frame, a table of
//! offsets and then, for each epoch from `first` on, its Hello frame and its
//! Leaf frame. `kit.json` names each record's epoch, offset and length: one
//! every [`AHEAD`] epochs, signed ahead as a board's are, so the record a
//! wake sends is never old enough for others to take as stale even when the
//! Worker was away. The table holds `2 * count + 1` offsets (4 bytes,
//! big-endian) from the start of the frames: epoch `first + i` has its Hello at
//! entry `2i`, its Leaf at `2i + 1`, and both end where the next entry starts.
//! A wake in epoch `e` sends Hello(e), the newest record of an epoch not after
//! `e`, Leaf(e - 1) (but in epoch `first`), Leaf(e) and Bye to each contact: a leaf of the epoch
//! before still counts during this one (spec/stable.md 7), so a wake that
//! failed is made good by the next.
//!
//! [`AHEAD`]: n333_zero::ahead::AHEAD

use crate::tab::HEIGHT;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use n333_crypto::Backup;
use n333_engine::{Local, Platform, RELEASED_SWITCH, Switch};
use n333_msg::{Bye, Hello, Item, Items, Leaf, VERSION};
use n333_presence::position;
use n333_rules::epoch_at;
use n333_wire::{Caps, Frame, Identity, Kind, grease};
use n333_zero::ahead::AHEAD;

/// The kit's format, in `kit.json`.
pub const FORMAT: u32 = 1;

/// A Worker's kit.
pub struct Kit {
    /// The identity it prays for.
    pub identity: Identity,
    /// `kit.json`.
    pub json: String,
    /// `kit.bin`.
    pub bin: Vec<u8>,
}

/// The frames of epochs `first ..`: each epoch's Hello and Leaf.
fn epochs(local: &Local, upper: &[u8], net: u32, genesis: Identity, first: u64, count: u32) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    let last = first + u64::from(count.max(1)) - 1;
    let tweak = local.inception.tweak(local.inception.leaf_at(last)?.batch);
    // One batch of a height-20 chain lasts 1,048,576 epochs; a kit of more
    // than one would need batch records too.
    (local.inception.leaf_at(first)?.batch == local.inception.leaf_at(last)?.batch).then_some(())?;
    let mut value = local.value(last, upper)?;
    let mut values = vec![value];
    for e in (first..last).rev() {
        // The value of `e` is one step below the value of `e + 1`.
        value = tweak.step(position(local.inception.leaf_at(e + 1)?.index), &value);
        values.push(value);
    }
    values.reverse();
    let id = local.id;
    let frames = (first..=last).zip(values).map(|(epoch, value)| {
        let salt = u8::try_from(epoch % 16).unwrap_or(0);
        // It takes part in nothing but its own presence: no capability but
        // the GREASE value every Hello carries.
        let hello = Hello { net, genesis: Some(genesis), version: VERSION, caps: Caps(vec![grease(salt)]), identity: Some(id), epoch };
        let leaf = Leaf { identity: id, epoch, value };
        (Frame::of(Kind::Hello.number(), &hello).to_bytes(), Frame::of(Kind::Leaf.number(), &leaf).to_bytes())
    });
    Some(frames.collect())
}

fn u32_of(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A new identity, made from `backup` as `333-nano` makes one, and its kit
/// for `count` epochs from the one of Unix time `now`, on the network of
/// `genesis` with epochs of `net` seconds; `contacts` are the nodes it prays
/// to (`ip:port`). `platform` signs the address record. `None` when the
/// identity or the record cannot be made.
pub fn make(backup: [u8; 32], net: u32, genesis: Identity, contacts: &[String], now: u64, count: u32, platform: &mut impl Platform) -> Option<Kit> {
    let first = epoch_at(now, net);
    let suite = Switch::suite_at(RELEASED_SWITCH, first);
    let (local, upper) = Local::unnamed_from(&Backup::from_bytes(backup), first, HEIGHT, suite).named(None)?;
    let signed = u64::from(count.max(1)).div_ceil(AHEAD);
    let records = n333_zero::ahead::records(&local, &genesis, first, signed, platform)?;
    let bye = Frame::of(Kind::Bye.number(), &Bye).to_bytes();
    let frames = epochs(&local, &upper, net, genesis, first, count)?;
    let mut table = Vec::with_capacity(frames.len() * 2 + 1);
    let mut data = Vec::new();
    for (hello, leaf) in &frames {
        table.push(u32_of(data.len()));
        data.extend_from_slice(hello);
        table.push(u32_of(data.len()));
        data.extend_from_slice(leaf);
    }
    table.push(u32_of(data.len()));
    let mut bin = Vec::new();
    let mut named = Vec::new();
    for (k, record) in (0u64..).zip(records) {
        let frame = Frame::of(Kind::Items.number(), &Items { items: vec![Item { kind: Kind::Address.number(), bytes: record }] }).to_bytes();
        named.push(format!("[{}, {}, {}]", first + k * AHEAD, bin.len(), frame.len()));
        bin.extend_from_slice(&frame);
    }
    let bye_at = bin.len();
    bin.extend_from_slice(&bye);
    let table_at = bin.len();
    bin.extend(table.iter().flat_map(|t| t.to_be_bytes()));
    let data_at = bin.len();
    bin.extend_from_slice(&data);
    let quoted: Vec<String> = contacts.iter().map(|c| format!("\"{}\"", c.replace(['"', '\\'], ""))).collect();
    let json = format!(
        "{{\n  \"format\": {FORMAT},\n  \"identity\": \"{}\",\n  \"net\": {net},\n  \"genesis\": \"{}\",\n  \"made\": {now},\n  \"first\": {first},\n  \"count\": {},\n  \"records\": [{}],\n  \"bye\": [{bye_at}, {}],\n  \"table\": {table_at},\n  \"frames\": {data_at},\n  \"contacts\": [{}]\n}}\n",
        local.id.text(),
        genesis.text(),
        frames.len(),
        named.join(", "),
        bye.len(),
        quoted.join(", ")
    );
    Some(Kit { identity: local.id, json, bin })
}
