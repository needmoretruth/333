//! The shared vectors, and the sender against a fake endpoint on 127.0.0.1 (nothing reaches api.indexnow.org).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;

const KEY: &str = "0123456789abcdef0123456789abcdef";

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("../vectors.json")).unwrap()
}

fn pairs(v: &serde_json::Value) -> Vec<(String, String)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_str().unwrap().to_owned(), p[1].as_str().unwrap().to_owned()))
        .collect()
}

fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_owned()).collect()
}

#[test]
fn the_shared_vectors() {
    let v = vectors();
    for case in v["pending"].as_array().unwrap() {
        let accepted = pairs(&case["accepted"]).into_iter().collect();
        let got = pending(
            &pairs(&case["own"]),
            &accepted,
            case["today"].as_str().unwrap(),
            case["all"].as_bool().unwrap_or(false),
            case["sendGone"].as_bool().unwrap_or(false),
        );
        assert_eq!(got, (strings(&case["send"]), strings(&case["gone"])), "{}", case["name"]);
    }
    for case in v["earliestDay"].as_array().unwrap() {
        let now = case["now"].as_str().unwrap();
        // The vectors' times are whole UTC seconds; read them without a date library.
        let (date, time) = now.trim_end_matches('Z').split_once('T').unwrap();
        let d: Vec<i64> = date.split('-').map(|p| p.parse().unwrap()).collect();
        let t: Vec<u64> = time.split(':').map(|p| p.parse().unwrap()).collect();
        let days = days_from_civil(d[0], d[1], d[2]);
        let secs = days as u64 * 86_400 + t[0] * 3600 + t[1] * 60 + t[2];
        assert_eq!(earliest_day(UNIX_EPOCH + Duration::from_secs(secs)), case["day"].as_str().unwrap(), "{now}");
    }
    for case in v["pageHash"].as_array().unwrap() {
        let hash = case["hash"].as_str().unwrap();
        assert_eq!(page_hash(case["html"].as_str().unwrap()), hash);
        assert_eq!(page_hash(case["same_as"].as_str().unwrap()), hash);
        assert_ne!(page_hash(case["differs_from"].as_str().unwrap()), hash);
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A fake host: serves the key at /<KEY>.txt and answers POST /indexnow with `answers` in turn (the last repeats).
struct Fake {
    origin: String,
    posts: Arc<Mutex<Vec<serde_json::Value>>>,
}

fn fake(answers: &[u16], served_key: &str) -> Fake {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let posts = Arc::new(Mutex::new(Vec::new()));
    let (seen, answers, served_key) = (posts.clone(), answers.to_vec(), served_key.to_owned());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut length = 0;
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
            let (status, text) = if line.starts_with(&format!("GET /{KEY}.txt")) {
                (200, served_key.clone())
            } else if line.starts_with("POST /indexnow") {
                let mut posts = seen.lock().unwrap();
                posts.push(serde_json::from_slice(&body).unwrap());
                (answers[(posts.len() - 1).min(answers.len() - 1)], String::new())
            } else {
                (404, String::new())
            };
            let reply = format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nretry-after: 0\r\nconnection: close\r\n\r\n{text}",
                text.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
    });
    Fake { origin, posts }
}

impl Fake {
    fn opts(&self) -> Options {
        Options {
            endpoint: format!("{}/indexnow", self.origin),
            backoff: Duration::from_millis(1),
            ..Options::new(KEY)
        }
    }
    fn host(&self) -> String {
        self.origin.trim_start_matches("http://").to_owned()
    }
    fn sent(&self) -> usize {
        self.posts.lock().unwrap().len()
    }
}

/// A folder no other test of this run shares: tests run in parallel, and on Windows two of them read the same clock
/// value often enough that a name of process and time alone let one test's state file overwrite another's.
fn scratch() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("kit-indexnow-{}-{nanos}-{n}", std::process::id()))
}

#[test]
fn sends_once_records_and_then_sends_nothing() {
    let f = fake(&[202], KEY);
    let state = scratch().join("state.json");
    let pages = vec![(format!("{}/", f.origin), "h1".to_owned()), (format!("{}/a", f.origin), "h2".to_owned())];
    let first = notify(&pages, &f.opts(), Some(&state), SystemTime::now());
    assert!(first[0].ok, "{:?}", first);
    let body = f.posts.lock().unwrap()[0].clone();
    assert_eq!(body["host"], f.host());
    assert_eq!(body["keyLocation"], format!("{}/{KEY}.txt", f.origin));
    assert_eq!(body["urlList"].as_array().unwrap().len(), 2);
    assert_eq!(read_state(&state)[&f.host()].len(), 2);
    let second = notify(&pages, &f.opts(), Some(&state), SystemTime::now());
    assert_eq!((second[0].urls, f.sent()), (0, 1));
}

#[test]
fn a_refusal_is_not_retried_or_recorded_and_goes_next_time() {
    let f = fake(&[403, 200], KEY);
    let state = scratch().join("state.json");
    let pages = vec![(format!("{}/", f.origin), "2026-12-01".to_owned())];
    let refused = notify(&pages, &f.opts(), Some(&state), SystemTime::now());
    assert_eq!((refused[0].ok, f.sent()), (false, 1));
    let later = notify(&pages, &f.opts(), Some(&state), SystemTime::now());
    assert_eq!((later[0].ok, f.sent()), (true, 2));
}

#[test]
fn server_errors_are_tried_again_up_to_the_cap() {
    let f = fake(&[503, 429, 200], KEY);
    let ok = submit(&f.host(), &[format!("{}/", f.origin)], &f.opts());
    assert_eq!((ok.ok, f.sent()), (true, 3));
    let g = fake(&[500], KEY);
    let failed = submit(&g.host(), &[format!("{}/", g.origin)], &g.opts());
    assert_eq!((failed.ok, g.sent()), (false, 3));
}

#[test]
fn a_key_the_host_does_not_serve_sends_nothing() {
    let f = fake(&[200], "another-key-entirely");
    let result = submit(&f.host(), &[format!("{}/", f.origin)], &f.opts());
    assert_eq!((result.ok, f.sent()), (false, 0));
    assert!(result.detail.contains("not the key"), "{}", result.detail);
}

#[test]
fn more_than_ten_thousand_go_in_requests_of_ten_thousand() {
    let f = fake(&[200], KEY);
    let urls: Vec<String> = (0..=BATCH).map(|i| format!("{}/p{i}", f.origin)).collect();
    let result = submit(&f.host(), &urls, &f.opts());
    assert_eq!((result.ok, result.accepted), (true, BATCH + 1));
    let sizes: Vec<usize> = f.posts.lock().unwrap().iter().map(|p| p["urlList"].as_array().unwrap().len()).collect();
    assert_eq!(sizes, [BATCH, 1]);
}

#[test]
fn the_older_flat_record_reads_as_the_same_record() {
    let file = scratch().join("flat.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{"https://a.example/":"h1","https://b.example/x":"h2"}"#).unwrap();
    let state = read_state(&file);
    assert_eq!(state["a.example"]["https://a.example/"], "h1");
    assert_eq!(state["b.example"]["https://b.example/x"], "h2");
}
