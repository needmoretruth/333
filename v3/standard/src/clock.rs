//! Times of day as a person reads them, in this computer's time zone: the
//! screen says when, never how long until.

use crate::catalog::{Lang, say, tr};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

fn zoned(unix: u64, tz: &TimeZone) -> Option<ZonedDateTime> {
    Timestamp::from_second(i64::try_from(unix).ok()?).ok().map(|t| t.to_zoned_datetime(tz.clone()))
}

fn time_in(lang: Lang, unix: u64, tz: &TimeZone) -> String {
    let Some(z) = zoned(unix, tz) else { return String::new() };
    let (half, hour) = (if z.hour() < 12 { "clock.am" } else { "clock.pm" }, (z.hour() + 11) % 12 + 1);
    match lang {
        Lang::En | Lang::Added(_) => say(lang, half, &[&say(lang, "clock.minute", &[&hour.to_string(), &format!("{:02}", z.minute())])]),
        Lang::Ko if z.minute() == 0 => say(lang, half, &[&say(lang, "clock.hour", &[&hour.to_string()])]),
        Lang::Ko => say(lang, half, &[&say(lang, "clock.minute", &[&hour.to_string(), &z.minute().to_string()])]),
    }
}

fn date_in(lang: Lang, unix: u64, now: u64, tz: &TimeZone) -> String {
    let (Some(z), Some(n)) = (zoned(unix, tz), zoned(now, tz)) else { return String::new() };
    let day = match lang {
        Lang::En | Lang::Added(_) => say(lang, "clock.date", &[&z.strftime("%b").to_string(), &z.day().to_string()]),
        Lang::Ko => say(lang, "clock.date", &[&z.month().to_string(), &z.day().to_string()]),
    };
    if z.year() == n.year() {
        day
    } else {
        let year = z.year().to_string();
        say(lang, "clock.year", &if lang != Lang::Ko { [day.as_str(), &year] } else { [year.as_str(), &day] })
    }
}

fn when_in(lang: Lang, unix: u64, now: u64, tz: &TimeZone) -> String {
    let (Some(z), Some(n)) = (zoned(unix, tz), zoned(now, tz)) else { return String::new() };
    let time = time_in(lang, unix, tz);
    if z.date() == n.date() {
        time
    } else if n.date().tomorrow().is_ok_and(|d| d == z.date()) {
        say(lang, "clock.tomorrow", &[&time])
    } else if n.date().yesterday().is_ok_and(|d| d == z.date()) {
        say(lang, "clock.yesterday", &[&time])
    } else {
        say(lang, "clock.on", &[&date_in(lang, unix, now, tz), &time])
    }
}

/// How many seconds this computer's clock is ahead of UTC now.
#[must_use]
pub fn ahead() -> i32 {
    let now = Timestamp::now();
    TimeZone::system().to_offset(now).seconds()
}

/// When `unix` is or was, seen from `now`: the time today, with the day otherwise.
#[must_use]
pub fn when(lang: Lang, unix: u64, now: u64) -> String {
    when_in(lang, unix, now, &TimeZone::system())
}

/// The time of day of `unix`.
#[must_use]
pub fn time(lang: Lang, unix: u64) -> String {
    time_in(lang, unix, &TimeZone::system())
}

/// The day of `unix`, with the year when it is not `now`'s.
#[must_use]
pub fn date(lang: Lang, unix: u64, now: u64) -> String {
    date_in(lang, unix, now, &TimeZone::system())
}

/// A span as a person says it, minutes and up; an epoch of the main network is 5 hours 33 minutes.
#[must_use]
pub fn span(lang: Lang, s: u64) -> String {
    if s < 60 {
        return say(lang, "clock.seconds", &[&s.to_string()]);
    }
    let (h, m) = (s / 3600, s % 3600 / 60);
    let hours = say(lang, "clock.hours", &[&h.to_string()]);
    let minutes = if lang != Lang::Ko && m == 1 { tr(lang, "clock.one_minute").to_string() } else { say(lang, "clock.minutes", &[&m.to_string()]) };
    match (h, m) {
        (0, _) => minutes,
        (_, 0) => hours,
        _ => format!("{hours} {minutes}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::NO_BREAK;

    #[test]
    fn a_time_reads_as_people_say_it() {
        let Ok(tz) = TimeZone::get("Asia/Seoul") else { return };
        // 2026-12-23 19:12 in Seoul.
        let t = 1_798_020_720;
        let plain = |s: String| s.replace(NO_BREAK, " ");
        assert_eq!(plain(time_in(Lang::Ko, t, &tz)), "오후 7시 12분");
        assert_eq!(plain(time_in(Lang::En, t, &tz)), "7:12 PM");
        assert_eq!(plain(time_in(Lang::Ko, t - 12 * 60, &tz)), "오후 7시");
        assert_eq!(plain(when_in(Lang::Ko, t + 6 * 3600, t, &tz)), "내일 오전 1시 12분");
        assert_eq!(plain(when_in(Lang::En, t - 20 * 3600, t, &tz)), "yesterday at 11:12 PM");
        assert_eq!(plain(when_in(Lang::Ko, t - 5 * 86_400, t, &tz)), "12월 18일 오후 7시 12분");
        assert_eq!(plain(date_in(Lang::En, t + 30 * 86_400, t, &tz)), "Jan 22, 2027");
        assert_eq!(plain(span(Lang::Ko, 19_980)), "5시간 33분");
        assert_eq!(plain(span(Lang::En, 19_980)), "5 hours 33 minutes");
    }
}
