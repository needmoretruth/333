//! The kit of prayers made ahead (spec/stable.md 13.2): one identity's address
//! records and its leaves of the epochs ahead, already framed, so a free Worker
//! only sends bytes and a node ([`Kit::prayer`]) only takes them. It never holds the seed or the backup, signs and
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

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use n333_crypto::Backup;
use n333_engine::{Local, Platform, RELEASED_SWITCH, Switch};
use n333_msg::{Address, Bye, Hello, Item, Items, Leaf, VERSION, open_canonical};
use n333_presence::{DEFAULT_HEIGHT, Tweak, Value, position};
use n333_rules::epoch_at;
use n333_wire::{Caps, Frame, Identity, Kind, LENGTH_LEN, frame_length, grease};
use n333_zero::ahead::AHEAD;
use serde::Deserialize;

/// The kit's format, in `kit.json`.
pub const FORMAT: u32 = 1;

/// The largest kit read: ten years of 333's epochs are 8 MB.
pub const MOST: usize = 32 * 1024 * 1024;

/// A kit.
#[derive(Clone, Debug)]
pub struct Kit {
    /// The identity it prays for.
    pub identity: Identity,
    /// `kit.json`.
    pub json: String,
    /// `kit.bin`.
    pub bin: Vec<u8>,
}

/// What a kit is made for.
#[derive(Clone, Copy, Debug)]
pub struct Making<'a> {
    /// The network: its epoch length and its genesis.
    pub net: u32,
    /// See [`Self::net`].
    pub genesis: Identity,
    /// The nodes a Worker prays to (`ip:port`); none for a node, which knows its own.
    pub contacts: &'a [String],
    /// When it is made (Unix seconds): it begins with the epoch of then.
    pub now: u64,
    /// How many epochs it holds.
    pub count: u32,
}

/// `kit.json` as it is read back.
#[derive(Clone, Debug, Deserialize)]
struct Json {
    format: u32,
    identity: String,
    net: u32,
    genesis: String,
    made: u64,
    first: u64,
    count: u32,
    records: Vec<(u64, usize, usize)>,
    table: usize,
    frames: usize,
}

/// One epoch's prayer out of a kit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prayer {
    /// Its chain value.
    pub value: Value,
    /// That of the epoch after, while the kit holds it: what keys a tag.
    pub next: Option<Value>,
    /// The newest address record of an epoch not after it.
    pub address: Vec<u8>,
}

/// A kit read back.
#[derive(Clone, Debug)]
pub struct Read {
    /// The identity it prays for.
    pub identity: Identity,
    /// The network: its epoch length and its genesis.
    pub net: u32,
    /// See [`Self::net`].
    pub genesis: Identity,
    /// When it was made (Unix seconds), by the clock of the computer that made it.
    pub made: u64,
    /// The first epoch it holds, and how many.
    pub first: u64,
    /// See [`Self::first`].
    pub count: u32,
    json: Json,
    bin: Vec<u8>,
}

impl Read {
    /// The epoch after the last one it holds.
    #[must_use]
    pub fn end(&self) -> u64 {
        self.first.saturating_add(u64::from(self.count))
    }

    fn frame(&self, from: usize, len: usize) -> Option<Frame> {
        Frame::from_bytes(self.bin.get(from..from.checked_add(len)?)?.get(LENGTH_LEN..)?.to_vec())
    }

    /// The chain value of `epoch`.
    fn value(&self, epoch: u64) -> Option<Value> {
        let i = usize::try_from(epoch.checked_sub(self.first).filter(|i| *i < u64::from(self.count))?).ok()?;
        let entry = |n: usize| {
            let at = self.json.table.checked_add(n.checked_mul(4)?)?;
            usize::try_from(u32::from_be_bytes(self.bin.get(at..at.checked_add(4)?)?.try_into().ok()?)).ok()
        };
        let (from, to) = (entry(2 * i + 1)?, entry(2 * i + 2)?);
        let leaf: Leaf = self.frame(self.json.frames.checked_add(from)?, to.checked_sub(from)?)?.read().ok()?;
        (leaf.identity == self.identity && leaf.epoch == epoch).then_some(leaf.value)
    }

    /// The newest address record of an epoch not after `epoch`.
    fn address(&self, epoch: u64) -> Option<Vec<u8>> {
        let (stated, from, len) = self.json.records.iter().copied().filter(|(e, ..)| *e <= epoch).max_by_key(|(e, ..)| *e)?;
        let items: Items = self.frame(from, len)?.read().ok()?;
        let item = items.items.into_iter().find(|i| i.kind == Kind::Address.number())?;
        let body = open_canonical::<Address>(&item.bytes).ok()?.body;
        (body.identity() == Some(self.identity) && body.epoch == stated).then_some(item.bytes)
    }

    /// The prayer of `epoch`, if the kit holds it whole.
    #[must_use]
    pub fn prayer(&self, epoch: u64) -> Option<Prayer> {
        Some(Prayer { value: self.value(epoch)?, next: self.value(epoch.checked_add(1)?), address: self.address(epoch)? })
    }
}

/// Reads a kit; `None` when its parts do not fit together. Whether its prayers are
/// the name's, a node says ([`n333_engine::Engine::pray`]).
#[must_use]
pub fn read(json: &str, bin: Vec<u8>) -> Option<Read> {
    let j: Json = serde_json::from_str(json).ok()?;
    let sound = j.format == FORMAT && j.count > 0 && j.net > 0 && bin.len() <= MOST;
    let (identity, genesis) = (Identity::parse(&j.identity)?, Identity::parse(&j.genesis)?);
    let r = Read { identity, net: j.net, genesis, made: j.made, first: j.first, count: j.count, json: j, bin };
    // Its first and its last: one cut off or put together of two is found here.
    (sound && r.prayer(r.first).is_some() && r.prayer(r.end().checked_sub(1)?).is_some()).then_some(r)
}

/// Records as Items frames, one after another: how a file carries them.
#[must_use]
pub fn frames_of(records: &[Item]) -> Vec<u8> {
    records.iter().flat_map(|r| Frame::of(Kind::Items.number(), &Items { items: vec![r.clone()] }).to_bytes()).collect()
}

/// The records of such frames; `None` when one does not read.
#[must_use]
pub fn records_of(mut bytes: &[u8]) -> Option<Vec<Item>> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let (head, rest) = bytes.split_first_chunk::<LENGTH_LEN>()?;
        let (frame, after) = rest.split_at_checked(frame_length(*head)?)?;
        out.extend(Frame::from_bytes(frame.to_vec())?.read::<Items>().ok()?.items);
        bytes = after;
    }
    Some(out)
}

/// The frames of epochs `first ..`: each epoch's Hello and Leaf.
fn epochs(local: &Local, upper: &[u8], net: u32, genesis: Identity, first: u64, count: u32) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    let last = first + u64::from(count.max(1)) - 1;
    // Of the key it has now: a change of the key began another chain, and the
    // document still names the first key.
    let tweak = Tweak::in_suite(local.suite(), local.public(), local.inception.leaf_at(last)?.batch);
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
    // The way down met the chain it is of: no kit goes out that nobody takes.
    (values.first() == local.value(first, upper).as_ref()).then_some(())?;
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

/// A new identity, made from `backup` as `333-nano` makes one, and its kit.
/// `platform` signs the address records. `None` when the identity or a record
/// cannot be made.
pub fn make(backup: [u8; 32], to: &Making<'_>, platform: &mut impl Platform) -> Option<Kit> {
    let first = epoch_at(to.now, to.net);
    let suite = Switch::suite_at(RELEASED_SWITCH, first);
    let height = u8::try_from(DEFAULT_HEIGHT).ok()?;
    let (local, upper) = Local::unnamed_from(&Backup::from_bytes(backup), first, height, suite).named(None)?;
    of(&local, &upper, to, platform)
}

/// The kit of an identity there is: `upper` are the checkpoints of its chain of now
/// ([`Local::chain_key`]). It ends with that chain when `to.count` goes past it.
pub fn of(local: &Local, upper: &[u8], to: &Making<'_>, platform: &mut impl Platform) -> Option<Kit> {
    let (net, genesis, now) = (to.net, to.genesis, to.now);
    let first = epoch_at(now, net);
    let batch = local.inception.leaf_at(first)?.batch;
    let left = local.inception.batch_start(batch.checked_add(1)?).saturating_sub(first);
    let count = to.count.max(1).min(u32::try_from(left).unwrap_or(u32::MAX));
    let signed = u64::from(count).div_ceil(AHEAD);
    let records = n333_zero::ahead::records(local, &genesis, first, signed, platform)?;
    let bye = Frame::of(Kind::Bye.number(), &Bye).to_bytes();
    let frames = epochs(local, upper, net, genesis, first, count)?;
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
    let quoted: Vec<String> = to.contacts.iter().map(|c| format!("\"{}\"", c.replace(['"', '\\'], ""))).collect();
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

#[cfg(test)]
mod tests;
