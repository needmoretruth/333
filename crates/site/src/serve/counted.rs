//! How many of us are where: what the map draws and its table lists, counted once for
//! the page and for `GET /333/where-we-are` alike. Counts only; names nobody.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::board::Board;
use crate::place::Place;

/// Where the onion's corner of the map is, in the map's own units: its left edge, its
/// top, its width and its height. Bottom left, in the empty South Pacific, beside the
/// onion drawn around (40, 556) in `network.html`, and far enough above the map's foot
/// (600) that a dot's ring, drawn larger on a phone, is never cut.
const TOR_CORNER: [u32; 4] = [92, 462, 280, 100];

/// What the map shows.
#[derive(Debug, Serialize)]
pub(crate) struct Where {
    /// When this was counted, in milliseconds.
    pub(crate) as_of: u64,
    /// How many statements are held.
    pub(crate) saying: usize,
    /// How many name an onion address.
    pub(crate) tor: usize,
    /// How many the edge could not place.
    pub(crate) unplaced: usize,
    /// Countries, most first, then by code.
    pub(crate) countries: Vec<Country>,
    /// One `[x, y]` per placed statement, in whole degrees.
    pub(crate) dots: Vec<[i32; 2]>,
    /// One `[x, y]` per onion statement, in the map's units, inside the onion's corner.
    pub(crate) tor_dots: Vec<[u32; 2]>,
    /// The nodes this site's node knows of (its line's founder and everybody on the roll)
    /// that left nothing on the board; `null` when there is no observation to say.
    pub(crate) unsaid: Option<usize>,
}

/// One country and how many statements came from it.
#[derive(Debug, Serialize)]
pub(crate) struct Country {
    /// Two letters.
    pub(crate) c: String,
    /// How many.
    pub(crate) n: usize,
}

/// Count the board's live statements at `now`, and the observed nodes that made none.
pub(crate) fn count(board: &Board, observed: Option<&Value>, now: u64) -> Where {
    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    let mut said = BTreeSet::new();
    let mut found = Where {
        as_of: now,
        saying: 0,
        tor: 0,
        unplaced: 0,
        countries: Vec::new(),
        dots: Vec::new(),
        tor_dots: Vec::new(),
        unsaid: None,
    };
    let mut onions = Vec::new();
    for line in board.alive(now) {
        found.saying += 1;
        if let Some(statement) = line.said() {
            said.insert(statement.node.clone());
        }
        match line.place() {
            Some(Place::Tor) => {
                found.tor += 1;
                onions.push(line_name(line));
            }
            None => found.unplaced += 1,
            Some(Place::At { country, y, x }) => {
                *counted.entry(country.clone()).or_default() += 1;
                found.dots.push([*x, *y]);
            }
        }
    }
    found.tor_dots = onion_spots(&onions);
    found.countries = counted.into_iter().map(|(c, n)| Country { c, n }).collect();
    found
        .countries
        .sort_by(|one, two| two.n.cmp(&one.n).then_with(|| one.c.cmp(&two.c)));
    found.unsaid = observed.map(|observed| unsaid(observed, &said));
    found
}

/// The name a line is about, from its signature if it has one.
fn line_name(line: &crate::board::Line) -> String {
    line.said()
        .map(|said| said.node.clone())
        .unwrap_or_default()
}

/// Where in the onion's corner each of these nodes' dots goes, in the order given. A grid
/// of about square cells is laid over the corner, one cell a node; each name's hash picks
/// its cell and where in the middle of it the dot sits. So every dot can be seen, the same
/// nodes always land in the same spots, and nothing about a node is told by where.
pub(crate) fn onion_spots(names: &[String]) -> Vec<[u32; 2]> {
    let [left, top, wide, high] = TOR_CORNER;
    let many = u32::try_from(names.len()).unwrap_or(u32::MAX);
    let rows_for = |columns: u32| (columns * high).div_ceil(wide).max(1);
    let mut columns: u32 = 1;
    while columns.saturating_mul(rows_for(columns)) < many && columns < wide {
        columns += 1;
    }
    let (cell_wide, cell_high) = (wide / columns, high / rows_for(columns));
    let mut hashed: Vec<(Vec<u8>, usize)> = names
        .iter()
        .enumerate()
        .map(|(at, name)| (Sha256::digest(name.as_bytes()).to_vec(), at))
        .collect();
    hashed.sort();
    // Inside the middle half of its cell, so neighbours keep apart.
    let inside = |byte: Option<&u8>, size: u32| {
        size / 4 + byte.copied().map_or(0, u32::from) * (size / 2) / 256
    };
    let mut spots: Vec<(usize, [u32; 2])> = hashed
        .iter()
        .zip(0..)
        .map(|((digest, at), slot)| {
            let (column, row) = (slot % columns, slot / columns);
            (
                *at,
                [
                    left + column * cell_wide + inside(digest.first(), cell_wide),
                    top + row * cell_high + inside(digest.get(1), cell_high),
                ],
            )
        })
        .collect();
    spots.sort_unstable_by_key(|(at, _)| *at);
    spots.into_iter().map(|(_, spot)| spot).collect()
}

/// How many of the observed founders and roll members said nothing on the board.
fn unsaid(observed: &Value, said: &BTreeSet<String>) -> usize {
    observed
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|node| {
            let founder = node.get("founder").and_then(Value::as_bool) == Some(true);
            let admitted = node
                .get("admitted")
                .is_some_and(|admitted| !admitted.is_null());
            founder || admitted
        })
        .filter_map(|node| node.get("id").and_then(Value::as_str))
        .filter(|id| !said.contains(*id))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onion_spots_stay_in_the_corner_apart_and_the_same() {
        let names: Vec<String> = (0..10).map(|i| format!("3331{i}")).collect();
        let spots = onion_spots(&names);
        assert_eq!(spots, onion_spots(&names));
        let [left, top, wide, high] = TOR_CORNER;
        for (i, [x, y]) in spots.iter().enumerate() {
            assert!(
                (left..left + wide).contains(x) && (top..top + high).contains(y),
                "{x} {y}"
            );
            for [x2, y2] in spots.iter().skip(i + 1) {
                assert!(
                    x.abs_diff(*x2).max(y.abs_diff(*y2)) >= 24,
                    "{x},{y} by {x2},{y2}"
                );
            }
        }
        assert!(onion_spots(&[]).is_empty());
    }

    #[test]
    fn the_unsaid_are_the_founder_and_the_roll_less_whoever_spoke() {
        let observed = serde_json::json!({ "nodes": [
            { "id": "f", "founder": true, "admitted": null },
            { "id": "a", "admitted": 3 },
            { "id": "b", "admitted": 4 },
            { "id": "s", "admitted": null },
        ] });
        let said: BTreeSet<String> = ["a".to_owned()].into();
        assert_eq!(unsaid(&observed, &said), 2);
    }
}
