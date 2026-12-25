//! What a program asks the internet for: only of the sites its user allowed, only
//! the way the node connects, and never of this computer or this home unless that
//! very address was allowed.

use n333_fetch::{Held, Request, Url, Via, exchange, route};
use n333_modkit::way::OFFLINE;
use n333_plugin::limits;
use n333_plugin::manifest::{Allow, is_public};
use n333_plugin::talk::Hear;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// One question of a program.
pub(crate) struct Ask {
    pub id: String,
    pub url: String,
    pub body: Option<String>,
    pub kind: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub home: PathBuf,
    pub allow: BTreeSet<Allow>,
}

/// Whether the program may read `url`, and whether it is near.
fn may(url: &Url, allow: &BTreeSet<Allow>) -> Option<bool> {
    if allow.contains(&Allow::Near(url.at())) {
        return Some(true);
    }
    let host = url.host().to_ascii_lowercase();
    let known = n333_plugin::manifest::is_host(&host) && (allow.contains(&Allow::AnySite) || allow.contains(&Allow::Site(host)));
    (known && url.is_tls() && url.port() == 443).then_some(false)
}

/// Asks, and what came of it.
pub(crate) fn fetch(a: Ask) -> Hear {
    let failed = |error: String| Hear::Fetched { id: a.id.clone(), status: 0, text: String::new(), error };
    let Some(url) = Url::parse(&a.url) else { return failed("not an https:// address".into()) };
    let Some(near) = may(&url, &a.allow) else {
        return failed(format!("{} is not in its `allow` (`internet:HOST` over https, or `near:HOST:PORT`)", url.at()));
    };
    // Nothing near goes through Tor, and nothing far goes round it.
    let via = if near && !a.home.join(OFFLINE).exists() { Ok(Via::Direct) } else { route(&a.home, None) };
    let via = match via {
        Ok(v) => v,
        Err(Held::Unknown(e)) => return failed(e),
        Err(_) => return failed("waiting".into()),
    };
    let headers: Vec<(String, String)> = a.headers.into_iter().collect();
    let r = Request { body: a.body.as_deref(), kind: a.kind.as_deref(), headers: &headers, who: "333-plugin", to: (!near).then_some(&is_public) };
    let allow = &a.allow;
    match exchange(&url, &r, via, limits::ANSWER, &|u| may(u, allow) == Some(near)) {
        Ok((status, bytes)) => Hear::Fetched { id: a.id, status, text: String::from_utf8_lossy(&bytes).into_owned(), error: String::new() },
        Err(e) => failed(e),
    }
}
