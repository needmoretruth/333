//! The map's dots, its onion corner and its table, written into the page.
//!
//! A place is whole degrees (D-54), added up by the observer, so a dot is all the
//! nodes at one degree. A node behind Tor is placed nowhere: it gets a dot in the
//! onion's corner at a spot its name decides (D-83). A node that reaches the
//! network through another node's door, states no address, or whose address the
//! database has no place for is not drawn and is counted in the table apart.
//!
//! A country is written as its ISO code (`data-c` holds it too). The page's script
//! names it in the reader's language from the browser's own list
//! (`Intl.DisplayNames`).

use std::fmt::Write as _;

use serde_json::Value;

use super::super::counted::onion_spot;
use super::super::template::{Values, html_escaped};
use crate::words::{Arg, Speaker};

/// How wide the map is in its own units: 360 degrees at four units each.
const UNITS_PER_DEGREE: i64 = 4;

/// `{{html:network_map_dots}}`, `{{html:network_tor_dots}}`, `{{html:network_map_rows}}`.
pub(super) fn fill(
    values: &mut Values,
    observed: Option<&Value>,
    nodes: &[&Value],
    words: &Speaker<'_>,
) {
    let places = observed
        .and_then(|o| o.get("places"))
        .and_then(Value::as_array);
    let mut dots = String::new();
    for place in places.into_iter().flatten() {
        let at = |k: &str| place.get(k).and_then(Value::as_i64);
        let (Some(lon), Some(lat), Some(n)) =
            (at("lon"), at("lat"), place.get("n").and_then(Value::as_u64))
        else {
            continue;
        };
        let (x, y) = (
            (lon + 180) * UNITS_PER_DEGREE,
            (90 - lat) * UNITS_PER_DEGREE,
        );
        dots.push_str(&marked(x, y, n, words));
    }
    values.html("network_map_dots", dots);
    let reach = |node: &&&Value| {
        node.get("reach")
            .and_then(Value::as_str)
            .unwrap_or("none")
            .to_owned()
    };
    let tor: String = nodes
        .iter()
        .filter(|n| reach(n) == "tor")
        .map(|n| {
            let [x, y] = onion_spot(n.get("id").and_then(Value::as_str).unwrap_or_default());
            marked(i64::from(x), i64::from(y), 1, words)
        })
        .collect();
    values.html("network_tor_dots", tor);
    let count = |what: &str| nodes.iter().filter(|n| reach(n) == what).count();
    let unknown = nodes
        .iter()
        .filter(|n| reach(n) == "direct" && n.get("country").is_none_or(Value::is_null))
        .count();
    let mut rows = String::new();
    let row = |out: &mut String, cell: String, n: usize, class: &str| {
        let _ = write!(
            out,
            r#"<tr{class}><td>{cell}</td><td class="n">{n}</td></tr>"#
        );
    };
    for country in observed
        .and_then(|o| o.get("countries"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let code = html_escaped(country.get("c").and_then(Value::as_str).unwrap_or_default());
        let n = country
            .get("n")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0);
        row(
            &mut rows,
            format!(r#"<span data-c="{code}">{code}</span>"#),
            n,
            "",
        );
    }
    let word = |key: &str| html_escaped(&words.word(key));
    for (n, key) in [
        (count("tor"), super::reach_key("tor")),
        (count("door"), super::reach_key("door")),
        (count("none"), super::reach_key("none")),
        (unknown, "js-map-unknown"),
    ] {
        if n > 0 {
            row(&mut rows, word(key), n, r#" class="apart""#);
        }
    }
    if nodes.is_empty() {
        let _ = write!(
            rows,
            r#"<tr><td class="dim" colspan="2">{}</td></tr>"#,
            word("js-map-nobody")
        );
    } else {
        row(
            &mut rows,
            word("js-map-all"),
            nodes.len(),
            r#" class="sum""#,
        );
    }
    values.html("network_map_rows", rows);
    let apart = count("door") + count("none") + unknown;
    values.text("network_unplaced", apart.to_string());
    values.text("network_tor", count("tor").to_string());
}

/// A ring and a dot at `(x, y)` for `many` nodes, titled with how many.
fn marked(x: i64, y: i64, many: u64, words: &Speaker<'_>) -> String {
    let size = i64::try_from(many.min(9)).unwrap_or(9);
    let title = words
        .say("js-map-dot", &[("count", Arg::Count(many))])
        .unwrap_or_default();
    format!(
        r#"<circle class="ring" cx="{x}" cy="{y}" r="{}"></circle><circle class="dot" cx="{x}" cy="{y}" r="{}"><title>{}</title></circle>"#,
        9 + size * 3,
        4 + size,
        html_escaped(&title)
    )
}
