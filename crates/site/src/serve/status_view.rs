//! The status page: how the network looks now, how it has been epoch by epoch, and
//! whether this machine has kept running, all in the page before any script runs.
//! `/api/status` gives the same [`Status`] as JSON.

use std::fmt::Write as _;
use std::time::{Duration, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

use super::chart::{self, Point, Series};
use super::counted::Where;
use super::machine;
use super::state::State;
use super::template::{Values, html_escaped};
use super::values;
use crate::history::{self, Sample};
use crate::words::{Arg, Speaker};

/// What stands in for a value nobody can produce.
const UNKNOWN: &str = "\u{2014}";

/// How many epochs the first chart shows: the evaluation window.
const RECENT: u64 = 333;

/// Where a commit is shown.
const COMMITS: &str = "https://github.com/needmoretruth/333/commit/";

/// Everything the page shows.
#[derive(Debug, Serialize)]
pub(crate) struct Status {
    /// When this was put together, in milliseconds.
    as_of: u64,
    /// The network now.
    now: Now,
    /// This site's machine.
    machine: Machine,
    /// One line per epoch, oldest first.
    history: Vec<Sample>,
}

/// The network now, as the newest observation and the board say.
#[derive(Debug, Serialize)]
struct Now {
    /// The epoch.
    epoch: u64,
    /// Which epoch of this line it is, counting its first as 1.
    line_epoch: Option<u64>,
    /// When it ends, in milliseconds.
    epoch_ends: u64,
    /// Epoch length in seconds.
    net: u64,
    /// Believers, the official count the site node reads.
    believers: Option<u64>,
    /// Nodes praying now, the official count the site node reads.
    praying: Option<u64>,
    /// Statements on the board.
    saying: usize,
    /// Of those, the ones naming an onion address.
    tor: usize,
    /// Whether the site node is running, as a fresh observation says; false when the
    /// observation is missing or older than [`values::STALE_AFTER_MS`].
    site_node_running: bool,
}

/// This site's machine.
#[derive(Debug, Serialize)]
struct Machine {
    /// The version pages show.
    version: String,
    /// The whole commit it was built from.
    commit: Option<String>,
    /// When it was deployed, in milliseconds.
    deployed_at: Option<u64>,
    /// How old the newest observation is, in seconds.
    observation_age: Option<u64>,
    /// Whether that observation says the site node was running, however old it is.
    observed_running: Option<bool>,
    /// How long the machine has been up, in seconds, where the system says.
    uptime: Option<u64>,
}

impl Status {
    /// Put it together from the observation as written, the board's counts and the
    /// history file, as of `now_ms`.
    pub(crate) fn gather(state: &State, written: &[u8], board: &Where, now_ms: u64) -> Self {
        let raw: Option<Value> = serde_json::from_slice(written).ok();
        let fresh = raw.clone().map(|mut observed| {
            values::mark_if_stale(&mut observed, now_ms);
            observed
        });
        let net = values::net_of(raw.as_ref());
        let epoch = now_ms / 1000 / net;
        let flag = |observed: Option<&Value>| {
            observed
                .and_then(|observed| observed.get("running"))
                .and_then(Value::as_bool)
        };
        let count = |name: &str| {
            raw.as_ref()
                .and_then(|observed| observed.pointer(&format!("/counts/{name}")))
                .and_then(Value::as_u64)
        };
        Self {
            as_of: now_ms,
            now: Now {
                epoch,
                line_epoch: values::line_number(raw.as_ref(), epoch),
                epoch_ends: (epoch + 1).saturating_mul(net).saturating_mul(1000),
                net,
                believers: count("believers"),
                praying: count("praying"),
                saying: board.saying,
                tor: board.tor,
                site_node_running: flag(fresh.as_ref()) == Some(true),
            },
            machine: Machine {
                version: state.version.clone(),
                commit: state.release.commit.clone(),
                deployed_at: state.release.deployed_at,
                observation_age: raw
                    .as_ref()
                    .and_then(|observed| observed.get("as_of"))
                    .and_then(Value::as_u64)
                    .map(|as_of| now_ms.saturating_sub(as_of) / 1000),
                observed_running: flag(raw.as_ref()),
                uptime: machine::uptime(),
            },
            history: history::read(&state.history),
        }
    }

    /// As `/api/status` gives it.
    pub(crate) fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "null".to_owned())
    }
}

/// `{{status_believers}}`, `{{status_praying}}` and every
/// `{{html:status_…}}` the page asks for.
pub(crate) fn fill(values: &mut Values, status: &Status, words: &Speaker<'_>) {
    let now = &status.now;
    let shown = |n: Option<u64>| n.map_or_else(|| UNKNOWN.to_owned(), |n| words.language.number(n));
    values.text("status_believers", shown(now.believers));
    values.text("status_praying", shown(now.praying));
    let recent: Vec<Sample> = status
        .history
        .iter()
        .filter(|sample| sample.epoch + RECENT > now.epoch)
        .cloned()
        .collect();
    // Each chart under its heading; one only while everything written down falls in the
    // last 333 epochs, where the two would draw and say the same.
    let titled = |id: &str, title: &str, samples: &[Sample]| {
        format!(
            "<h3>{}</h3>{}",
            html_escaped(&words.word(title)),
            drawn(id, title, samples, now.net, words)
        )
    };
    let all = titled("all", "status-chart-all-title", &status.history);
    let charts = if recent.len() == status.history.len() {
        all
    } else {
        titled("recent", "status-chart-recent-title", &recent) + &all
    };
    values.html("status_charts", charts);
    machine_rows(values, &status.machine, words);
}

/// One chart of believers and nodes praying, or a sentence saying there is not enough
/// to draw.
pub(crate) fn drawn(
    id: &str,
    title: &str,
    samples: &[Sample],
    net: u64,
    words: &Speaker<'_>,
) -> String {
    let series = [
        Series {
            class: "believers",
            name: words.word("figure-believers"),
        },
        Series {
            class: "praying",
            name: words.word("figure-praying"),
        },
    ];
    let mut points: Vec<Point> = Vec::with_capacity(samples.len());
    for s in samples {
        // An epoch nobody wrote down breaks the line there.
        if points.last().is_some_and(|(e, _)| e + 1 < s.epoch) {
            points.push((s.epoch - 1, vec![None, None]));
        }
        points.push((s.epoch, vec![Some(s.believers), Some(s.praying)]));
    }
    let caption = summary(samples, net, words);
    chart::html(id, &words.word(title), &series, &points, net, &caption).unwrap_or_else(|| {
        format!(
            r#"<p class="muted">{}</p>"#,
            html_escaped(&words.word("status-chart-too-few"))
        )
    })
}

/// A date as one unbreakable word: its hyphens become non-breaking hyphens, so a
/// caption never wraps a day in two (`2026-` / `12-05`).
pub(super) fn unbroken(date: &str) -> String {
    date.replace('-', "\u{2011}")
}

/// The chart's numbers in one sentence: the epochs and days it covers, and each
/// count's lowest, highest and latest.
fn summary(samples: &[Sample], net: u64, words: &Speaker<'_>) -> String {
    let first = samples.first().map_or(0, |sample| sample.epoch);
    let last = samples.last().map_or(0, |sample| sample.epoch);
    let mut args = vec![
        ("first", Arg::Count(first)),
        ("last", Arg::Count(last)),
        ("from", Arg::Text(unbroken(&chart::day(first, net)))),
        ("to", Arg::Text(unbroken(&chart::day(last, net)))),
    ];
    type Read = fn(&Sample) -> u64;
    let series: [(&str, &str, &str, Read); 2] = [
        ("believers_low", "believers_high", "believers_latest", |s| {
            s.believers
        }),
        ("praying_low", "praying_high", "praying_latest", |s| {
            s.praying
        }),
    ];
    for (low, high, latest, value) in series {
        let counts: Vec<u64> = samples.iter().map(value).collect();
        let shown = |count: Option<&u64>| {
            Arg::Text(count.map_or_else(|| UNKNOWN.to_owned(), |n| words.language.number(*n)))
        };
        args.push((low, shown(counts.iter().min())));
        args.push((high, shown(counts.iter().max())));
        args.push((latest, shown(counts.last())));
    }
    words.say("status-chart-summary", &args).unwrap_or_default()
}

/// The machine's rows.
fn machine_rows(values: &mut Values, machine: &Machine, words: &Speaker<'_>) {
    let version = html_escaped(&machine.version);
    values.html(
        "status_release",
        machine.commit.as_ref().map_or_else(
            || format!("<code>{version}</code>"),
            |commit| format!(r#"<a href="{COMMITS}{commit}"><code>{version}</code></a>"#),
        ),
    );
    values.html("status_deployed", time(machine.deployed_at, words));
    let observed = machine.observation_age.map_or_else(
        || UNKNOWN.to_owned(),
        |seconds| {
            let (unit, n) = age(seconds);
            let age = words
                .say(
                    "status-age",
                    &[("unit", Arg::Text(unit.to_owned())), ("n", Arg::Count(n))],
                )
                .unwrap_or_default();
            let said = match machine.observed_running {
                Some(true) => words.word("status-observed-running"),
                _ => words.word("status-observed-not-running"),
            };
            // Chinese and Japanese end a sentence with 。 and put no space after it.
            let between = if age.ends_with('。') { "" } else { " " };
            format!("{}{between}{}", html_escaped(&age), html_escaped(&said))
        },
    );
    values.html("status_observed", observed);
    let mut uptime = String::new();
    if let Some(seconds) = machine.uptime {
        let up = words
            .say(
                "status-uptime-value",
                &[
                    ("days", Arg::Count(seconds / 86_400)),
                    ("hours", Arg::Count(seconds % 86_400 / 3_600)),
                ],
            )
            .unwrap_or_default();
        let _ = write!(
            uptime,
            r#"<div class="nmt-row"><dt class="nmt-row-title">{}</dt><dd class="nmt-row-end">{}</dd></div>"#,
            html_escaped(&words.word("status-uptime")),
            html_escaped(&up)
        );
    }
    values.html("status_uptime", uptime);
}

/// A moment as `<time>`, said in the page's language, or a dash.
fn time(ms: Option<u64>, words: &Speaker<'_>) -> String {
    ms.map_or_else(
        || UNKNOWN.to_owned(),
        |ms| {
            let at = humantime::format_rfc3339_seconds(UNIX_EPOCH + Duration::from_millis(ms));
            format!(
                r#"<time datetime="{at}">{}</time>"#,
                html_escaped(&values::moment(ms, words))
            )
        },
    )
}

/// How long ago, in the unit a person would say it in: seconds under a minute and a
/// half, then minutes, hours, and days from a day and a half.
fn age(seconds: u64) -> (&'static str, u64) {
    match seconds {
        0..90 => ("seconds", seconds),
        90..5_400 => ("minutes", (seconds + 30) / 60),
        5_400..129_600 => ("hours", (seconds + 1_800) / 3_600),
        _ => ("days", (seconds + 43_200) / 86_400),
    }
}

#[cfg(test)]
mod tests;
