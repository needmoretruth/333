//! The network page's parts the server writes, the way `network.js` draws them, so
//! the page says everything before any script runs: the official counts, the
//! growth chart, the table of every node, the map and the spread of tags. The graph
//! is a canvas and stays the script's; everything it shows is in the table.
//!
//! One thing only a browser knows is left out: which node is "yours", which a
//! visitor marks on their own device.

mod map;
mod names;
mod tags;

use std::time::{Duration, UNIX_EPOCH};

use serde_json::Value;

use super::chart::{self, Point, Series};
use super::template::{Values, html_escaped};
use super::values;
use crate::history::Sample;
use crate::words::{Arg, Speaker};

/// How many characters of a name the page shows, as the app does.
pub(crate) const SHORT: usize = 12;

/// What stands in for a value nobody can produce.
const UNKNOWN: &str = "\u{2014}";

/// How many points the growth chart draws at most.
const POINTS: u64 = 240;

/// "New" means created in the last this many seconds: 30 days.
const NEW_SECONDS: u64 = 30 * 86_400;

/// Every `{{html:network_…}}`, `{{network_…}}` and `{{html:asof}}`, from the
/// observation and the history.
pub(crate) fn fill(
    values: &mut Values,
    observed: Option<&Value>,
    history: &[Sample],
    words: &Speaker<'_>,
) {
    let nodes: Vec<&Value> = observed
        .and_then(|o| o.get("nodes"))
        .and_then(Value::as_array)
        .map(|nodes| nodes.iter().collect())
        .unwrap_or_default();
    let net = values::net_of(observed);
    let epoch = observed
        .and_then(|o| o.get("epoch"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    values.html(
        "network_rows",
        nodes.iter().map(|node| row(node, words)).collect(),
    );
    values.html("network_counts_note", counts_note(observed, words));
    let new = nodes
        .iter()
        .filter_map(|n| n.get("created").and_then(Value::as_u64))
        .filter(|created| (epoch.saturating_sub(*created)).saturating_mul(net) < NEW_SECONDS)
        .count();
    values.text("network_new", new.to_string());
    values.text("network_nodes", nodes.len().to_string());
    values.html("network_growth", growth(&nodes, history, epoch, net, words));
    values.html(
        "network_empty",
        if nodes.len() <= 1 {
            format!(
                r#"<p class="sky-empty">{}</p>"#,
                html_escaped(&words.word("js-network-empty"))
            )
        } else {
            r#"<p class="sky-empty" hidden></p>"#.to_owned()
        },
    );
    map::fill(values, observed, &nodes, words);
    values.html(
        "network_tags",
        tags::html(observed.and_then(|o| o.get("tags")), words),
    );
    let invitation = observed
        .and_then(|o| o.get("invitation"))
        .and_then(Value::as_str);
    values.html(
        "network_join",
        invitation.map(|i| join(i, words)).unwrap_or_default(),
    );
    let as_of = observed
        .and_then(|o| o.get("as_of"))
        .and_then(Value::as_u64)
        .map(|ms| {
            humantime::format_rfc3339_seconds(UNIX_EPOCH + Duration::from_millis(ms)).to_string()
        });
    values.html(
        "asof",
        as_of.map_or_else(
            || format!("<time data-asof>{UNKNOWN}</time>"),
            |at| {
                let shown = at.replace('T', " ").replace('Z', " UTC");
                format!(r#"<time data-asof datetime="{at}">{shown}</time>"#)
            },
        ),
    );
}

/// How to join through the site's node, when the site has an invitation to give.
fn join(invitation: &str, words: &Speaker<'_>) -> String {
    format!(
        concat!(
            r#"<section class="band column" id="join" aria-labelledby="join-title"><h2 id="join-title">{}</h2>"#,
            r#"<div class="command"><code>333-nano join {}</code><button type="button" data-copy>{}</button></div>"#,
            r#"<p class="dim">{}</p></section>"#,
        ),
        html_escaped(&words.word("network-join-title")),
        html_escaped(invitation),
        html_escaped(&words.word("js-copy")),
        // The words hold markup of their own (`<code>`), from the repository.
        words.word("network-join-then"),
    )
}

/// What a node is this epoch: praying now, a believer not praying now, or not yet
/// a believer.
pub(crate) fn state_of(node: &Value) -> &'static str {
    let flag = |name: &str| node.get(name).and_then(Value::as_bool) == Some(true);
    if flag("praying") {
        "praying"
    } else if flag("believer") {
        "believer"
    } else {
        "new"
    }
}

/// The words for a state.
fn state_key(state: &str) -> &'static str {
    match state {
        "praying" => "js-network-state-praying",
        "believer" => "js-network-state-believer",
        _ => "js-network-state-new",
    }
}

/// The words for how a node is reached.
pub(crate) fn reach_key(reach: &str) -> &'static str {
    match reach {
        "direct" => "js-network-reach-direct",
        "door" => "js-network-reach-door",
        "tor" => "js-network-reach-tor",
        _ => "js-network-reach-none",
    }
}

/// Under the counts: whether they were checked node by node or estimated.
fn counts_note(observed: Option<&Value>, words: &Speaker<'_>) -> String {
    let counts = observed.and_then(|o| o.get("counts"));
    let exact = counts.and_then(|c| c.get("exact")).and_then(Value::as_bool) == Some(true);
    let held = counts.and_then(|c| c.get("held")).and_then(Value::as_u64);
    let said = match (counts, exact, held) {
        (None, _, _) => None,
        (Some(_), true, _) => words.say("network-counts-exact", &[]),
        (Some(_), false, Some(held)) => {
            words.say("network-counts-estimate", &[("held", Arg::Count(held))])
        }
        (Some(_), false, None) => None,
    };
    said.map(|s| html_escaped(&s)).unwrap_or_default()
}

/// One node's row: its name, state, first epoch, prayers, reach and country.
fn row(node: &Value, words: &Speaker<'_>) -> String {
    let text = |name: &str| node.get(name).and_then(Value::as_str).unwrap_or_default();
    let number = |name: &str| node.get(name).and_then(Value::as_u64);
    let id = html_escaped(text("id"));
    let short: String = id.chars().take(SHORT).collect();
    let state = state_of(node);
    let mut marks = Vec::new();
    if node.get("site").and_then(Value::as_bool) == Some(true) {
        marks.push(words.word("js-network-tag-site"));
    }
    if node.get("group").is_some() {
        marks.push(words.word("js-network-tag-group"));
    }
    let marks = if marks.is_empty() {
        String::new()
    } else {
        format!(
            r#"<span class="tag">{}</span>"#,
            html_escaped(&marks.join(", "))
        )
    };
    let created = number("created").map_or_else(
        || UNKNOWN.to_owned(),
        |e| {
            html_escaped(
                &words
                    .say("js-network-epoch", &[("epoch", Arg::Text(e.to_string()))])
                    .unwrap_or_default(),
            )
        },
    );
    let (present, absent) = (
        number("present").unwrap_or(0),
        number("absent").unwrap_or(0),
    );
    let prayed = html_escaped(
        &words
            .say(
                "js-network-prayed",
                &[
                    ("present", Arg::Count(present)),
                    ("marked", Arg::Count(present + absent)),
                ],
            )
            .unwrap_or_default(),
    );
    // Each cell carries its column's name, which a phone shows above the value.
    let label = |column: &str| html_escaped(&words.word(&format!("js-network-col-{column}")));
    let country = node.get("country").and_then(Value::as_str).map_or_else(
        || UNKNOWN.to_owned(),
        |c| {
            let c = html_escaped(c);
            format!(r#"<span data-c="{c}">{c}</span>"#)
        },
    );
    format!(
        "<tr data-id=\"{id}\"><td><button class=\"name\" type=\"button\" data-pick=\"{id}\">{short}</button>{marks}</td>\
         <td><span class=\"state\"><i class=\"k {state}\"></i>{}</span></td><td data-l=\"{}\">{created}</td>\
         <td data-l=\"{}\">{prayed}</td><td data-l=\"{}\">{}</td><td data-l=\"{}\">{country}</td></tr>",
        html_escaped(&words.word(state_key(state))),
        label("created"),
        label("prayed"),
        label("reach"),
        html_escaped(&words.word(reach_key(text("reach")))),
        label("country"),
    )
}

/// When the chart begins: its day, and its hour too where the chart spans under two
/// days, as the axis under it shows.
fn since(first: u64, epoch: u64, net: u64) -> String {
    let (date, time) = chart::began(first, net);
    if chart::hourly(epoch.saturating_sub(first), net) {
        format!("{date} {time}")
    } else {
        date
    }
}

/// The growth chart: believers and nodes praying as the history wrote them down,
/// and how many of today's nodes had been created by each epoch.
fn growth(
    nodes: &[&Value],
    history: &[Sample],
    epoch: u64,
    net: u64,
    words: &Speaker<'_>,
) -> String {
    let created: Vec<u64> = {
        let mut c: Vec<u64> = nodes
            .iter()
            .filter_map(|n| n.get("created").and_then(Value::as_u64))
            .collect();
        c.sort_unstable();
        c
    };
    let first = created
        .first()
        .copied()
        .into_iter()
        .chain(history.first().map(|s| s.epoch))
        .min();
    let Some(first) = first.filter(|f| *f < epoch) else {
        return format!(
            r#"<p class="dim">{}</p>"#,
            html_escaped(&words.word("network-growth-too-few"))
        );
    };
    let step = (epoch - first).div_ceil(POINTS).max(1);
    let mut points: Vec<Point> = Vec::new();
    let mut at = first;
    while at <= epoch {
        let sample = history
            .iter()
            .find(|s| s.epoch >= at && s.epoch < at + step);
        let joined = created.partition_point(|c| *c <= at) as u64;
        points.push((
            at,
            vec![
                sample.map(|s| s.believers),
                sample.map(|s| s.praying),
                Some(joined),
            ],
        ));
        at += step;
    }
    if points.last().is_some_and(|(e, _)| *e < epoch) {
        points.push((epoch, vec![None, None, Some(created.len() as u64)]));
    }
    let series = [
        Series {
            class: "believers",
            name: words.word("figure-believers"),
        },
        Series {
            class: "praying",
            name: words.word("figure-praying"),
        },
        Series {
            class: "joined",
            name: words.word("network-growth-joined"),
        },
    ];
    let latest = history.last();
    let caption = words
        .say(
            "network-growth-summary",
            &[
                ("from", Arg::Text(since(first, epoch, net))),
                ("nodes", Arg::Count(created.len() as u64)),
                (
                    "believers",
                    Arg::Text(
                        latest.map_or_else(|| UNKNOWN.to_owned(), |s| s.believers.to_string()),
                    ),
                ),
                (
                    "praying",
                    Arg::Text(latest.map_or_else(|| UNKNOWN.to_owned(), |s| s.praying.to_string())),
                ),
            ],
        )
        .unwrap_or_default();
    chart::html(
        "growth",
        &words.word("network-growth-title"),
        &series,
        &points,
        net,
        &caption,
    )
    .unwrap_or_else(|| {
        format!(
            r#"<p class="dim">{}</p>"#,
            html_escaped(&words.word("network-growth-too-few"))
        )
    })
}
