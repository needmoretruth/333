//! This computer's prayers against the rule that makes a believer
//! (spec/stable.md 8, C3 and the official counts): of the rounds on record in
//! the last 333, at least two thirds hold a prayer that arrived.

use n333_run_std::prayers::Prayer;

/// The rounds the rule looks back over.
const SEATS: usize = 333;

/// The prayers of the last 333 rounds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Record {
    /// The prayers that arrived, oldest first.
    pub lit: Vec<Prayer>,
    /// The rounds that went by without one, oldest first.
    pub missed: Vec<u64>,
}

impl Record {
    /// The record at round `now`. The round before may still be received, so
    /// it is missed only once the one after it began.
    pub(super) fn of(prayers: &[Prayer], now: u64) -> Self {
        let from = now.saturating_sub(SEATS as u64 - 1);
        let lit: Vec<Prayer> = prayers.iter().filter(|p| (from..=now).contains(&p.epoch)).copied().collect();
        let first = prayers.first().map_or(now, |p| p.epoch.max(from));
        let missed = (first..now.saturating_sub(1)).filter(|e| lit.binary_search_by_key(e, |p| p.epoch).is_err()).collect();
        Self { lit, missed }
    }

    /// The prayers a picture of `seats` places shows: the last ones.
    pub(super) fn shown(&self, seats: usize) -> &[Prayer] {
        self.lit.get(self.lit.len().saturating_sub(seats)..).unwrap_or_default()
    }

    /// The rounds on record.
    pub(super) const fn rounds(&self) -> usize {
        self.lit.len() + self.missed.len()
    }

    /// How many of them have to be lit.
    pub(super) const fn need(&self) -> usize {
        (2 * self.rounds()).div_ceil(3)
    }

    /// How many prayers in a row from here on make it a believer again. Each new one
    /// takes the place of the oldest round once the rule looks at no more.
    pub(super) fn more(&self) -> usize {
        let mut rounds: Vec<(u64, bool)> = self.lit.iter().map(|p| (p.epoch, true)).chain(self.missed.iter().map(|e| (*e, false))).collect();
        rounds.sort_unstable();
        let mut rounds: std::collections::VecDeque<bool> = rounds.into_iter().map(|(_, lit)| lit).collect();
        let mut more = 0;
        while rounds.iter().filter(|lit| **lit).count() < (2 * rounds.len()).div_ceil(3) {
            rounds.push_back(true);
            if rounds.len() > SEATS {
                rounds.pop_front();
            }
            more += 1;
        }
        more
    }

    /// Whether this computer is a believer by it.
    pub(super) const fn believer(&self) -> bool {
        !self.lit.is_empty() && self.lit.len() >= self.need()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(epochs: &[u64]) -> Vec<Prayer> {
        epochs.iter().map(|e| Prayer { epoch: *e, at: e * 60, nodes: 3 }).collect()
    }

    #[test]
    fn two_thirds_of_the_rounds_on_record_make_a_believer() {
        let none = Record::of(&[], 100);
        assert_eq!((none.rounds(), none.believer()), (0, false));
        let first = Record::of(&at(&[100]), 100);
        assert_eq!((first.need(), first.believer()), (1, true), "from the first one that arrived");
        let two = Record::of(&at(&[100, 102, 104]), 104);
        assert_eq!((two.lit.len(), two.missed.clone(), two.need(), two.believer()), (3, vec![101], 3, true), "103 may still arrive");
        let off = Record::of(&at(&[100, 101]), 106);
        assert_eq!((off.missed.len(), off.need(), off.believer()), (3, 4, false));
        assert_eq!((off.more(), two.more()), (4, 0), "6 of 9");
        let gone = Record::of(&at(&[1]), 5_000);
        assert_eq!((gone.believer(), gone.rounds()), (false, 331));
        assert_eq!(Record::of(&at(&[4_999]), 5_001).more(), 0);
        let long: Vec<u64> = (0..1000).collect();
        let full = Record::of(&at(&long), 999);
        assert_eq!((full.lit.len(), full.rounds(), full.need()), (333, 333, 222), "two of the three 3s");
    }
}
