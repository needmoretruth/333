//! Keeping what this node observed after it leaves the attendance window
//! (spec/archive.md, "Keeping past windows"), and serving it.
//!
//! Counting needs only the last 333 epochs, so the watch table forgets each
//! epoch as it slides out. A node whose user gives it room (`Config::history`,
//! 333 windows in 333 Standard, none in the nano) writes each epoch's marks into
//! the file of its 333-epoch window as the epoch leaves, so what it observed
//! runs on without a gap from its history into its window, and an archive that
//! started late or was off for longer than a window fills those epochs from it.
//! The files are on disk only: one is read while an epoch leaves or a History
//! is answered, and dropped again. Each is at most 56 bytes and 90 bytes per
//! identity watched in that window; past `history` windows the oldest goes.

use crate::command::ConnId;
use crate::engine::Engine;
use crate::journal::{Journal, Log};
use crate::platform::Platform;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use n333_msg::{History, Observed, RECENT_PAGE, REFUSED_NO_WINDOW, SERVED, Seen, WINDOW, runs, window_end};
use n333_rules::BASE_RULE;
use n333_wire::{Frame, Identity, Kind};

/// The storage key of the list of windows kept (8 bytes each, oldest first).
pub(crate) const KEPT_KEY: &str = "history";

/// The most bytes of observations one page carries (as for Recent).
const PAGE_BYTES: usize = 60 << 10;

/// Bytes of one row: identity, first seen, since, rule and the window's bits.
const ROW: usize = 32 + 4 + 4 + 2 + 48;

/// One bit per epoch of an aligned window, bit `i` the epoch `333 w + i`.
type Bits = [u64; 6];

fn get(b: &Bits, i: u64) -> bool {
    usize::try_from(i / 64).ok().and_then(|w| b.get(w)).is_some_and(|x| x & (1 << (i % 64)) != 0)
}

/// Whether epoch `e` is set in the bits of the window starting at `start`.
fn inside(b: &Bits, start: u64, e: u64) -> bool {
    e.checked_sub(start).is_some_and(|i| get(b, i))
}

fn set(b: &mut Bits, i: u64) {
    if let Some(x) = usize::try_from(i / 64).ok().and_then(|w| b.get_mut(w)) {
        *x |= 1 << (i % 64);
    }
}

fn bits_to(out: &mut Vec<u8>, b: &Bits) {
    for w in b {
        out.extend_from_slice(&w.to_be_bytes());
    }
}

fn bits_from(bytes: &[u8]) -> Option<Bits> {
    let mut b = [0u64; 6];
    for (w, c) in b.iter_mut().zip(bytes.chunks_exact(8)) {
        *w = u64::from_be_bytes(c.try_into().ok()?);
    }
    (bytes.len() == 48).then_some(b)
}

/// What this node observed of one identity in one kept window.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    id: Identity,
    first_seen: u32,
    since: u32,
    rule: u16,
    present: Bits,
}

/// One kept window: the epochs this node ran through, and a row per identity
/// it watched or counted present then, sorted by identity.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    window: u64,
    ran: Bits,
    rows: Vec<Row>,
}

impl Kept {
    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(56 + self.rows.len() * ROW);
        out.extend_from_slice(&self.window.to_be_bytes());
        bits_to(&mut out, &self.ran);
        for r in &self.rows {
            out.extend_from_slice(&r.id.0);
            out.extend_from_slice(&r.first_seen.to_be_bytes());
            out.extend_from_slice(&r.since.to_be_bytes());
            out.extend_from_slice(&r.rule.to_be_bytes());
            bits_to(&mut out, &r.present);
        }
        out
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let window = u64::from_be_bytes(bytes.get(..8)?.try_into().ok()?);
        let ran = bits_from(bytes.get(8..56)?)?;
        let rest = bytes.get(56..)?;
        let mut rows = Vec::with_capacity(rest.len() / ROW);
        for c in rest.chunks_exact(ROW) {
            let (id, c) = c.split_at(32);
            let (seen, c) = c.split_at(4);
            let (since, c) = c.split_at(4);
            let (rule, present) = c.split_at(2);
            rows.push(Row {
                id: Identity(id.try_into().ok()?),
                first_seen: u32::from_be_bytes(seen.try_into().ok()?),
                since: u32::from_be_bytes(since.try_into().ok()?),
                rule: u16::from_be_bytes(rule.try_into().ok()?),
                present: bits_from(present)?,
            });
        }
        (rest.len() % ROW == 0).then_some(Self { window, ran, rows })
    }
}

fn key(window: u64) -> String {
    format!("history-{window}")
}

impl<J: Journal, P: Platform> Engine<J, P> {
    /// The windows kept, oldest first.
    fn kept_windows(&self) -> Vec<u64> {
        self.journal.get(KEPT_KEY).unwrap_or_default().chunks_exact(8).filter_map(|c| c.try_into().ok().map(u64::from_be_bytes)).collect()
    }

    /// Reads which windows are kept, when the node starts, and drops at once
    /// what its user no longer gives room for (a lower `history`, or 0).
    pub(crate) fn load_kept(&mut self) {
        let mut held = self.kept_windows();
        let most = usize::try_from(self.cfg.history).unwrap_or(usize::MAX);
        if held.len() > most {
            let gone: Vec<u64> = held.drain(..held.len() - most).collect();
            for w in gone {
                self.journal.remove(&key(w));
            }
            self.write_kept(&held);
        }
        self.serving.kept_from = held.first().copied();
    }

    /// Writes the list of windows kept.
    fn write_kept(&mut self, held: &[u64]) {
        if held.is_empty() {
            self.journal.remove(KEPT_KEY);
            return;
        }
        let out: Vec<u8> = held.iter().flat_map(|w| w.to_be_bytes()).collect();
        self.journal.put(KEPT_KEY, &out);
    }

    /// How far back what this node observed reaches, in epochs before the
    /// current one: to the first epoch of its oldest kept window, or of the
    /// window of the first epoch it ran in when none has left yet (that window
    /// is the first it will keep). It grows by one an epoch, so the asker adds
    /// the epochs since the record as for Recent; when the oldest window is
    /// dropped it shrinks until the next record, and the asker learns it from
    /// a refusal.
    pub(crate) fn kept_epochs(&self) -> u32 {
        let (base, ran) = (self.watch.base(), self.watch.ran_window());
        let first_ran = (base.saturating_sub(WINDOW - 1)..=base).find(|e| ran.get(base, *e));
        // A node that has run in no epoch yet is about to run in this one.
        let from = self.serving.kept_from.or(first_ran.map(|e| e / WINDOW)).unwrap_or(self.epoch / WINDOW) * WINDOW;
        u32::try_from(self.epoch.saturating_sub(from)).unwrap_or(u32::MAX)
    }

    /// Keeps the marks of every epoch that leaves the attendance window when it
    /// moves on to end at `to`. Call it before the watch table advances.
    pub(crate) fn keep_leaving(&mut self, to: u64) {
        if self.cfg.history == 0 {
            return;
        }
        let base = self.watch.base();
        // The window ends at `base` now and at `to` next: the epochs from its
        // oldest now up to its oldest next leave it.
        let (lo, hi) = (base.saturating_sub(WINDOW - 1), to.saturating_sub(WINDOW - 1).min(base + 1));
        let mut w = lo / WINDOW;
        while w * WINDOW < hi {
            self.keep_range(w, lo.max(w * WINDOW), hi.min((w + 1) * WINDOW));
            w += 1;
        }
    }

    /// Writes the marks of epochs `from..until` of window `w` into its file.
    fn keep_range(&mut self, w: u64, from: u64, until: u64) {
        let (ran, base, start) = (*self.watch.ran_window(), self.watch.base(), w * WINDOW);
        let ran_any = (from..until).any(|e| ran.get(base, e));
        if !ran_any && !self.watch.iter().any(|m| (from..until).any(|e| m.present.get(base, e))) {
            return;
        }
        let mut kept = self.journal.get(&key(w)).and_then(|b| Kept::from_bytes(&b)).filter(|k| k.window == w);
        let kept = kept.get_or_insert_with(|| Kept { window: w, ran: [0; 6], rows: Vec::new() });
        for e in (from..until).filter(|e| ran.get(base, *e)) {
            set(&mut kept.ran, e - start);
        }
        for m in self.watch.iter() {
            let watched = ran_any && u64::from(m.since) < until;
            let present: Vec<u64> = (from..until).filter(|e| m.present.get(base, *e)).collect();
            if !watched && present.is_empty() {
                continue;
            }
            let i = match kept.rows.binary_search_by(|r| r.id.cmp(&m.id)) {
                Ok(i) => i,
                Err(i) => {
                    let rule = self.serving.rules.get(&m.id).copied().unwrap_or(BASE_RULE);
                    kept.rows.insert(i, Row { id: m.id, first_seen: m.first_seen, since: m.since, rule, present: [0; 6] });
                    i
                }
            };
            if let Some(r) = kept.rows.get_mut(i) {
                r.first_seen = r.first_seen.min(m.first_seen);
                for e in present {
                    set(&mut r.present, e - start);
                }
            }
        }
        let bytes = kept.to_bytes();
        self.journal.put(&key(w), &bytes);
        self.note_kept(w);
    }

    /// Adds `w` to the windows kept and drops the oldest past `history`.
    fn note_kept(&mut self, w: u64) {
        let mut held = self.kept_windows();
        if held.contains(&w) {
            return;
        }
        held.push(w);
        held.sort_unstable();
        let most = usize::try_from(self.cfg.history).unwrap_or(usize::MAX);
        while held.len() > most {
            let old = held.remove(0);
            self.journal.remove(&key(old));
        }
        self.write_kept(&held);
        self.serving.kept_from = held.first().copied();
    }

    /// Answers a History: one page of a kept window, or a refusal that says why.
    pub(crate) fn on_history(&mut self, conn: ConnId, h: &History) -> bool {
        let epoch = self.epoch;
        self.serving.roll(epoch);
        let source = self.conns.get(&conn).map_or(0, |c| c.source);
        let answer = match self.admit(conn) {
            Ok((p, established)) => {
                let o = self.history_page(h).unwrap_or(Observed { refused: REFUSED_NO_WINDOW, ..Observed::default() });
                let f = Frame::of(Kind::Observed.number(), &o);
                self.serving.charge(p, source, established, f.to_bytes().len() as u64);
                self.serving.refused += u64::from(o.refused != SERVED);
                f
            }
            Err(code) => {
                self.serving.refused += 1;
                Frame::of(Kind::Observed.number(), &Observed { refused: code, ..Observed::default() })
            }
        };
        self.send(conn, &answer);
        true
    }

    /// One page of kept window `h.window` after `h.after`, if it is kept.
    fn history_page(&self, h: &History) -> Option<Observed> {
        if self.cfg.history == 0 || !self.kept_windows().contains(&h.window) {
            return None;
        }
        let kept = Kept::from_bytes(&self.journal.get(&key(h.window))?).filter(|k| k.window == h.window)?;
        let (closed, start) = (window_end(h.window), h.window * WINDOW);
        let mut o = Observed { refused: SERVED, closed, ran: runs(|e| inside(&kept.ran, start, e), closed), seen: Vec::new(), more: false };
        let most = usize::from(h.most.clamp(1, RECENT_PAGE));
        let mut bytes = 0;
        for r in kept.rows.iter().filter(|r| h.after.is_none_or(|a| r.id > a)) {
            if o.seen.len() == most || bytes >= PAGE_BYTES {
                o.more = true;
                break;
            }
            let watched = self.watch.find(&r.id).map(|(_, e)| e.inception_at);
            let s = Seen {
                identity: r.id,
                first_seen: u64::from(r.first_seen),
                since: u64::from(r.since),
                rule: r.rule,
                present: runs(|e| inside(&r.present, start, e), closed),
                value: None,
                document: watched.filter(|_| h.documents).and_then(|at| self.journal.read(Log::Inception, at)),
                proof: self.duplicity.get(&r.id).and_then(|(at, _)| self.journal.read(Log::Equivocation, *at)),
            };
            bytes += 64 + 3 * s.present.len() + s.document.as_ref().map_or(0, Vec::len) + s.proof.as_ref().map_or(0, Vec::len);
            o.seen.push(s);
        }
        Some(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_window_reads_back_and_refuses_a_torn_file() {
        let mut present = [0; 6];
        set(&mut present, 0);
        set(&mut present, 332);
        let k =
            Kept { window: 7, ran: [u64::MAX, 0, 0, 0, 0, 1], rows: alloc::vec![Row { id: Identity([0x33; 32]), first_seen: 5, since: 6, rule: 1, present }] };
        let b = k.to_bytes();
        assert_eq!(b.len(), 56 + ROW);
        assert_eq!(Kept::from_bytes(&b), Some(k));
        assert!(Kept::from_bytes(&b[..b.len() - 1]).is_none());
        assert!(get(&present, 332) && !get(&present, 331));
    }

    #[test]
    fn a_window_of_a_full_watch_table_is_270_kb() {
        // K = 3,000 (a PC's default): 270 KB a window, so 333 Standard's 333
        // windows are at most 90 MB; K = 300 (a board's) a tenth of that.
        for (k, bytes) in [(300, 27_056), (3_000, 270_056)] {
            let rows = (0..k).map(|i: u32| Row { id: Identity([0; 32]), first_seen: i, since: i, rule: 1, present: [u64::MAX; 6] }).collect();
            assert_eq!(Kept { window: 1, ran: [0; 6], rows }.to_bytes().len(), bytes);
        }
    }
}
