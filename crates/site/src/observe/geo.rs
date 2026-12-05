//! Where on the map a node is: the country and whole degrees of the address its
//! records state, from an IP-to-place database (`--geo`, a MaxMind DB file such
//! as DB-IP's free "IP to City Lite", CC BY 4.0, which the page credits).
//!
//! Only what every node already holds goes in: the address a node states in its
//! own signed records. An onion address is Tor and placed nowhere (D-54, D-83); a
//! node that states no address is not placed. Places are rounded to whole degrees
//! (D-54), about 100 km, and the page draws them added up per degree.
//!
//! The database is large (about 125 MB), so the places found are kept in a small
//! file beside the observation, and the database is opened only when an address
//! is not in it yet.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic;

/// The kept places' file, beside the observation. Only the site's observer reads it.
const CACHE_FILE: &str = "places-found.json";

/// Only the observer's user reads the kept places: they are keyed by address.
const CACHE_MODE: u32 = 0o600;

/// How a node is reached, which says how it can be placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Reach {
    /// At an address of its own.
    Direct,
    /// Through a door another node holds open, at that node's address.
    Door,
    /// At an onion address.
    Tor,
    /// It states no address.
    None,
}

/// A place, whole degrees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Spot {
    /// ISO 3166-1 alpha-2, upper case.
    pub(crate) country: String,
    /// Degrees east.
    pub(crate) lon: i32,
    /// Degrees north.
    pub(crate) lat: i32,
}

/// How a node with `address` is reached.
pub(crate) fn reach(address: Option<&str>, door: bool) -> Reach {
    match address {
        None => Reach::None,
        Some(a) if host(a).ends_with(".onion") => Reach::Tor,
        Some(_) if door => Reach::Door,
        Some(_) => Reach::Direct,
    }
}

/// The host of `host:port`, without brackets, lower case.
fn host(address: &str) -> String {
    let cut = address
        .rfind(':')
        .map_or(address, |at| address.get(..at).unwrap_or(address));
    cut.trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase()
}

/// Finds places for addresses, keeping what it found.
pub(crate) struct Finder {
    /// The database, if one was given.
    database: Option<PathBuf>,
    /// Opened on the first address not kept.
    reader: Option<maxminddb::Reader<Vec<u8>>>,
    /// Places found before, by host; `None` for a host the database has no place for.
    kept: BTreeMap<String, Option<Spot>>,
    /// The hosts asked for in this run, so the file keeps only the nodes there are.
    asked: BTreeMap<String, Option<Spot>>,
    /// Where `kept` is written.
    file: PathBuf,
}

impl Finder {
    /// A finder over `database` keeping its finds beside `observation`.
    pub(crate) fn new(database: Option<&Path>, observation: &Path) -> Self {
        let file = observation.with_file_name(CACHE_FILE);
        let kept = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            database: database.map(Path::to_path_buf),
            reader: None,
            kept,
            asked: BTreeMap::new(),
            file,
        }
    }

    /// The place of `address`, if it is an IP the database places.
    pub(crate) fn place(&mut self, address: &str) -> Option<Spot> {
        let host = host(address);
        let ip: IpAddr = host.parse().ok()?;
        self.database.as_ref()?;
        let found = match self.kept.get(&host) {
            Some(spot) => spot.clone(),
            None => self.look_up(ip),
        };
        self.asked.insert(host, found.clone());
        found
    }

    /// One address in the database, opening it if it is not yet.
    fn look_up(&mut self, ip: IpAddr) -> Option<Spot> {
        if self.reader.is_none() {
            let path = self.database.as_ref()?;
            match maxminddb::Reader::open_readfile(path) {
                Ok(reader) => self.reader = Some(reader),
                Err(error) => {
                    tracing::warn!("{} cannot be read: {error}", path.display());
                    self.database = None;
                    return None;
                }
            }
        }
        let city: maxminddb::geoip2::City<'_> =
            self.reader.as_ref()?.lookup(ip).ok()?.decode().ok()??;
        let country = city.country.iso_code?.to_ascii_uppercase();
        let (lat, lon) = (city.location.latitude?, city.location.longitude?);
        Some(Spot {
            country,
            lon: whole(lon, 180.0)?,
            lat: whole(lat, 90.0)?,
        })
    }

    /// Keep this run's finds for the next run. A failure is logged: the next run
    /// looks them up again.
    pub(crate) fn keep(self) {
        if self.asked == self.kept || self.database.is_none() {
            return;
        }
        let written = serde_json::to_vec(&self.asked)
            .map_err(std::io::Error::other)
            .and_then(|bytes| atomic::write(&self.file, &bytes, CACHE_MODE));
        if let Err(error) = written {
            tracing::warn!("{} could not be written: {error}", self.file.display());
        }
    }
}

/// Degrees rounded to whole ones, halves up, if within `limit`.
#[allow(clippy::cast_possible_truncation)] // in range: checked to be within the limit first
fn whole(degrees: f64, limit: f64) -> Option<i32> {
    (degrees.is_finite() && degrees.abs() <= limit).then(|| (degrees + 0.5).floor() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_onion_is_tor_a_door_is_a_door_and_no_address_is_none() {
        assert_eq!(reach(Some("abc.onion:3333"), false), Reach::Tor);
        assert_eq!(reach(Some("192.0.2.7:3333"), true), Reach::Door);
        assert_eq!(reach(Some("[2001:db8::1]:3333"), false), Reach::Direct);
        assert_eq!(reach(None, false), Reach::None);
        assert_eq!(host("[2001:DB8::1]:3333"), "2001:db8::1");
        assert_eq!(
            (whole(-2.5, 180.0), whole(37.56, 90.0), whole(91.0, 90.0)),
            (Some(-2), Some(38), None)
        );
    }

    #[test]
    fn without_a_database_nothing_is_placed() {
        let mut finder = Finder::new(None, Path::new("/nonexistent/network.json"));
        assert_eq!(finder.place("192.0.2.7:3333"), None);
    }
}
