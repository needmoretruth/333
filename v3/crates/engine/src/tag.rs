//! Tags (spec/stable.md 11): this node's own, said with its leaves; those of
//! the identities it watches, taken while their key is still secret, checked
//! once the next leaf reveals it, and passed on in answers to pulls; and the
//! distribution of the checked ones over this node's sample.
//!
//! Nothing here is counted or voted: a tag changes nobody's presence, and the
//! distribution is only what this node sees in its sample.

use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::Journal;
use crate::platform::Platform;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use n333_msg::{MAX_CANDIDATES, Said, Tag, Tagged, Tags, Told, checks, say};
use n333_presence::Value;
use n333_roll::Watch;
use n333_rules::{distance, epoch_start};
use n333_wire::{CAP_TAGS, Frame, Identity, Kind, MAX_FRAME};

/// Epochs a checked tag stays shown after the epoch it is of. The tag of `e` is
/// checked when the leaf of `e + 1` comes, so it is shown from `e + 1` on; two
/// epochs keep it through one epoch whose tag did not come, and a tag the user
/// cleared is gone within three.
const SHOWN_FOR: u64 = 2;

/// The most tags one Tags frame carries: well under half the frame limit, like
/// a Leaves frame (a tag is at most 2 + 9 + 8 bytes).
const TOLD_PER_FRAME: usize = MAX_FRAME / 2 / 24;

/// The tags this node holds.
#[derive(Clone, Debug, Default)]
pub(crate) struct TagBook {
    /// Tags taken and not checked yet, by identity and epoch.
    pending: BTreeMap<(Identity, u64), Vec<Said>>,
    /// The newest checked tag of each watched identity, and its epoch.
    shown: BTreeMap<Identity, (u64, Tag)>,
    /// Each local identity's tag of the current epoch, made once an epoch.
    own: BTreeMap<Identity, (u64, Said)>,
}

impl TagBook {
    /// The bytes it holds for `id`.
    pub(crate) fn held(&self, id: &Identity) -> usize {
        let own = self.own.get(id).map_or(0, |_| size_of::<(Identity, (u64, Said))>());
        own + self.shown.get(id).map_or(0, |_| size_of::<(Identity, (u64, Tag))>())
    }

    /// The tag of `id` is this node's to say no longer.
    pub(crate) fn forget_own(&mut self, id: &Identity) {
        self.own.remove(id);
        self.shown.remove(id);
    }
}

/// How the identities of this node's sample counted present in the epoch
/// before are tagged. Every count is of identities, not of people: a user with
/// many identities is many here, as in every count of 333.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spread {
    /// This node's own tag, as its user set it.
    pub own: Tag,
    /// Identities of the sample counted present in the epoch before: what each
    /// share below is a share of.
    pub counted: u32,
    /// Of those, how many showed a checked tag.
    pub tagged: u32,
    /// Counts by whole affiliation (place and number), most first.
    pub affiliations: Vec<((u32, Option<u32>), u32)>,
    /// Counts by place alone, most first.
    pub places: Vec<(u32, u32)>,
    /// Counts by message, most first.
    pub words: Vec<(u32, u32)>,
}

/// Counts of `keys`, most first (then by key).
fn ranked<K: Ord + Copy>(keys: impl Iterator<Item = K>) -> Vec<(K, u32)> {
    let mut counts: BTreeMap<K, u32> = BTreeMap::new();
    for k in keys {
        *counts.entry(k).or_default() += 1;
    }
    let mut out: Vec<(K, u32)> = counts.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The tag this node's identities say.
    #[must_use]
    pub const fn tag(&self) -> Tag {
        self.cfg.tag
    }

    /// Sets the tag this node's identities say, from now on (the user changed
    /// it). It reaches the network with the next leaves pushed; until then the
    /// ones of this epoch go out with the tag made at its start.
    pub fn set_tag(&mut self, tag: Tag) {
        if tag.is_valid() && tag != self.cfg.tag {
            self.cfg.tag = tag;
            self.own_tags();
        }
    }

    /// Whether this node sends tags on `conn`: it keeps tags, and the peer
    /// listed capability 8 or has not said yet. A push goes out right after this
    /// node's Hello on a connection it opened, before the peer's Hello is back;
    /// a peer that does not know kind 28 skips the frame. The nodes that do not
    /// list capability 8 (a board) open their connections themselves, so their
    /// Hello is always read before anything is sent to them.
    pub(crate) fn tags_to(&self, conn: ConnId) -> bool {
        self.cfg.tags && self.conns.get(&conn).is_some_and(|c| c.peer.as_ref().is_none_or(|h| h.caps.0.contains(&CAP_TAGS)))
    }

    /// Whether a tag of `epoch` is taken now: it is of the current epoch, and the
    /// first half of it has not passed, so the chain value of the next epoch that
    /// checks it is still secret even to a peer whose clock runs half an epoch
    /// ahead of this one.
    fn taking(&self, epoch: u64) -> bool {
        let half = u64::from(self.cfg.net / 2);
        self.cfg.tags && epoch == self.epoch && self.now < epoch_start(epoch, self.cfg.net).saturating_add(half)
    }

    /// Takes `said` as a tag of watched identity `id` in the current epoch until
    /// it is checked. One the identity pushed itself takes the place of the rest.
    fn take_tag(&mut self, id: Identity, epoch: u64, said: Said, from_owner: bool) {
        if !said.tag.is_valid() || self.watch.find(&id).is_none() || self.local_ids.contains_key(&id) {
            return;
        }
        let list = self.tags.pending.entry((id, epoch)).or_default();
        if from_owner {
            *list = alloc::vec![said];
        } else if !list.contains(&said) && list.len() < MAX_CANDIDATES {
            list.push(said);
        }
    }

    /// A tag pushed with a leaf.
    pub(crate) fn on_tagged(&mut self, conn: ConnId, t: &Tagged) -> bool {
        if self.taking(t.epoch) {
            let owner = self.conns.get(&conn).and_then(crate::conn::Conn::peer_identity) == Some(t.identity);
            self.take_tag(t.identity, t.epoch, t.said, owner);
        }
        true
    }

    /// Tags answering this node's pull, each at the place of the identity the
    /// pull named there (as in [`Self::on_leaves`]).
    pub(crate) fn on_tags(&mut self, conn: ConnId, t: Tags) -> bool {
        if !self.taking(t.epoch) {
            return true;
        }
        let Some(c) = self.conns.get(&conn) else {
            return false;
        };
        let lists: Vec<Vec<Identity>> = c.asked.iter().filter(|a| a.epoch == t.epoch).map(|a| a.ids.clone()).collect();
        for told in t.told {
            let at = usize::try_from(told.at).unwrap_or(usize::MAX);
            for id in lists.iter().filter_map(|ids| ids.get(at).copied()) {
                self.take_tag(id, t.epoch, told.said, false);
            }
        }
        true
    }

    /// `id`'s leaf of `epoch` was kept: its value is the key of the tags taken
    /// of the epoch before, so those are checked now and the one that checks is
    /// shown.
    pub(crate) fn check_tags(&mut self, id: &Identity, epoch: u64, value: &Value) {
        let Some(before) = epoch.checked_sub(1) else {
            return;
        };
        let Some(list) = self.tags.pending.remove(&(*id, before)) else {
            return;
        };
        if let Some(s) = list.into_iter().find(|s| checks(s, value, id, before))
            && self.tags.shown.get(id).is_none_or(|(e, _)| *e < before)
        {
            self.tags.shown.insert(*id, (before, s.tag));
        }
    }

    /// The tag shown of `old` is shown of `new`: a crossing renamed it.
    pub(crate) fn rename_tag(&mut self, old: &Identity, new: Identity) {
        if let Some(t) = self.tags.shown.remove(old) {
            self.tags.shown.insert(new, t);
        }
    }

    /// Makes each live local identity's tag of the current epoch (keyed by its
    /// chain value of the next), and shows it here at once: a node knows its own.
    pub(crate) fn own_tags(&mut self) {
        let (epoch, tag) = (self.epoch, self.cfg.tag);
        for local in 0..self.locals.len() {
            let Some(id) = self.locals.get(local).map(|l| l.id) else {
                continue;
            };
            if tag.is_empty() || !self.live(local) {
                self.tags.own.remove(&id);
                self.tags.shown.remove(&id);
                continue;
            }
            self.tags.shown.insert(id, (epoch, tag));
            // The value of the next epoch is in the next batch at a batch's end:
            // without it stored yet, this epoch's tag is not said.
            match self.own_value(local, epoch.saturating_add(1)) {
                Some(next) => self.tags.own.insert(id, (epoch, say(&next, &id, epoch, tag))),
                None => self.tags.own.remove(&id),
            };
        }
        // The names prayed for from a kit say what this node says; a kit ends with
        // a prayer whose tag nothing can key.
        for (id, next) in self.guest_keys() {
            match next.filter(|_| !tag.is_empty()) {
                Some(next) => {
                    self.tags.shown.insert(id, (epoch, tag));
                    self.tags.own.insert(id, (epoch, say(&next, &id, epoch, tag)));
                }
                None => self.tags.forget_own(&id),
            }
        }
    }

    /// The Tag frame that pushes local identity `id`'s tag of the current epoch,
    /// if it has one and the peer on `conn` takes tags.
    pub(crate) fn own_tag_frame(&self, conn: ConnId, id: &Identity) -> Option<Vec<u8>> {
        let (epoch, said) = *self.tags.own.get(id).filter(|(e, _)| *e == self.epoch)?;
        self.tags_to(conn).then(|| Frame::of(Kind::Tag.number(), &Tagged { identity: *id, epoch, said }).to_bytes())
    }

    /// The tags this node passes on of `id` in an answer to a pull of `epoch`:
    /// its own if it runs `id`, otherwise those it took and has not checked yet
    /// (it cannot tell the true one before the next leaf). None once the first
    /// half of the epoch passed: the asker would not take them.
    pub(crate) fn tags_of(&self, id: &Identity, epoch: u64) -> Vec<Said> {
        if !self.taking(epoch) {
            return Vec::new();
        }
        if let Some((e, said)) = self.tags.own.get(id) {
            return if *e == epoch { alloc::vec![*said] } else { Vec::new() };
        }
        self.tags.pending.get(&(*id, epoch)).cloned().unwrap_or_default()
    }

    /// Sends the tags answering a pull, in frames of at most [`TOLD_PER_FRAME`],
    /// and counts them against the shares like the leaves (`crate::answer`).
    pub(crate) fn send_tags(&mut self, conn: ConnId, epoch: u64, told: Vec<Told>) {
        for part in told.chunks(TOLD_PER_FRAME) {
            let f = Frame::of(Kind::Tags.number(), &Tags { epoch, told: part.to_vec() });
            self.charge_answer(conn, u64::try_from(f.to_bytes().len()).unwrap_or(u64::MAX));
            self.send(conn, &f);
        }
    }

    /// At an epoch's start: tags whose leaf can no longer come, and those of
    /// identities no longer watched, are dropped.
    pub(crate) fn prune_tags(&mut self) {
        let epoch = self.epoch;
        let Self { tags, watch, .. } = self;
        // A leaf of `e + 1` counts until the end of `e + 2`.
        tags.pending.retain(|(id, e), _| e.saturating_add(2) >= epoch && watch.find(id).is_some());
        tags.shown.retain(|id, (e, _)| e.saturating_add(SHOWN_FOR) >= epoch && watch.find(id).is_some());
    }

    /// The checked tag `id` shows now, if any.
    #[must_use]
    pub fn shown_tag(&self, id: &Identity) -> Option<Tag> {
        self.tags.shown.get(id).filter(|(e, _)| e.saturating_add(SHOWN_FOR) >= self.epoch).map(|(_, t)| *t)
    }

    /// How the identities of the sample counted present in the epoch before are
    /// tagged: the same identities the estimate of the network counts
    /// (`Watch::estimate`), so a share times the estimate is a weight in the
    /// whole network.
    #[must_use]
    pub fn spread(&self) -> Spread {
        let Some(before) = self.epoch.checked_sub(1) else {
            return Spread { own: self.cfg.tag, ..Spread::default() };
        };
        let (base, centre, reach) = (self.watch.base(), self.watch.centre(), self.watch.reach());
        let counted: Vec<&n333_roll::Entry> =
            self.watch.iter().filter(|e| Watch::in_sample(e, before) && distance(e.key, centre) < reach && e.present.get(base, before)).collect();
        let tags: Vec<Tag> = counted.iter().filter_map(|e| self.shown_tag(&e.id)).filter(|t| !t.is_empty()).collect();
        let affiliated = tags.iter().map(Tag::affiliation).filter(|a| *a != (0, None));
        Spread {
            own: self.cfg.tag,
            counted: u32::try_from(counted.len()).unwrap_or(u32::MAX),
            tagged: u32::try_from(tags.len()).unwrap_or(u32::MAX),
            affiliations: ranked(affiliated),
            places: ranked(tags.iter().map(|t| t.place).filter(|p| *p != 0)),
            words: ranked(tags.iter().map(|t| t.word).filter(|w| *w != 0)),
        }
    }
}
