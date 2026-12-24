//! The bytes a day the user gives (spec/messages.md 8): what this node hands over
//! has a part of its own, and no other node takes more than a quarter of the rest,
//! so whoever floods this node neither stops its letters nor those of others.

use n333_letter::DAY;
use std::collections::HashMap;
use std::time::Instant;

/// The most other nodes whose use is remembered.
const EACH_MOST: usize = 1000;

/// On whose account bytes go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lane {
    /// What this node hands over, its user's or another's alike.
    Hands,
    /// A connection with another node, by the number of its address or its name.
    Of(u64),
}

/// Bytes that fill up all day, at most an eighth of a day of them.
#[derive(Clone, Copy)]
struct Bucket {
    level: f64,
    at: Instant,
}

impl Bucket {
    fn new(rate: f64) -> Self {
        Self { level: rate / 8.0, at: Instant::now() }
    }

    fn fill(&mut self, rate: f64) {
        self.level = (self.level + rate * self.at.elapsed().as_secs_f64() / DAY as f64).min(rate / 8.0);
        self.at = Instant::now();
    }

    /// Seconds until it is not empty.
    fn short(&mut self, rate: f64) -> f64 {
        self.fill(rate);
        (-self.level * DAY as f64 / rate).max(0.0)
    }
}

pub(crate) struct Purse {
    hands: Bucket,
    all: Bucket,
    each: HashMap<u64, Bucket>,
}

/// Bytes a day for what is handed over, for all connections, and for one node.
fn rates(traffic: u64) -> (f64, f64, f64) {
    let t = traffic as f64;
    (t / 4.0, t * 0.75, t * 0.75 / 4.0)
}

impl Purse {
    pub(crate) fn new(traffic: u64) -> Self {
        let (hands, all, _) = rates(traffic);
        Self { hands: Bucket::new(hands), all: Bucket::new(all), each: HashMap::new() }
    }

    /// Seconds a connection waits before it goes on.
    pub(crate) fn short(&mut self, lane: Lane, traffic: u64) -> f64 {
        let (hands, all, one) = rates(traffic);
        match lane {
            Lane::Hands => self.hands.short(hands),
            Lane::Of(who) => {
                let each = self.each.get_mut(&who).map_or(0.0, |b| b.short(one));
                self.all.short(all).max(each)
            }
        }
    }

    /// Whether more than half of what this node hands over is left.
    pub(crate) fn spare(&mut self, traffic: u64) -> bool {
        let (hands, _, _) = rates(traffic);
        self.hands.fill(hands);
        self.hands.level > hands / 16.0
    }

    pub(crate) fn spend(&mut self, lane: Lane, traffic: u64, bytes: usize) {
        let (_, _, one) = rates(traffic);
        let n = bytes as f64;
        match lane {
            Lane::Hands => self.hands.level -= n,
            Lane::Of(who) => {
                self.all.level -= n;
                if self.each.len() >= EACH_MOST {
                    self.each.values_mut().for_each(|b| b.fill(one));
                    self.each.retain(|_, b| b.level < one / 8.0);
                }
                self.each.entry(who).or_insert_with(|| Bucket::new(one)).level -= n;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_node_takes_a_quarter_and_never_what_is_handed_over() {
        // 32 MB a day: buckets of 1, 3 and 0.75 MB.
        const T: u64 = 32_000_000;
        let mut p = Purse::new(T);
        let mut took = 0;
        while p.short(Lane::Of(1), T) <= 0.0 {
            p.spend(Lane::Of(1), T, 10_000);
            took += 10_000;
        }
        assert!((750_000..800_000).contains(&took), "{took}");
        assert!(p.short(Lane::Of(2), T) <= 0.0 && p.short(Lane::Hands, T) <= 0.0);
        for who in 2..9 {
            for _ in 0..75 {
                p.spend(Lane::Of(who), T, 10_000);
            }
        }
        assert!(p.short(Lane::Of(99), T) > 0.0, "all of them together have an end too");
        assert!(p.short(Lane::Hands, T) <= 0.0);
        for who in 100..5000 {
            p.spend(Lane::Of(who), T, 1);
        }
        assert!(p.each.len() <= 5000);
    }
}
