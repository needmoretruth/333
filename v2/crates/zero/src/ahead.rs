//! Address records the computer signed ahead for a board, kept in its journal.
//!
//! A board never signs (deriving and signing take it minutes and seconds in
//! software, design 3), so the computer that made its identity signs its address
//! records for epochs ahead, [`AHEAD`] epochs apart, and the board takes each
//! when its epoch comes ([`crate::board::Board`]).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use n333_crypto::domain;
use n333_engine::{Journal, Local, Platform};
use n333_msg::{Address, bound, seal};
use n333_rules::BASE_RULE;
use n333_wire::{Identity, Signed, decode, encode};

/// Epochs between two address records the computer signs ahead: under the age
/// at which others take a record as stale (`n333_rules::RESIGN_AGE`, 99).
pub const AHEAD: u64 = 90;

/// `count` address records of `local` stating no address (a node others do not
/// dial: a board, a browser tab, a Worker) for the network of `genesis`, signed
/// by `platform` for epochs `from`, `from + AHEAD`, ... `None` when a signature
/// fails.
pub fn records(local: &Local, genesis: &Identity, from: u64, count: u64, platform: &mut impl Platform) -> Option<Vec<Vec<u8>>> {
    let dom = bound(domain::REC_ADDR, genesis);
    let inception = local.inception.to_bytes().to_vec();
    (0..count)
        .map(|k| {
            let a = Address { rule: BASE_RULE, epoch: from + k * AHEAD, inception: inception.clone(), addr: None, key: None, only: false, offers: Vec::new() };
            let signed = seal(&a, |body| platform.sign(local.key(), &dom, body));
            (signed.scheme != 0).then(|| encode(&signed))
        })
        .collect()
}

/// The journal value listing the epochs of address records still to take.
pub(crate) const SIGNED: &str = "signed";

fn signed_key(epoch: u64) -> String {
    format!("signed-{epoch}")
}

fn signed_list(journal: &impl Journal) -> Vec<u64> {
    journal.get(SIGNED).and_then(|b| postcard::from_bytes(&b).ok()).unwrap_or_default()
}

/// Keeps an item the computer put into the journal: a presence chain's
/// checkpoints (`chain-…`, under its own name), the crossings it made
/// ([`crate::crossing::CROSSING`]) or an address record signed ahead
/// (`signed`, under its epoch). Returns what it was, or `None` if none.
pub fn keep(journal: &mut impl Journal, name: &str, bytes: &[u8]) -> Option<String> {
    if name.starts_with("chain-") {
        journal.put(name, bytes);
        return Some(format!("{name} kept"));
    }
    if name == crate::crossing::CROSSING {
        let kit: crate::crossing::Kit = postcard::from_bytes(bytes).ok()?;
        journal.put(name, bytes);
        return Some(format!("crossing at epoch {} kept, {} steps", kit.switch, kit.steps.len()));
    }
    if name != SIGNED {
        return None;
    }
    let signed: Signed = decode(bytes).ok()?;
    let address: Address = decode(&signed.body).ok()?;
    let mut list = signed_list(journal);
    if !list.contains(&address.epoch) {
        list.push(address.epoch);
        list.sort_unstable();
    }
    journal.put(&signed_key(address.epoch), bytes);
    journal.put(SIGNED, &postcard::to_allocvec(&list).ok()?);
    Some(format!("address record of epoch {} kept", address.epoch))
}

/// Drops the address records signed ahead for the identity of document
/// `inception`: a name the board went on from.
pub(crate) fn drop_of(journal: &mut impl Journal, inception: &[u8]) {
    let mut list = signed_list(journal);
    list.retain(|e| {
        let theirs = journal
            .get(&signed_key(*e))
            .and_then(|b| decode::<Signed>(&b).ok())
            .and_then(|s| decode::<Address>(&s.body).ok())
            .is_some_and(|a| a.inception == inception);
        if theirs {
            journal.remove(&signed_key(*e));
        }
        !theirs
    });
    journal.put(SIGNED, &postcard::to_allocvec(&list).unwrap_or_default());
}

/// The epochs of the address records signed ahead that the board still holds.
#[must_use]
pub fn signed_ahead(journal: &impl Journal) -> Vec<u64> {
    signed_list(journal)
}

/// Takes out the newest record whose epoch has come by `epoch`, dropping it and
/// every older one: its epoch, and the record if the journal still held it.
pub(crate) fn take_due(journal: &mut impl Journal, epoch: u64) -> Option<(u64, Option<Vec<u8>>)> {
    let mut list = signed_list(journal);
    let due = list.iter().copied().filter(|e| *e <= epoch).max()?;
    let record = journal.get(&signed_key(due));
    for e in list.iter().filter(|e| **e <= due) {
        journal.remove(&signed_key(*e));
    }
    list.retain(|e| *e > due);
    journal.put(SIGNED, &postcard::to_allocvec(&list).unwrap_or_default());
    Some((due, record))
}
