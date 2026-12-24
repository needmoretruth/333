//! Dialling an identity this node does not watch, by its address record as another
//! node told it (spec/messages.md 7.5): for the module that carries letters, whose
//! nodes learn of each other long before their own records reach them.
//!
//! The record is only read. It adds nobody to the table, so nothing told this way
//! counts, is passed on or is dialled for anything of the network's own.

use crate::command::Seal;
use crate::door::is_door;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::string::String;
use alloc::vec::Vec;
use n333_msg::{Address, open_canonical};
use n333_roll::NONE;
use n333_wire::{Identity, Prefix};

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The newest address record of `id`, when this node dials it by one.
    #[must_use]
    pub fn address_record(&self, id: &Identity) -> Option<Vec<u8>> {
        self.way_to(id)?;
        self.journal.read(Log::Address, self.watch.find(id)?.1.address_at)
    }

    /// How to dial `id` ([`Self::way_to`]), by `record` unless this node holds a
    /// record of it as new. `None` for a record that is not `id`'s, or of a node
    /// this one does not get through to.
    pub fn way_by(&mut self, id: &Identity, record: &[u8]) -> Option<(String, Seal, Option<Identity>)> {
        let known = self.way_to(id);
        let o = open_canonical::<Address>(record).ok()?;
        let inc = o.body.document()?;
        let holds = inc.identity() == *id
            && !self.is_local(id)
            && self.rule_known(o.body.rule)
            && o.body.epoch <= self.epoch + 1
            && id.prefix() == Prefix::Faithful
            && inc.created >= self.floor()
            && inc.created <= self.epoch + 1
            && !self.crossed_from(id);
        let stated = self.watch.find(id).map_or(NONE, |(_, m)| m.stated);
        if !holds || stated != NONE && u64::from(stated) >= o.body.epoch {
            return known.filter(|_| holds);
        }
        // Watched or not, only the key it signs with now counts here.
        self.admit_document(id, &inc).ok()?;
        self.check_address(id, &inc, &o.signed, true).ok()?;
        let (addr, key) = (o.body.addr.clone()?, o.body.key?);
        let door = is_door(&o.body);
        let own = self.cfg.listen.as_ref() == Some(&addr);
        (!own && self.gets_through(&addr, true, o.body.only)).then_some((addr, Seal::Key(key), door.then_some(*id)))
    }
}
