//! IndexNow for Rust products: tells the engines that take it (Bing, Naver, Yandex, Seznam, Yep and the others in
//! indexnow.org/searchengines.json, which share every submission) which public addresses changed. Google does not
//! take IndexNow; it reads the sitemap's lastmod (search rules 5 and 6, skill nmt-search).
//!
//! The same rules as the kit's `ts/indexnow.ts`, which explains where each came from; `vectors.json` holds both to
//! them. In short: what goes is decided against a record of what the engines last accepted, so a failed submission
//! goes again with the next run; an address whose token (hash, version, lastmod) is a bare day dated today goes again;
//! one request per host of at most 10,000 addresses; the key file is read first; at most three tries, only after a
//! network error, 429 or 5xx; nothing panics or fails the caller, every host ends as a [`HostResult`].
//!
//! Products carry a byte-identical copy written by `node ~/nmt/kit/bin/kit.mjs sync`; edit it in ~/nmt/kit only.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

/// The shared endpoint: any participant passes a submission on to the others.
pub const ENDPOINT: &str = "https://api.indexnow.org/indexnow";
/// The protocol's ceiling for one request.
pub const BATCH: usize = 10_000;

/// Host → address → the token the engines last accepted.
pub type State = BTreeMap<String, BTreeMap<String, String>>;

/// How to send. [`Options::new`] gives the kit's defaults.
#[derive(Clone, Debug)]
pub struct Options {
    pub key: String,
    pub endpoint: String,
    /// Where the key is served; default `<origin of the addresses>/<key>.txt`.
    pub key_location: Option<String>,
    pub verify_key: bool,
    pub attempts: u32,
    pub backoff: Duration,
    pub max_wait: Duration,
    pub timeout: Duration,
    /// Decide and check the key, send nothing, record nothing.
    pub dry: bool,
    /// Send every address, changed or not (after a key change).
    pub all: bool,
    /// Send addresses accepted before and now missing (only when the list is complete for its hosts).
    pub send_gone: bool,
}

impl Options {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            endpoint: ENDPOINT.to_owned(),
            key_location: None,
            verify_key: true,
            attempts: 3,
            backoff: Duration::from_secs(5),
            max_wait: Duration::from_secs(60),
            timeout: Duration::from_secs(15),
            dry: false,
            all: false,
            send_gone: false,
        }
    }
}

/// How one host ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostResult {
    pub host: String,
    /// Addresses this run had for the host.
    pub urls: usize,
    /// How many of them, from the front, the endpoint accepted.
    pub accepted: usize,
    pub ok: bool,
    pub detail: String,
}

/// The protocol's key: 8 to 128 letters, digits or dashes.
pub fn is_key(key: &str) -> bool {
    (8..=128).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Today's date where it is earliest on Earth (UTC-12), so a bare-day token dated today anywhere is not before it.
pub fn earliest_day(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = (secs.saturating_sub(12 * 3600) / 86_400) as i64;
    // Civil date from days since 1970-01-01 (H. Hinnant, "chrono-Compatible Low-Level Date Algorithms").
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn is_day(token: &str) -> bool {
    let b = token.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// What one host sends: addresses whose token differs from the accepted one, addresses dated (bare day) on or after
/// `today`, every address with `all`, and with `send_gone` the accepted addresses no longer in `own`.
pub fn pending(
    own: &[(String, String)],
    accepted: &BTreeMap<String, String>,
    today: &str,
    all: bool,
    send_gone: bool,
) -> (Vec<String>, Vec<String>) {
    let send = own
        .iter()
        .filter(|(url, token)| all || accepted.get(url) != Some(token) || (is_day(token) && token.as_str() >= today))
        .map(|(url, _)| url.clone())
        .collect();
    let gone = if send_gone {
        accepted.keys().filter(|url| !own.iter().any(|(u, _)| u == *url)).cloned().collect()
    } else {
        Vec::new()
    };
    (send, gone)
}

/// A built page's token: its hash with hashed asset names cut out, so a rebuild of the same words is no change.
pub fn page_hash(html: &str) -> String {
    let mut stable = String::with_capacity(html.len());
    let mut rest = html;
    loop {
        let next = ["/assets/", "/_next/static/"].iter().filter_map(|m| rest.find(m).map(|at| (at, *m))).min();
        let Some((at, marker)) = next else { break };
        stable.push_str(&rest[..at + marker.len()]);
        rest = &rest[at + marker.len()..];
        let end = rest.find(|c: char| c == '"' || c == '\'' || c == ')' || c.is_whitespace()).unwrap_or(rest.len());
        rest = &rest[end..];
    }
    stable.push_str(rest);
    Sha256::digest(stable.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty()).then_some(host)
}

fn origin_of(url: &str) -> Option<String> {
    let (scheme, _) = url.split_once("://")?;
    Some(format!("{scheme}://{}", host_of(url)?))
}

enum Answer {
    Status(u16, String, Option<Duration>),
    Error(String),
}

impl Answer {
    fn describe(&self) -> String {
        match self {
            Answer::Status(status, text, _) if text.is_empty() => status.to_string(),
            Answer::Status(status, text, _) => {
                format!("{status} \"{}\"", text.chars().take(200).collect::<String>())
            }
            Answer::Error(error) => format!("no answer ({error})"),
        }
    }
}

/// One request, retried after a network error, 429 or 5xx; the last answer.
fn request(agent: &ureq::Agent, opts: &Options, post: Option<&str>, url: &str) -> Answer {
    let attempts = opts.attempts.max(1);
    let mut last = Answer::Error("not tried".to_owned());
    for attempt in 1..=attempts {
        let sent = match post {
            Some(body) => agent
                .post(url)
                .header("User-Agent", "nmt-indexnow/1")
                .header("Content-Type", "application/json; charset=utf-8")
                .send(body),
            None => agent.get(url).header("User-Agent", "nmt-indexnow/1").call(),
        };
        last = match sent {
            Ok(mut res) => {
                let status = res.status().as_u16();
                let after = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .map(Duration::from_secs);
                let text = res.body_mut().read_to_string().unwrap_or_default();
                Answer::Status(status, text.trim().to_owned(), after)
            }
            Err(error) => Answer::Error(error.to_string()),
        };
        if let Answer::Status(status, _, _) = last {
            if status < 500 && status != 429 {
                return last;
            }
        }
        if attempt < attempts {
            let wait = match last {
                Answer::Status(_, _, Some(after)) => after,
                _ => opts.backoff * attempt,
            };
            std::thread::sleep(wait.min(opts.max_wait));
        }
    }
    last
}

/// Sends `urls` (all on `host`) in requests of at most [`BATCH`], after reading the key file.
pub fn submit(host: &str, urls: &[String], opts: &Options) -> HostResult {
    let done = |accepted: usize, ok: bool, detail: String| HostResult {
        host: host.to_owned(),
        urls: urls.len(),
        accepted,
        ok,
        detail,
    };
    if urls.is_empty() {
        return done(0, true, "nothing to send".to_owned());
    }
    if !is_key(&opts.key) {
        return done(0, false, "the key is not 8 to 128 letters, digits or dashes; not sent".to_owned());
    }
    if let Some(stray) = urls.iter().find(|url| host_of(url) != Some(host)) {
        return done(0, false, format!("{stray} is not on {host}; not sent"));
    }
    let key_location = opts.key_location.clone().unwrap_or_else(|| {
        let origin = origin_of(&urls[0]).unwrap_or_else(|| format!("https://{host}"));
        format!("{origin}/{}.txt", opts.key)
    });
    let agent: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(opts.timeout)).http_status_as_error(false).build().into();
    if opts.verify_key {
        let served = request(&agent, opts, None, &key_location);
        if !matches!(&served, Answer::Status(200, text, _) if *text == opts.key) {
            let detail = format!("the key file {key_location} answered {}, not the key; not sent", served.describe());
            return done(0, false, detail);
        }
    }
    if opts.dry {
        return done(0, true, format!("{} would be sent (dry run)", urls.len()));
    }
    for (index, batch) in urls.chunks(BATCH).enumerate() {
        let body = serde_json::json!({
            "host": host,
            "key": opts.key,
            "keyLocation": key_location,
            "urlList": batch,
        })
        .to_string();
        let answer = request(&agent, opts, Some(&body), &opts.endpoint);
        if !matches!(answer, Answer::Status(200 | 202, _, _)) {
            let from = index * BATCH;
            let detail = format!(
                "{} of {} not accepted: {}; they go with the next run",
                urls.len() - from,
                urls.len(),
                answer.describe()
            );
            return done(from, false, detail);
        }
    }
    done(urls.len(), true, format!("{} sent and accepted", urls.len()))
}

/// Reads the record; a missing or unreadable file is an empty record. Takes the older flat form (address → token).
pub fn read_state(file: &Path) -> State {
    let mut state = State::new();
    let Ok(text) = std::fs::read_to_string(file) else { return state };
    let Ok(serde_json::Value::Object(top)) = serde_json::from_str(&text) else { return state };
    let mut put = |url: &str, token: &serde_json::Value| {
        if let (Some(host), Some(token)) = (host_of(url), token.as_str()) {
            state.entry(host.to_owned()).or_default().insert(url.to_owned(), token.to_owned());
        }
    };
    for (key, value) in &top {
        match value {
            serde_json::Value::Object(urls) => urls.iter().for_each(|(url, token)| put(url, token)),
            token => put(key, token),
        }
    }
    state
}

pub fn write_state(file: &Path, state: &State) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("tmp");
    let text = serde_json::to_string_pretty(state).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, format!("{text}\n"))?;
    // On Windows a file just written can be held for a moment (by a virus scanner or the indexer), and the rename
    // then fails with access denied: a few short tries let the record land instead of being dropped.
    let mut tries = 0;
    loop {
        match std::fs::rename(&tmp, file) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && tries < 5 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(20 * tries));
            }
            done => return done,
        }
    }
}

/// Sends what changed in `pages` (address, token) since the record in `state_file`, host by host, and records what
/// was accepted. Without a record file every address is sent and nothing is recorded.
pub fn notify(
    pages: &[(String, String)],
    opts: &Options,
    state_file: Option<&Path>,
    now: SystemTime,
) -> Vec<HostResult> {
    let mut state = state_file.map(read_state).unwrap_or_default();
    let today = earliest_day(now);
    let mut hosts: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();
    for (url, token) in pages {
        if let Some(host) = host_of(url) {
            hosts.entry(host).or_default().push((url.clone(), token.clone()));
        }
    }
    let mut results = Vec::new();
    for (host, own) in hosts {
        let accepted = state.entry(host.to_owned()).or_default();
        let (send, gone) = pending(&own, accepted, &today, opts.all, opts.send_gone);
        let urls: Vec<String> = send.into_iter().chain(gone).collect();
        let result = submit(host, &urls, opts);
        if !opts.dry && state_file.is_some() {
            for (i, url) in urls.iter().enumerate() {
                let token = own.iter().find(|(u, _)| u == url).map(|(_, t)| t);
                match (i < result.accepted, token) {
                    (true, Some(token)) => {
                        accepted.insert(url.clone(), token.clone());
                    }
                    (true, None) | (false, Some(_)) => {
                        accepted.remove(url);
                    }
                    (false, None) => {}
                }
            }
        }
        results.push(result);
    }
    if let (Some(file), false) = (state_file, opts.dry) {
        state.retain(|_, urls| !urls.is_empty());
        if let Err(error) = write_state(file, &state) {
            results.iter_mut().for_each(|r| r.detail.push_str(&format!("; the record was not written ({error})")));
        }
    }
    results
}

#[cfg(test)]
mod tests;
