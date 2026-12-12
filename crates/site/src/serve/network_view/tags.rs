//! The spread of what nodes say (spec/stable.md 11): affiliations and messages, each
//! by its name, its count among the nodes the site node counted, its share and its
//! weight in the whole network, most first. Nothing is picked: every entry the node
//! gave is shown in its rank, `none` included (D-122). When the node gives no tags,
//! the page shows nothing about them; when no node said anything, one line says so.
//!
//! An affiliation is a place, a number or both (`China 3`). The node ranks the
//! affiliations and, apart, their places with the numbers taken together; shown as two
//! lists they read the same whenever few nodes give a number. So the page shows one
//! list: each place with all its nodes, and under it the affiliations of that place
//! when any of them has a number; a number given alone stands as its own entry.
//!
//! Bars are SVG rectangles sized by attribute: the content security policy allows
//! no `style` attribute.

use std::fmt::Write as _;

use serde_json::Value;

use super::super::template::html_escaped;
use crate::words::{Arg, Speaker};

/// The section, or nothing when the node gave no tags.
pub(super) fn html(tags: Option<&Value>, words: &Speaker<'_>) -> String {
    let Some(tags) = tags.filter(|t| t.is_object()) else {
        return String::new();
    };
    let number = |k: &str| tags.get(k).and_then(Value::as_u64).unwrap_or(0);
    let ranking = |k: &str| {
        tags.get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let (counted, tagged, estimate) = (number("counted"), number("tagged"), number("estimate"));
    let head = |note: String| {
        format!(
            r#"<section class="band page-box" id="tags" aria-labelledby="tags-title"><header class="nmt-head"><h2 id="tags-title">{}</h2></header><p class="band-lede">{}</p>"#,
            html_escaped(&words.word("network-tags-title")),
            html_escaped(&note)
        )
    };
    let counts = [
        ("counted", Arg::Count(counted)),
        ("tagged", Arg::Count(tagged)),
        ("estimate", Arg::Count(estimate)),
    ];
    // No node said anything: one line, not two rankings of "nothing said".
    if tagged == 0 {
        let note = words.say("network-tags-quiet", &counts).unwrap_or_default();
        return head(note) + "</section>";
    }
    // The node counted the whole network: its figures are exact, never "about".
    let whole = counted >= estimate;
    let note_key = if whole {
        "network-tags-note-whole"
    } else {
        "network-tags-note"
    };
    let mut out = head(words.say(note_key, &counts).unwrap_or_default()) + r#"<div class="ranks">"#;
    let affiliations = ranking("affiliation");
    let mut lines = String::new();
    for (entry, under) in affiliation_list(&ranking("place"), &affiliations) {
        let mut sub = String::new();
        if under.iter().any(|a| code(a).contains('-')) {
            sub.push_str(r#"<ol class="sub">"#);
            for a in under {
                // Under its place, a place given alone is the nodes that gave no number.
                let ranking = if code(a) == code(entry) {
                    "alone"
                } else {
                    "affiliation"
                };
                sub.push_str(&entry_line(ranking, a, words, "", whole));
            }
            sub.push_str("</ol>");
        }
        lines.push_str(&entry_line("place", entry, words, &sub, whole));
    }
    if let Some(none) = affiliations.iter().find(|a| code(a) == "none") {
        lines.push_str(&entry_line("affiliation", none, words, "", whole));
    }
    rank(&mut out, words, "network-tags-affiliation", &lines);
    let mut lines = String::new();
    for entry in &ranking("message") {
        lines.push_str(&entry_line("message", entry, words, "", whole));
    }
    rank(&mut out, words, "network-tags-message", &lines);
    out.push_str("</div></section>");
    out
}

/// One ranking's card: its name, what it is (an affiliation is what the node says, not
/// where its address is, which the map above shows), and its entries.
fn rank(out: &mut String, words: &Speaker<'_>, key: &str, lines: &str) {
    let _ = write!(
        out,
        r#"<section class="rank"><h3>{}</h3><p class="about">{}</p><ol>{lines}</ol></section>"#,
        html_escaped(&words.word(key)),
        html_escaped(&words.word(&format!("{key}-about")))
    );
}

/// An entry's code, empty when it has none.
fn code(entry: &Value) -> &str {
    entry
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// The affiliation list, most first: each place of the place ranking with the
/// affiliations of that place, and each number given without a place as its own entry
/// with nothing under it. `none` is left to the caller, to stand last.
fn affiliation_list<'a>(
    places: &'a [Value],
    affiliations: &'a [Value],
) -> Vec<(&'a Value, Vec<&'a Value>)> {
    let count = |e: &Value| e.get("count").and_then(Value::as_u64).unwrap_or(0);
    let mut list: Vec<(&Value, Vec<&Value>)> = places
        .iter()
        .filter(|p| code(p) != "none")
        .map(|p| {
            let place = code(p);
            let under = affiliations
                .iter()
                .filter(|a| {
                    let a = code(a);
                    a == place
                        || a.strip_prefix(place)
                            .is_some_and(|rest| rest.starts_with('-'))
                })
                .collect();
            (p, under)
        })
        .collect();
    list.extend(
        affiliations
            .iter()
            .filter(|a| !code(a).is_empty() && code(a).bytes().all(|b| b.is_ascii_digit()))
            .map(|a| (a, Vec::new())),
    );
    // Stable, so entries of one count keep the node's order.
    list.sort_by_key(|(e, _)| std::cmp::Reverse(count(e)));
    list
}

/// One entry of a ranking (`alone`: a place given without a number, under that place):
/// its name in the page's language, a bar as long as its
/// share, the share and the weight (left out when `whole`: the count is the whole
/// network's, and "about" it would be wrong), then `under` (the entries it holds, or nothing).
fn entry_line(
    ranking: &str,
    entry: &Value,
    words: &Speaker<'_>,
    under: &str,
    whole: bool,
) -> String {
    let code = code(entry);
    let count = entry.get("count").and_then(Value::as_u64).unwrap_or(0);
    let share = entry
        .get("share")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);
    let weight = entry.get("weight").and_then(Value::as_u64).unwrap_or(0);
    let korean = words.language.tag == "ko";
    let (class, name) = if code == "none" {
        (" none", html_escaped(&words.word("network-tags-none")))
    } else if ranking == "alone" {
        ("", html_escaped(&words.word("network-tags-alone")))
    } else {
        ("", entry_name(ranking, code, korean))
    };
    let figures = words
        .say(
            if whole {
                "network-tags-figures-whole"
            } else {
                "network-tags-figures"
            },
            &[
                ("count", Arg::Count(count)),
                ("share", Arg::Text(words.language.decimal(share, 1))),
                ("weight", Arg::Count(weight)),
            ],
        )
        .unwrap_or_default();
    format!(
        r#"<li class="entry{class}"><span class="what">{name}</span><svg class="bar" viewBox="0 0 100 4" preserveAspectRatio="none" aria-hidden="true"><rect class="whole" width="100" height="4"></rect><rect class="part" width="{share:.1}" height="4"></rect></svg><span class="numbers">{}</span>{under}</li>"#,
        html_escaped(&figures)
    )
}

/// An entry's name as HTML. The lists name places in English and Korean only, so in
/// another language a place goes out in a `data-c` span, which the page's script names
/// in that language as it names the map's countries; English stays where it cannot.
fn entry_name(ranking: &str, code: &str, korean: bool) -> String {
    let (place, number) = super::names::split(code);
    if korean || ranking == "message" || !super::names::is_place(place) {
        return html_escaped(&super::names::named(ranking, code, korean));
    }
    format!(
        r#"<span data-c="{}">{}</span>{}"#,
        html_escaped(place),
        html_escaped(&super::names::named(ranking, place, false)),
        number
            .map(|n| format!(" {}", html_escaped(n)))
            .unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(code: &str, count: u64) -> Value {
        serde_json::json!({ "code": code, "count": count, "share": 0.0, "weight": count })
    }

    #[test]
    fn a_place_carries_its_numbered_affiliations_and_a_lone_number_stands_apart() {
        let places = [entry("CN", 5), entry("DE", 2), entry("none", 9)];
        let affiliations = [
            entry("CN-3", 3),
            entry("7", 3),
            entry("DE", 2),
            entry("CN", 2),
            entry("CNX", 1),
            entry("none", 7),
        ];
        let list = affiliation_list(&places, &affiliations);
        let shown: Vec<(&str, Vec<&str>)> = list
            .iter()
            .map(|(e, under)| (code(e), under.iter().map(|a| code(a)).collect()))
            .collect();
        assert_eq!(
            shown,
            [
                ("CN", vec!["CN-3", "CN"]),
                ("7", vec![]),
                ("DE", vec!["DE"]),
            ]
        );
    }

    #[test]
    fn a_place_goes_to_the_script_to_be_named_where_the_lists_have_no_name() {
        assert_eq!(
            entry_name("affiliation", "KR-3", false),
            r#"<span data-c="KR">South Korea</span> 3"#
        );
        assert_eq!(entry_name("place", "KR", true), "대한민국");
        assert_eq!(entry_name("affiliation", "7", false), "7");
        assert_eq!(entry_name("message", "TRUTH", false), "Truth");
    }
}
