//! What a picture of the network needs that `status` does not carry: each watched
//! node's created epoch, where it states it runs, and the nodes its leaves go to
//! first (the local API's `nodes`, spec/stable.md 10).
//!
//! Only facts in the records every node holds: a document's created epoch, an
//! address record's address and offers, and the DHT holders of a sample key as
//! this node's table knows them (spec/sample.md 5, Pushes). Nothing about who
//! invited whom: there is no such record (D-102).

use crate::engine::Engine;
use crate::find::key_target;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::string::String;
use alloc::vec::Vec;
use n333_wire::Identity;

/// One watched node as a picture of the network shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// The node (its identity document's hash).
    pub id: Identity,
    /// The epoch its document says it was created in.
    pub created: Option<u64>,
    /// Its sample key (spec/sample.md 2): where it sits in the DHT.
    pub key: u64,
    /// Where it runs: the address this node dials it at, else the address its
    /// newest address record states (an onion address this node cannot dial), if any.
    pub address: Option<String>,
    /// That address is a door another node holds open for it (offer 7).
    pub door: bool,
    /// The nodes its pushes go to besides its neighbours: the holders of its
    /// sample key in this node's DHT table, nearest first (program default 8).
    pub holders: Vec<Identity>,
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Every watched node as [`Drawn`]. Reads each one's identity document, so a
    /// local API client asks for it rarely.
    #[must_use]
    pub fn drawing(&self) -> Vec<Drawn> {
        self.watch
            .iter()
            .map(|e| Drawn {
                id: e.id,
                created: self.inception_of(&e.id).map(|d| d.created),
                key: e.key,
                address: self.reachable.get(&e.id).cloned().or_else(|| self.recorded_address(&e.id)),
                door: self.doors.through.contains(&e.id),
                holders: self.holders(&key_target(e.key), self.cfg.holders).into_iter().filter(|h| *h != e.id).collect(),
            })
            .collect()
    }

    /// The address the newest address record of `id` states, for a node this one
    /// does not dial there (an onion address without a Tor module): where it runs
    /// is still what it states.
    fn recorded_address(&self, id: &Identity) -> Option<String> {
        let (_, m) = self.watch.find(id)?;
        let bytes = self.journal.read(crate::journal::Log::Address, m.address_at)?;
        n333_msg::open_signed::<n333_msg::Address>(&bytes).ok()?.body.addr
    }
}
