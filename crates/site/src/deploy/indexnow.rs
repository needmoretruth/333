//! Telling search engines which pages changed, once a release is running (IndexNow).
//!
//! Each page goes with its date ([`crate::deploy::lastmod`]) to the NMT kit's sender
//! (`nmt-indexnow`), which sends the addresses whose date differs from the one the
//! engines last accepted and keeps that record in `<releases>/.indexnow.json`, beside
//! the releases so that it outlives them. A submission that failed goes again with the
//! next release. The key that proves the site sent them is public by design: it is the
//! file `site/<key>.txt`, served at the site's root, whose text is its own name.
//!
//! NOTHING HERE CAN FAIL A DEPLOY. The release is already running when this is called;
//! a refused or unanswered request is one line in the journal, and crawlers still find
//! the change through the sitemap.

use std::path::Path;
use std::time::SystemTime;

use nmt_indexnow::{HostResult, Options};

use crate::site::{self, LANGUAGES, Lastmod, PAGES};

/// The record of what the engines accepted, in the releases folder.
const STATE_FILE: &str = ".indexnow.json";

/// Send the pages of `site` that changed since the engines last accepted them, and
/// log how each host ended.
pub(crate) fn notify(releases: &Path, site: &Path) {
    let Some(key) = key(site) else {
        tracing::warn!("there is no IndexNow key file; search engines are not told");
        return;
    };
    send(site, &releases.join(STATE_FILE), &Options::new(key));
}

fn send(site: &Path, state: &Path, options: &Options) -> Vec<HostResult> {
    let pages = pages(&site::read_lastmod(site));
    let results = nmt_indexnow::notify(&pages, options, Some(state), SystemTime::now());
    for result in &results {
        if result.ok {
            tracing::info!("IndexNow, {}: {}", result.host, result.detail);
        } else {
            tracing::warn!("IndexNow, {}: {}", result.host, result.detail);
        }
    }
    results
}

/// Every dated page: its address and its date, which is what tells a change.
fn pages(dates: &Lastmod) -> Vec<(String, String)> {
    LANGUAGES
        .iter()
        .filter_map(|language| Some((language, dates.get(language.tag)?)))
        .flat_map(|(language, dates)| {
            PAGES.iter().filter_map(move |page| {
                let date = dates.get(page.route)?;
                Some((language.url(page), date.clone()))
            })
        })
        .collect()
}

/// The key: the one file at the site's root named 32 hexadecimal digits and `.txt`
/// whose text is that name.
fn key(site: &Path) -> Option<String> {
    std::fs::read_dir(site).ok()?.find_map(|entry| {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        let stem = name.strip_suffix(".txt")?;
        let hex = stem.len() == 32 && stem.bytes().all(|byte| byte.is_ascii_hexdigit());
        let text = std::fs::read_to_string(entry.path()).ok()?;
        (hex && text.trim() == stem).then(|| stem.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    fn repository_site() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site")
    }

    #[test]
    fn the_repository_has_its_key() {
        assert_eq!(key(&repository_site()).map(|key| key.len()), Some(32));
    }

    /// A stand-in for the site and the endpoint: serves `/<key>.txt` and records the
    /// address lists posted to `/submit`.
    fn stub(key: String) -> (String, Arc<Mutex<Vec<Vec<String>>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let posted = Arc::new(Mutex::new(Vec::new()));
        let seen = posted.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut line, mut length) = (String::new(), 0);
                reader.read_line(&mut line).unwrap();
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let (status, text) = if line.starts_with(&format!("GET /{key}.txt ")) {
                    (200, key.clone())
                } else if line.starts_with("POST /submit ") {
                    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    let urls = body["urlList"].as_array().unwrap();
                    let urls = urls.iter().map(|u| u.as_str().unwrap().to_owned());
                    seen.lock().unwrap().push(urls.collect());
                    (202, String::new())
                } else {
                    (404, String::new())
                };
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}",
                    text.len()
                );
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        (origin, posted)
    }

    fn dated(dir: &Path, dates: &[(&str, &str, &str)]) {
        let mut lastmod = Lastmod::new();
        for (tag, route, date) in dates {
            let language = lastmod.entry((*tag).to_owned()).or_default();
            language.insert((*route).to_owned(), (*date).to_owned());
        }
        std::fs::create_dir_all(dir).unwrap();
        let text = serde_json::to_string(&lastmod).unwrap();
        std::fs::write(dir.join(site::LASTMOD_FILE), text).unwrap();
    }

    /// Two releases in a row, against a stub: the first sends every dated page, the
    /// second only the ones whose date changed or that are new, and a third with no
    /// change sends nothing.
    #[test]
    fn only_the_changed_pages_are_sent() {
        let scratch = std::env::temp_dir().join(format!("n333-indexnow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let key = key(&repository_site()).unwrap();
        let (origin, posted) = stub(key.clone());
        let options = Options {
            endpoint: format!("{origin}/submit"),
            key_location: Some(format!("{origin}/{key}.txt")),
            backoff: Duration::from_millis(1),
            ..Options::new(key)
        };
        let state = scratch.join(STATE_FILE);
        let (one, two) = (scratch.join("one"), scratch.join("two"));
        let old = "2020-01-01";
        dated(&one, &[("en", "", old), ("en", "law", old)]);
        dated(
            &two,
            &[
                ("en", "", old),
                ("en", "law", "2020-02-02"),
                ("en", "about", old),
                ("ko", "", old),
            ],
        );

        let first = send(&one, &state, &options);
        let second = send(&two, &state, &options);
        let third = send(&two, &state, &options);

        assert!(
            first
                .iter()
                .chain(&second)
                .chain(&third)
                .all(|result| result.ok)
        );
        assert_eq!(
            *posted.lock().unwrap(),
            [
                vec!["https://the333.dev/", "https://the333.dev/law"],
                vec![
                    "https://the333.dev/law",
                    "https://the333.dev/about",
                    "https://the333.dev/ko/"
                ],
            ]
        );
        assert_eq!(third.iter().map(|result| result.urls).sum::<usize>(), 0);
        std::fs::remove_dir_all(&scratch).unwrap();
    }
}
