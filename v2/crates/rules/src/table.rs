//! The rule table: how a change to the rules switches on while the network runs.
//!
//! Every record names the rule it was made under. A rule other than the base rule
//! switches on at the first epoch that is at or after its earliest epoch and in
//! which at least two thirds of the active peers a node met said in their Hello they
//! are ready for it. Once on, it stays on. A record made under a rule that is
//! unknown, or not yet on, cannot be counted: it is excluded, never taken as
//! silence or as false (design section 10.3).

use alloc::vec::Vec;

/// The base rule: the rules of 3.3.3, always on.
///
/// FROZEN number.
pub const BASE_RULE: u16 = 1;

/// One rule: its number and the earliest epoch it may switch on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The rule number written in records.
    pub number: u16,
    /// The earliest epoch it may switch on.
    pub earliest: u64,
}

/// The rules this build knows. Only the base rule exists in 3.3.3; a later build
/// adds rows here, never changes one.
pub const RULES: &[Rule] = &[Rule { number: BASE_RULE, earliest: 0 }];

/// Whether this build knows rule `number`.
#[must_use]
pub fn known(number: u16) -> bool {
    RULES.iter().any(|r| r.number == number)
}

/// Which rules are on, as one node has seen it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    table: Vec<Rule>,
    on: Vec<(u16, u64)>,
}

impl Default for Rules {
    fn default() -> Self {
        Self::new(RULES)
    }
}

impl Rules {
    /// A view over `table` with only the base rule on (from epoch 0).
    #[must_use]
    pub fn new(table: &[Rule]) -> Self {
        Self { table: table.to_vec(), on: alloc::vec![(BASE_RULE, 0)] }
    }

    /// The rule numbers this node is ready for: every rule it knows.
    #[must_use]
    pub fn ready(&self) -> Vec<u16> {
        self.table.iter().map(|r| r.number).collect()
    }

    /// Records what this epoch's meetings showed: `ready(n)` peers ready for rule `n`
    /// among `met` active peers met. Switches on every rule that qualifies.
    pub fn observe(&mut self, epoch: u64, met: usize, ready: impl Fn(u16) -> usize) {
        for rule in &self.table {
            if self.on.iter().any(|(n, _)| *n == rule.number) || epoch < rule.earliest || met == 0 {
                continue;
            }
            if 3 * ready(rule.number) >= 2 * met {
                self.on.push((rule.number, epoch));
            }
        }
    }

    /// Whether a record of rule `number` about `epoch` can be counted.
    #[must_use]
    pub fn counts(&self, number: u16, epoch: u64) -> bool {
        self.on.iter().any(|(n, since)| *n == number && *since <= epoch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::{Tally, Verdict};

    const TABLE: &[Rule] = &[Rule { number: BASE_RULE, earliest: 0 }, Rule { number: 2, earliest: 500 }];

    #[test]
    fn base_rule_is_always_on() {
        let r = Rules::default();
        assert!(r.counts(BASE_RULE, 0));
        assert!(known(BASE_RULE));
        assert!(!known(2));
        assert_eq!(r.ready(), alloc::vec![BASE_RULE]);
    }

    #[test]
    fn a_rule_needs_its_epoch_and_two_thirds_ready() {
        let mut r = Rules::new(TABLE);
        r.observe(499, 9, |_| 9);
        assert!(!r.counts(2, 499), "before its earliest epoch");
        r.observe(500, 9, |n| if n == 2 { 5 } else { 9 });
        assert!(!r.counts(2, 500), "5 of 9 is under two thirds");
        r.observe(501, 9, |n| if n == 2 { 6 } else { 9 });
        assert!(r.counts(2, 501));
        assert!(!r.counts(2, 500), "records of epochs before it switched on do not count under it");
        r.observe(502, 9, |_| 0);
        assert!(r.counts(2, 600), "once on, it stays on");
        r.observe(503, 0, |_| 0);
    }

    #[test]
    fn unknown_rule_records_are_excluded_not_absent() {
        // Two drawn verifiers were alive, reachable and silent; but the only record
        // showing one of them alive was made under a rule this node does not know.
        // One counted verifier is not a quorum: excluded, not absent.
        let rules = Rules::default();
        let alive_by = [(0usize, 1u16), (2, 77)];
        let mut t = Tally::default();
        for (slot, rule) in alive_by {
            if rules.counts(rule, 10) {
                t.reachable(slot);
            }
        }
        assert_eq!(t.verdict(), Verdict::Excluded);
        // The same with the known rule everywhere is absent.
        let mut all = Tally::default();
        all.reachable(0);
        all.reachable(2);
        assert_eq!(all.verdict(), Verdict::Absent);
        // And an unknown-rule testimony does not make anybody present.
        let mut p = Tally::default();
        if rules.counts(77, 10) {
            p.present();
        }
        assert_eq!(p.verdict(), Verdict::Excluded);
    }
}
