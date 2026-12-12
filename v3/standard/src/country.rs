//! Where the user appears to be, for the Tor warning, from the machine's own
//! time zone only: asking an outside service would show that service, and the
//! censor on the line, that this machine is about to use Tor. The node's address
//! as its peers see it would say more, but the protocol does not tell a node
//! that address, so the window does not guess it.
//!
//! The countries come from the Tor Project's own list of where Tor Browser
//! connects through bridges by default (its circumvention map), with OONI's
//! measurements of Tor's reachability there to read for oneself.

use n333_modkit::os;

/// When the list below was read from its sources.
pub const READ: &str = "2026-11-30";
/// The Tor Project's list of countries where Tor is blocked, with the bridges
/// that work there (the source of [`LISTED`]).
pub const TOR_SOURCE: &str = "https://bridges.torproject.org/moat/circumvention/map";
/// OONI's measurements of Tor's reachability, by country.
pub const OONI_SOURCE: &str = "https://explorer.ooni.org/circumvention";
/// Where a wrong guess is reported.
pub const MAIL: &str = "333@needmoretruth.com";

/// A country where Tor is blocked: its code (also the catalogue key
/// `country.<code>`), the bridges the Tor Project offers there first, and its
/// time zones (IANA, from `zone.tab`; then Windows' names).
pub struct Listed {
    /// ISO 3166 code, lower case.
    pub code: &'static str,
    /// Bridge types in the Tor Project's order for this country.
    pub bridges: &'static [&'static str],
    zones: &'static [&'static str],
    windows: &'static [&'static str],
}

/// The countries, as the Tor Project listed them on [`READ`].
pub const LISTED: [Listed; 8] = [
    Listed { code: "by", bridges: &["snowflake", "webtunnel"], zones: &["Europe/Minsk"], windows: &["Belarus Standard Time"] },
    Listed {
        code: "cn",
        bridges: &["webtunnel", "snowflake", "obfs4"],
        zones: &["Asia/Shanghai", "Asia/Urumqi", "Asia/Chongqing", "Asia/Chungking", "Asia/Harbin", "Asia/Kashgar", "PRC"],
        windows: &["China Standard Time"],
    },
    Listed { code: "eg", bridges: &["obfs4", "snowflake"], zones: &["Africa/Cairo", "Egypt"], windows: &["Egypt Standard Time"] },
    Listed { code: "hk", bridges: &["obfs4", "snowflake"], zones: &["Asia/Hong_Kong", "Hongkong"], windows: &[] },
    Listed { code: "ir", bridges: &["webtunnel", "snowflake", "obfs4"], zones: &["Asia/Tehran", "Iran"], windows: &["Iran Standard Time"] },
    Listed { code: "mm", bridges: &["webtunnel", "obfs4", "snowflake"], zones: &["Asia/Yangon", "Asia/Rangoon"], windows: &["Myanmar Standard Time"] },
    Listed {
        code: "ru",
        bridges: &["snowflake", "webtunnel", "obfs4"],
        zones: &[
            "Europe/Moscow",
            "Europe/Kaliningrad",
            "Europe/Kirov",
            "Europe/Samara",
            "Europe/Saratov",
            "Europe/Ulyanovsk",
            "Europe/Volgograd",
            "Europe/Astrakhan",
            "Asia/Yekaterinburg",
            "Asia/Omsk",
            "Asia/Novosibirsk",
            "Asia/Barnaul",
            "Asia/Tomsk",
            "Asia/Novokuznetsk",
            "Asia/Krasnoyarsk",
            "Asia/Irkutsk",
            "Asia/Chita",
            "Asia/Yakutsk",
            "Asia/Khandyga",
            "Asia/Vladivostok",
            "Asia/Ust-Nera",
            "Asia/Magadan",
            "Asia/Sakhalin",
            "Asia/Srednekolymsk",
            "Asia/Kamchatka",
            "Asia/Anadyr",
            "W-SU",
        ],
        windows: &[
            "Russian Standard Time",
            "Kaliningrad Standard Time",
            "Russia Time Zone 3",
            "Astrakhan Standard Time",
            "Saratov Standard Time",
            "Volgograd Standard Time",
            "Ekaterinburg Standard Time",
            "Omsk Standard Time",
            "N. Central Asia Standard Time",
            "Altai Standard Time",
            "Tomsk Standard Time",
            "North Asia Standard Time",
            "North Asia East Standard Time",
            "Transbaikal Standard Time",
            "Yakutsk Standard Time",
            "Vladivostok Standard Time",
            "Magadan Standard Time",
            "Sakhalin Standard Time",
            "Russia Time Zone 10",
            "Russia Time Zone 11",
        ],
    },
    // Windows names Turkmenistan's zone with its neighbours' ("West Asia
    // Standard Time"), so on Windows it is not told apart.
    Listed { code: "tm", bridges: &["snowflake", "obfs4", "meek"], zones: &["Asia/Ashgabat", "Asia/Ashkhabad"], windows: &[] },
];

/// The guess: the time zone as the machine names it, and the listed country it
/// belongs to (`None` for a zone of no listed country).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guess {
    /// The time zone's name (`Asia/Tehran`, or Windows' `Iran Standard Time`).
    pub zone: String,
    /// The listed country of that zone.
    pub code: Option<&'static str>,
}

/// The listed country of time zone `zone`.
#[must_use]
pub fn of_zone(zone: &str) -> Option<&'static Listed> {
    LISTED.iter().find(|l| l.zones.contains(&zone) || l.windows.contains(&zone))
}

/// The listed country `code`.
#[must_use]
pub fn listed(code: &str) -> Option<&'static Listed> {
    LISTED.iter().find(|l| l.code == code)
}

/// The machine's time zone, and its country when listed; `None` when the
/// machine does not say.
#[must_use]
pub fn guess() -> Option<Guess> {
    let zone = zone()?;
    let code = of_zone(&zone).map(|l| l.code);
    Some(Guess { zone, code })
}

/// `TZ`, else where `/etc/localtime` points (Linux, macOS), else Windows' own
/// name of its zone (`tzutil /g`).
fn zone() -> Option<String> {
    if let Some(tz) = std::env::var("TZ").ok().map(|t| t.trim_start_matches(':').to_string()).filter(|t| !t.is_empty()) {
        return Some(after_zoneinfo(&tz));
    }
    if let Ok(target) = std::fs::read_link("/etc/localtime") {
        return Some(after_zoneinfo(&target.to_string_lossy()));
    }
    if cfg!(windows) {
        let mut cmd = std::process::Command::new("tzutil");
        cmd.arg("/g").stdin(std::process::Stdio::null());
        let out = os::no_window(&mut cmd).output().ok().filter(|o| o.status.success())?;
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return (!name.is_empty()).then_some(name);
    }
    None
}

/// `Asia/Tehran` from `/usr/share/zoneinfo/Asia/Tehran` (or the name itself).
fn after_zoneinfo(path: &str) -> String {
    path.split_once("zoneinfo/").map_or(path, |(_, z)| z).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Lang, tr};
    use std::path::Path;

    #[test]
    fn zones_find_their_country_and_others_none() {
        assert_eq!(of_zone("Asia/Tehran").map(|l| l.code), Some("ir"));
        assert_eq!(of_zone("Europe/Kaliningrad").map(|l| l.code), Some("ru"));
        assert_eq!(of_zone("China Standard Time").map(|l| l.code), Some("cn"));
        assert!(of_zone("Asia/Seoul").is_none() && of_zone("Europe/Berlin").is_none() && of_zone("").is_none());
        assert_eq!(after_zoneinfo("/usr/share/zoneinfo/Asia/Yangon"), "Asia/Yangon");
        assert_eq!(after_zoneinfo("../usr/share/zoneinfo/Europe/Minsk"), "Europe/Minsk");
    }

    #[test]
    fn every_listed_country_has_its_name_and_real_zones() {
        for l in &LISTED {
            for lang in Lang::ALL {
                let key = format!("country.{}", l.code);
                assert_ne!(tr(lang, &key), key, "{key} missing");
            }
            assert!(!l.bridges.is_empty());
            // Every IANA name is a zone or a link of the database this machine has.
            // tzdata.zi lists both, including the old names (Asia/Chungking) that
            // some systems install only as files of an extra package.
            let base = Path::new("/usr/share/zoneinfo");
            let listed = std::fs::read_to_string(base.join("tzdata.zi")).ok().map(|t| {
                t.lines()
                    .filter_map(|line| match line.split_whitespace().collect::<Vec<_>>().as_slice() {
                        ["Z", name, ..] | ["L", _, name] => Some((*name).to_string()),
                        _ => None,
                    })
                    .collect::<std::collections::BTreeSet<_>>()
            });
            for z in l.zones {
                match &listed {
                    Some(names) => assert!(names.contains(*z), "{z} is not a time zone"),
                    None if base.is_dir() => assert!(base.join(z).is_file(), "{z} is not a time zone"),
                    None => {}
                }
            }
        }
    }
}
