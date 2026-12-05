//! The spread of what nodes say (spec/stable.md 11): each affiliation, place and
//! message, its count among the nodes the site node counted, its share and its
//! weight in the whole network, most first. Nothing is picked: every entry the node
//! gave is shown in its rank, `none` included (D-122). When the node gives no tags,
//! the page shows nothing about them.
//!
//! Bars are SVG rectangles sized by attribute: the content security policy allows
//! no `style` attribute.

use std::fmt::Write as _;

use serde_json::Value;

use super::super::template::html_escaped;
use crate::words::{Arg, Speaker};

/// The rankings, in the order the page shows them, with the words naming each.
const RANKINGS: [(&str, &str); 3] = [
    ("affiliation", "network-tags-affiliation"),
    ("place", "network-tags-place"),
    ("message", "network-tags-message"),
];

/// The section, or nothing when the node gave no tags.
pub(super) fn html(tags: Option<&Value>, words: &Speaker<'_>) -> String {
    let Some(tags) = tags.filter(|t| t.is_object()) else {
        return String::new();
    };
    let number = |k: &str| tags.get(k).and_then(Value::as_u64).unwrap_or(0);
    let mut out = format!(
        r#"<section class="band wide" id="tags" aria-labelledby="tags-title"><h2 id="tags-title">{}</h2><p class="center dim narrow">{}</p><div class="ranks">"#,
        html_escaped(&words.word("network-tags-title")),
        html_escaped(
            &words
                .say(
                    "network-tags-note",
                    &[
                        ("counted", Arg::Count(number("counted"))),
                        ("tagged", Arg::Count(number("tagged"))),
                        ("estimate", Arg::Count(number("estimate"))),
                    ],
                )
                .unwrap_or_default()
        )
    );
    for (name, key) in RANKINGS {
        let entries = tags
            .get(name)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let _ = write!(
            out,
            r#"<section class="rank"><h3>{}</h3><ol>"#,
            html_escaped(&words.word(key))
        );
        for entry in &entries {
            out.push_str(&entry_line(entry, words));
        }
        out.push_str("</ol></section>");
    }
    out.push_str("</div></section>");
    out
}

/// One entry: its name, a bar as long as its share, the share and the weight.
fn entry_line(entry: &Value, words: &Speaker<'_>) -> String {
    let code = entry
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let count = entry.get("count").and_then(Value::as_u64).unwrap_or(0);
    let share = entry
        .get("share")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);
    let weight = entry.get("weight").and_then(Value::as_u64).unwrap_or(0);
    let (class, name) = if code == "none" {
        (" none", html_escaped(&words.word("network-tags-none")))
    } else {
        (
            "",
            format!(r#"<span data-tag="{0}">{0}</span>"#, html_escaped(code)),
        )
    };
    let figures = words
        .say(
            "network-tags-figures",
            &[
                ("count", Arg::Count(count)),
                ("share", Arg::Text(format!("{share:.1}"))),
                ("weight", Arg::Count(weight)),
            ],
        )
        .unwrap_or_default();
    format!(
        r#"<li class="entry{class}"><span class="what">{name}</span><svg class="bar" viewBox="0 0 100 4" preserveAspectRatio="none" aria-hidden="true"><rect class="whole" width="100" height="4"></rect><rect class="part" width="{share:.1}" height="4"></rect></svg><span class="numbers">{}</span></li>"#,
        html_escaped(&figures)
    )
}
