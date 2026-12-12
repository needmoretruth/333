//! The tags in the local API (spec/stable.md 10, 11): this node's own, and the
//! distribution, weight and ranking of those its sample shows, by codes of the
//! built-in lists so a reader with any list version reads them.
//!
//! ```text
//! tag affiliation=CN-3 message=TRUTH
//! tags counted=40 tagged=12 estimate=4000 places=1 words=1
//! tag-affiliation CN-3 count=5 share=12.5 weight=500
//! tag-affiliation none count=28 share=70.0 weight=2800
//! tag-place CN count=5 share=12.5 weight=500
//! tag-message TRUTH count=7 share=17.5 weight=700
//! ```
//!
//! `count` is of the identities of this node's sample counted present in the
//! epoch before (`counted`), `share` its percentage of them, `weight` the same
//! share of the whole network's estimate. Lines of one kind come most first.

use crate::node::Node;
use n333_engine::Spread;
use n333_tags::{List, affiliation_code, places, word_code, words};
use std::fmt::Write as _;

/// `-` for an empty code (no tag), so every value is one word.
fn or_dash(code: String) -> String {
    if code.is_empty() { "-".into() } else { code }
}

/// The share and the weight of `count` identities of `s`.
fn measure(count: u32, s: &Spread, estimate: u64) -> String {
    let counted = u64::from(s.counted.max(1));
    let share = f64::from(count) * 100.0 / f64::from(s.counted.max(1));
    let weight = u64::from(count).saturating_mul(estimate) / counted;
    format!("count={count} share={share:.1} weight={weight}")
}

/// One line per entry of a ranking, at most `top`, then the line of the
/// counted identities that are in none of its entries.
fn ranking<K: Copy>(out: &mut String, kind: &str, rows: &[(K, u32)], code: impl Fn(K) -> String, ctx: (&Spread, u64, usize)) {
    let (s, estimate, top) = ctx;
    let none = s.counted.saturating_sub(rows.iter().map(|r| r.1).sum());
    for (k, n) in rows.iter().take(top) {
        let _ = writeln!(out, "{kind} {} {}", code(*k), measure(*n, s, estimate));
    }
    let _ = writeln!(out, "{kind} none {}", measure(none, s, estimate));
}

/// The tag lines of the local API: this node's tag, the counts, and the first
/// `top` entries of each ranking (all of them for `usize::MAX`).
#[must_use]
pub fn tag_lines(engine: &Node, top: usize) -> String {
    let s = engine.spread();
    let estimate = engine.status().estimate.present;
    let (p, w): (List, List) = (places(), words());
    let mut out = String::new();
    let own = (or_dash(affiliation_code(s.own.place, s.own.number, &p)), or_dash(word_code(s.own.word, &w)));
    let _ = writeln!(out, "tag affiliation={} message={}", own.0, own.1);
    let _ = writeln!(out, "tags counted={} tagged={} estimate={estimate} places={} words={}", s.counted, s.tagged, p.version, w.version);
    let ctx = (&s, estimate, top);
    ranking(&mut out, "tag-affiliation", &s.affiliations, |(place, number)| affiliation_code(place, number, &p), ctx);
    ranking(&mut out, "tag-place", &s.places, |place| affiliation_code(place, None, &p), ctx);
    ranking(&mut out, "tag-message", &s.words, |word| word_code(word, &w), ctx);
    out
}
