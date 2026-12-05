//! A line chart of counts per epoch, as an inline SVG the server draws, with the
//! same numbers written out beneath it.
//!
//! No script and no `style` attribute: the content security policy allows neither
//! inline, so the lines take their look from classes in the page's stylesheet. The
//! picture is for the eye; the caption under it is what a reader without it, or a
//! crawler, gets, and the two say the same.
//!
//! An epoch nobody wrote down is a gap in the line, not a line drawn across it: a
//! straight segment would claim numbers nobody wrote down.

use std::fmt::Write as _;
use std::time::{Duration, UNIX_EPOCH};

use crate::serve::template::html_escaped;

/// The drawing's size in its own units.
const WIDTH: u64 = 560;
/// The drawing's height in its own units.
const HEIGHT: u64 = 236;
/// The plot's left edge; the numbers of the vertical axis stand left of it.
const LEFT: u64 = 44;
/// The plot's right edge.
const RIGHT: u64 = 548;
/// The plot's top edge.
const TOP: u64 = 14;
/// The plot's bottom edge, the zero line; epochs and dates stand under it.
const BOTTOM: u64 = 180;

/// One line: its class and the words naming it.
pub(crate) struct Series {
    /// The class its path and key take.
    pub(crate) class: &'static str,
    /// Its name, already in the page's language.
    pub(crate) name: String,
}

/// One epoch and each series' count in it, in the order of the series.
pub(crate) type Point = (u64, Vec<Option<u64>>);

/// The chart for `points` (oldest first) on a network of `net`-second epochs, with
/// `caption` under it, or `None` when there are fewer than two epochs to draw.
pub(crate) fn html(
    id: &str,
    title: &str,
    series: &[Series],
    points: &[Point],
    net: u64,
    caption: &str,
) -> Option<String> {
    let (first, last) = (points.first()?.0, points.last()?.0);
    if first >= last {
        return None;
    }
    let high = points
        .iter()
        .flat_map(|(_, counts)| counts.iter().flatten())
        .copied()
        .max()
        .unwrap_or(0)
        .max(1);
    let scale = Scale {
        first,
        span: last - first,
        high,
    };
    let mut svg = format!(
        r#"<svg viewBox="0 0 {WIDTH} {HEIGHT}" role="img" aria-labelledby="{id}-title {id}-sum"><title id="{id}-title">{}</title>"#,
        html_escaped(title)
    );
    axes(&mut svg, &scale, net);
    for (at, line) in series.iter().enumerate() {
        path(&mut svg, &scale, points, at, line.class);
    }
    svg.push_str("</svg>");
    let key: String = series
        .iter()
        .map(|s| {
            format!(
                r#"<li><i class="line {}"></i>{}</li>"#,
                s.class,
                html_escaped(&s.name)
            )
        })
        .collect();
    Some(format!(
        r#"<figure class="chart"><ul class="chart-key">{key}</ul>{svg}<figcaption id="{id}-sum">{}</figcaption></figure>"#,
        html_escaped(caption)
    ))
}

/// From epochs and counts to the drawing's units.
struct Scale {
    /// The first epoch drawn, at the left edge.
    first: u64,
    /// How many epochs after it the last one is, at the right edge; at least 1.
    span: u64,
    /// The count at the top edge; at least 1.
    high: u64,
}

impl Scale {
    /// Across, for an epoch.
    fn x(&self, epoch: u64) -> u64 {
        LEFT + (epoch.saturating_sub(self.first)) * (RIGHT - LEFT) / self.span
    }

    /// Down, for a count.
    fn y(&self, count: u64) -> u64 {
        BOTTOM - count.min(self.high) * (BOTTOM - TOP) / self.high
    }
}

/// The zero line and the top line with their counts, and the day the first, middle and
/// last epochs began, with the hour where the whole chart spans less than two days:
/// an epoch's number tells a reader nothing.
fn axes(svg: &mut String, scale: &Scale, net: u64) {
    for count in [0, scale.high] {
        let y = scale.y(count);
        let _ = write!(
            svg,
            r#"<line class="grid" x1="{LEFT}" y1="{y}" x2="{RIGHT}" y2="{y}"></line><text class="tick" x="{}" y="{}" text-anchor="end">{count}</text>"#,
            LEFT - 8,
            y + 4
        );
    }
    let last = scale.first + scale.span;
    let mut ticks = vec![(scale.first, "start")];
    // A middle label only where it lands near the middle: over a short span the
    // epoch rounds down far enough to run into the first label.
    if scale.span >= 4 {
        ticks.push((scale.first + scale.span / 2, "middle"));
    }
    ticks.push((last, "end"));
    let clock = hourly(scale.span, net);
    for (epoch, anchor) in ticks {
        let x = scale.x(epoch);
        let (date, time) = began(epoch, net);
        let _ = write!(
            svg,
            r#"<text class="tick" x="{x}" y="{}" text-anchor="{anchor}">{date}</text>"#,
            BOTTOM + 22
        );
        if clock {
            let _ = write!(
                svg,
                r#"<text class="tick" x="{x}" y="{}" text-anchor="{anchor}">{time}</text>"#,
                BOTTOM + 44
            );
        }
    }
}

/// One series: a path through each run of consecutive points that have it, a dot for
/// a run of one.
fn path(svg: &mut String, scale: &Scale, points: &[Point], at: usize, class: &str) {
    let mut runs: Vec<Vec<(u64, u64)>> = Vec::new();
    let mut joined = false;
    for (epoch, counts) in points {
        let Some(count) = counts.get(at).copied().flatten() else {
            joined = false;
            continue;
        };
        let point = (scale.x(*epoch), scale.y(count));
        match runs.last_mut() {
            Some(run) if joined => run.push(point),
            _ => runs.push(vec![point]),
        }
        joined = true;
    }
    let mut d = String::new();
    for run in &runs {
        match run.as_slice() {
            [(x, y)] => {
                let _ = write!(
                    svg,
                    r#"<circle class="point {class}" cx="{x}" cy="{y}" r="3"></circle>"#
                );
            }
            many => {
                for (i, (x, y)) in many.iter().enumerate() {
                    let _ = write!(d, "{}{x} {y}", if i == 0 { "M" } else { "L" });
                }
            }
        }
    }
    if !d.is_empty() {
        let _ = write!(svg, r#"<path class="series {class}" d="{d}"></path>"#);
    }
}

/// The day an epoch began on a network of `net`-second epochs, `YYYY-MM-DD`, UTC.
pub(crate) fn day(epoch: u64, net: u64) -> String {
    began(epoch, net).0
}

/// When an epoch began: the day, `YYYY-MM-DD`, and the hour, `HH:MM UTC`.
pub(crate) fn began(epoch: u64, net: u64) -> (String, String) {
    let at = UNIX_EPOCH + Duration::from_secs(epoch.saturating_mul(net.max(1)));
    let at = humantime::format_rfc3339_seconds(at).to_string();
    (
        at.get(..10).unwrap_or_default().to_owned(),
        format!("{} UTC", at.get(11..16).unwrap_or_default()),
    )
}

/// Whether `span` epochs of `net` seconds are short enough that the hour says more
/// than the day: under two days.
pub(crate) fn hourly(span: u64, net: u64) -> bool {
    span.saturating_mul(net) < 2 * 86_400
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_breaks_the_line_and_one_epoch_is_no_chart() {
        let series = [Series {
            class: "a",
            name: "A".to_owned(),
        }];
        assert_eq!(
            html("c", "T", &series, &[(5, vec![Some(1)])], 20, "x"),
            None
        );
        let points: Vec<Point> = vec![
            (1, vec![Some(1)]),
            (2, vec![Some(2)]),
            (3, vec![None]),
            (4, vec![Some(4)]),
        ];
        let drawn = html("c", "T", &series, &points, 19_980, "Said <so>").unwrap();
        assert_eq!(drawn.matches("<path").count(), 1);
        assert_eq!(drawn.matches(r#"<circle class="point a""#).count(), 1);
        assert!(drawn.contains("Said &lt;so&gt;</figcaption>"));
        assert_eq!(day(0, 19_980), "1970-01-01");
        assert_eq!(began(3, 20), ("1970-01-01".to_owned(), "00:01 UTC".to_owned()));
        assert!(drawn.contains(">1970-01-01</text>") && !drawn.contains(">1</text>"));
        assert!(!hourly(2, 86_400) && hourly(47, 20));
    }
}
