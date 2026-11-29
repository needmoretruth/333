//! Joining: a newcomer asks a member, the member enrolls it.

use crate::command::{Command, ConnId, Event};
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use n333_crypto::domain;
use n333_msg::{Enrollment, Item, JoinAnswer, JoinRequest, Refusal};
use n333_rules::BASE_RULE;
use n333_wire::{Frame, Inception, Kind, Prefix};

/// How many newcomers one member may enroll per epoch.
///
/// FROZEN (rule 1, admission bound, owner B38): one. Every node refuses a second
/// enrollment by the same giver in the same epoch, so the roll can grow at most by
/// its own size each epoch. That still lets a group double every epoch; the
/// verifier age requirement keeps such a group out of the draw for its first 333
/// epochs, and the slice-2 simulation measures what that is worth.
pub const ENROLL_PER_EPOCH: u32 = 1;

/// Milliseconds a heretic (`666`, `111`) waits for its refusal (SPEC 4.3).
const HERESY_DELAY_MS: u32 = 333;

impl<J: Journal, P: Platform> Engine<J, P> {
    /// Makes local identity 0 the founder: the genesis identity, enrolled by itself
    /// in the current epoch, an ordinary member from then on (D-91).
    pub fn found(&mut self) -> bool {
        let epoch = self.epoch;
        let (Some(l), Some(proof)) = (self.locals.first(), self.prove_local(0, epoch)) else {
            return false;
        };
        let id = l.id;
        let body = Enrollment { rule: BASE_RULE, epoch, giver: id, inception: l.inception.to_bytes().to_vec(), proof };
        self.genesis = Some(id);
        self.journal.put("genesis", &id.0);
        let Some(bytes) = self.sign_record(0, domain::REC_ENROLL, &body) else {
            return false;
        };
        self.take(&Item { kind: Kind::Enrollment.number(), bytes });
        self.refresh_records(epoch);
        self.roll.find(&id).is_some()
    }

    fn answer(&mut self, conn: ConnId, result: Result<Item, Refusal>, delay_ms: u32) {
        let Some(genesis) = self.genesis else { return };
        let frame = Frame::of(Kind::JoinAnswer.number(), &JoinAnswer { genesis, result });
        self.out.push(Command::Send { conn, bytes: frame.to_bytes(), delay_ms });
    }

    pub(crate) fn on_join_request(&mut self, conn: ConnId, r: &JoinRequest) -> bool {
        let members: alloc::vec::Vec<usize> = (0..self.locals.len()).filter(|i| self.locals.get(*i).is_some_and(|l| self.roll.find(&l.id).is_some())).collect();
        if members.is_empty() {
            self.answer(conn, Err(Refusal::NotMember), 0);
            return true;
        }
        // A local member that has not enrolled anybody this epoch gives.
        let epoch = self.epoch;
        let free = members.iter().copied().find(|i| self.locals.get(*i).is_some_and(|l| !self.gave.contains_key(&(l.id, epoch))));
        let Some(local) = free else {
            self.answer(conn, Err(Refusal::Busy), 0);
            return true;
        };
        let Some(inc) = Inception::from_bytes(&r.inception) else {
            return false;
        };
        match inc.identity().prefix() {
            Prefix::Heresy => self.answer(conn, Err(Refusal::Heresy), HERESY_DELAY_MS),
            Prefix::Plain => self.answer(conn, Err(Refusal::Prefix), 0),
            Prefix::Faithful => self.enroll(conn, local, &inc, r),
        }
        true
    }

    fn enroll(&mut self, conn: ConnId, local: usize, inc: &Inception, r: &JoinRequest) {
        let id = inc.identity();
        if let Some((_, m)) = self.roll.find(&id) {
            let at = m.enrollment_at;
            let item = self.journal.read(Log::Enrollment, at).map(|bytes| Item { kind: Kind::Enrollment.number(), bytes });
            return self.answer(conn, item.ok_or(Refusal::Invalid), 0);
        }
        let proves = crate::accept::leaf_of(inc, &inc.root, r.epoch, &r.proof).is_some();
        if r.epoch != self.epoch || !proves {
            return self.answer(conn, Err(Refusal::Invalid), 0);
        }
        let Some(giver) = self.locals.get(local).map(|l| l.id) else {
            return;
        };
        let body = Enrollment { rule: BASE_RULE, epoch: self.epoch, giver, inception: r.inception.clone(), proof: r.proof.clone() };
        let Some(bytes) = self.sign_record(local, domain::REC_ENROLL, &body) else {
            return;
        };
        let item = Item { kind: Kind::Enrollment.number(), bytes };
        if self.take(&item) == crate::accept::Outcome::Stored {
            self.log(Event::Enrolled { identity: id });
            self.answer(conn, Ok(item), 0);
        } else {
            self.answer(conn, Err(Refusal::Invalid), 0);
        }
    }

    pub(crate) fn on_join_answer(&mut self, conn: ConnId, a: JoinAnswer) -> bool {
        let joining = matches!(self.conns.get(&conn).map(|c| &c.purpose), Some(crate::conn::Purpose::Join));
        if !joining || self.joining.is_none() {
            return true;
        }
        match a.result {
            Ok(item) => {
                self.genesis = Some(a.genesis);
                self.journal.put("genesis", &a.genesis.0);
                self.joining = None;
                self.log(Event::Joined { accepted: true });
                self.take_items(alloc::vec![item]);
                self.start_recon(conn);
            }
            Err(r) => {
                self.log(Event::Joined { accepted: false });
                if r != Refusal::Busy {
                    self.joining = None;
                    self.refused = Some(r);
                }
                self.close(conn);
            }
        }
        true
    }
}
