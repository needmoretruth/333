//! A stand-in for an S3-compatible bucket inside the lab, so the archive's
//! upload and snapshot path runs whole without a cloud:
//! `n333-lab fake-s3 LISTEN DIR BUCKET KEY SECRET [PRETEND_BYTES]`.
//!
//! Plain HTTP on the lab network. It checks every request's SigV4 presigned
//! query signature on its own (HMAC-SHA256, not the archive's library), keeps
//! objects as files under DIR, answers PUT, GET, HEAD and ListObjectsV2, and
//! refuses DELETE. Each request is one log line (`S3 <method> <key> <bytes>
//! auth=<ok|bad> sse=<none|...> at=<unix seconds>`), so a scene can count what was
//! sent and when. With
//! PRETEND_BYTES it lists one more object of that size it does not hold, so the
//! archive's 20 GB check can be met without 20 GB.

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// The most bytes one object may have.
const MAX_BODY: usize = 1 << 30;

/// Keys listed in one page, as S3.
const PAGE: usize = 1000;

struct Bucket {
    dir: PathBuf,
    name: String,
    key: String,
    secret: String,
    pretend: u64,
}

fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    let Ok(mut m) = <Hmac<Sha256> as KeyInit>::new_from_slice(key) else { return Vec::new() };
    m.update(data);
    m.finalize().into_bytes().to_vec()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `%XX` decoding of a URL part.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let pair = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b.get(i), pair) {
            (Some(b'%'), Some(x)) => {
                out.push(x);
                i += 3;
            }
            (Some(c), _) => {
                out.push(*c);
                i += 1;
            }
            (None, _) => break,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// SigV4 URI encoding: unreserved characters kept, `/` kept when `path`.
fn encode(s: &str, path: bool) -> String {
    s.bytes()
        .map(|c| match c {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(c).to_string(),
            b'/' if path => "/".into(),
            _ => format!("%{c:02X}"),
        })
        .collect()
}

/// Seconds since 1970 of an `X-Amz-Date` (`YYYYMMDDTHHMMSSZ`).
fn amz_time(t: &str) -> Option<u64> {
    let n = |r: std::ops::Range<usize>| t.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(4..6)?, n(6..8)?);
    let (hh, mm, ss) = (n(9..11)?, n(11..13)?, n(13..15)?);
    // Days from civil (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// Whether a presigned request (`path` and `query` as sent) is signed with
/// `secret` for access key `key`, and not expired at `now` (unchecked when none).
fn signed(method: &str, path: &str, query: &str, host: &str, key: &str, secret: &str, now: Option<u64>) -> bool {
    let mut pairs: Vec<(String, String)> =
        query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(k, v)| (decode(k), decode(v))).collect();
    let get = |k: &str| pairs.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
    let (Some(alg), Some(cred), Some(date), Some(expires), Some(headers), Some(sig)) =
        (get("X-Amz-Algorithm"), get("X-Amz-Credential"), get("X-Amz-Date"), get("X-Amz-Expires"), get("X-Amz-SignedHeaders"), get("X-Amz-Signature"))
    else {
        return false;
    };
    let mut parts = cred.split('/');
    let (Some(id), Some(day), Some(region), Some(service)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return false };
    if alg != "AWS4-HMAC-SHA256" || id != key || headers != "host" || !date.starts_with(day) {
        return false;
    }
    let fresh = now.is_none_or(|now| amz_time(&date).zip(expires.parse::<u64>().ok()).is_some_and(|(t, e)| t <= now + 900 && now <= t + e));
    pairs.retain(|(k, _)| k != "X-Amz-Signature");
    let mut q: Vec<String> = pairs.iter().map(|(k, v)| format!("{}={}", encode(k, false), encode(v, false))).collect();
    q.sort();
    let canonical = format!("{method}\n{}\n{}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD", encode(&decode(path), true), q.join("&"));
    let scope = format!("{day}/{region}/{service}/aws4_request");
    let to_sign = format!("AWS4-HMAC-SHA256\n{date}\n{scope}\n{}", hex(&Sha256::digest(canonical.as_bytes())));
    let mut k = hmac(format!("AWS4{secret}").as_bytes(), day.as_bytes());
    for part in [region, service, "aws4_request"] {
        k = hmac(&k, part.as_bytes());
    }
    fresh && hex(&hmac(&k, to_sign.as_bytes())) == sig
}

impl Bucket {
    /// The file of object `key`, if the key is one a bucket can hold.
    fn file(&self, key: &str) -> Option<PathBuf> {
        (!key.is_empty() && !key.split('/').any(|p| p.is_empty() || p == "." || p == "..")).then(|| self.dir.join(key))
    }

    /// Every object under the bucket directory: key and size, sorted.
    fn objects(&self) -> Vec<(String, u64)> {
        fn walk(root: &Path, at: &Path, out: &mut Vec<(String, u64)>) {
            for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else if let (Ok(rel), Ok(m)) = (p.strip_prefix(root), e.metadata()) {
                    out.push((rel.to_string_lossy().into_owned(), m.len()));
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.dir, &self.dir, &mut out);
        if self.pretend > 0 {
            out.push(("other/filler".into(), self.pretend));
        }
        out.sort();
        out
    }

    fn list(&self, query: &str) -> String {
        let get = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).map(decode).unwrap_or_default();
        let (prefix, after) = (get("prefix"), get("continuation-token"));
        let all: Vec<(String, u64)> = self.objects().into_iter().filter(|(k, _)| k.starts_with(&prefix) && *k > after).collect();
        let page = all.get(..PAGE.min(all.len())).unwrap_or_default();
        let truncated = all.len() > page.len();
        let mut x = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>{}</Name><Prefix>{}</Prefix><KeyCount>{}</KeyCount><MaxKeys>{PAGE}</MaxKeys><EncodingType>url</EncodingType><IsTruncated>{truncated}</IsTruncated>",
            self.name,
            encode(&prefix, true),
            page.len()
        );
        for (k, size) in page {
            x.push_str(&format!("<Contents><Key>{}</Key><LastModified>2026-01-01T00:00:00.000Z</LastModified><ETag>\"0\"</ETag><Size>{size}</Size><StorageClass>STANDARD</StorageClass></Contents>", encode(k, true)));
        }
        if let (true, Some((last, _))) = (truncated, page.last()) {
            x.push_str(&format!("<NextContinuationToken>{}</NextContinuationToken>", encode(last, true)));
        }
        x + "</ListBucketResult>"
    }

    /// One request: (status, body, log line).
    fn answer(&self, method: &str, target: &str, host: &str, sse: Option<&str>, body: &[u8]) -> (u16, Vec<u8>, String) {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let auth = signed(method, path, query, host, &self.key, &self.secret, Some(now));
        let rest = decode(path).trim_start_matches('/').to_string();
        let key = rest.strip_prefix(&self.name).map(|k| k.trim_start_matches('/').to_string());
        let line = |n: usize, key: &str| format!("S3 {method} {key} {n} auth={} sse={} at={now}", if auth { "ok" } else { "bad" }, sse.unwrap_or("none"));
        let Some(key) = key.filter(|_| auth) else { return (403, Vec::new(), line(body.len(), &rest)) };
        let file = self.file(&key);
        let (status, out) = match (method, file) {
            ("GET", _) if key.is_empty() && query.contains("list-type=2") => (200, self.list(query).into_bytes()),
            ("PUT", Some(f)) => {
                let ok = f.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::write(&f, body).is_ok();
                (if ok { 200 } else { 500 }, Vec::new())
            }
            ("GET" | "HEAD", Some(f)) => std::fs::read(&f).map_or((404, Vec::new()), |b| (200, b)),
            ("DELETE", _) => (405, Vec::new()),
            _ => (400, Vec::new()),
        };
        let n = if method == "PUT" { body.len() } else { out.len() };
        (status, out, line(n, &key))
    }
}

/// Serves one connection until it closes (keep-alive, as HTTP clients pool).
fn serve(b: &Bucket, stream: TcpStream) -> io::Result<()> {
    let mut w = stream.try_clone()?;
    let mut r = BufReader::new(stream);
    loop {
        let mut first = String::new();
        if r.read_line(&mut first)? == 0 {
            return Ok(());
        }
        let mut words = first.split_whitespace();
        let (method, target) = (words.next().unwrap_or_default().to_string(), words.next().unwrap_or_default().to_string());
        let (mut length, mut host, mut sse) = (0usize, String::new(), None);
        loop {
            let mut h = String::new();
            if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
                break;
            }
            let Some((k, v)) = h.split_once(':') else { continue };
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => length = v.trim().parse().unwrap_or(0),
                "host" => host = v.trim().to_string(),
                k if k.starts_with("x-amz-server-side-encryption") => sse = Some(v.trim().to_string()),
                _ => {}
            }
        }
        if length > MAX_BODY {
            return Err(io::Error::other("body too large"));
        }
        let mut body = vec![0u8; length];
        r.read_exact(&mut body)?;
        let (status, out, line) = b.answer(&method, &target, &host, sse.as_deref(), &body);
        println!("{line} -> {status}");
        let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nContent-Type: application/xml\r\n\r\n", out.len());
        w.write_all(head.as_bytes())?;
        if method != "HEAD" {
            w.write_all(&out)?;
        }
        w.flush()?;
    }
}

/// Runs the stand-in until killed.
///
/// # Errors
/// When the address cannot be listened on or the arguments are wrong.
pub(crate) fn run(args: &[&str]) -> io::Result<()> {
    let [listen, dir, name, key, secret, rest @ ..] = args else {
        return Err(io::Error::other("usage: n333-lab fake-s3 LISTEN DIR BUCKET KEY SECRET [PRETEND_BYTES]"));
    };
    let pretend = rest.first().and_then(|p| p.parse().ok()).unwrap_or(0);
    std::fs::create_dir_all(dir)?;
    let b = Arc::new(Bucket { dir: PathBuf::from(dir), name: (*name).into(), key: (*key).into(), secret: (*secret).into(), pretend });
    let l = TcpListener::bind(listen)?;
    println!("fake-s3 on {listen}, bucket {name}");
    for s in l.incoming().flatten() {
        let b = Arc::clone(&b);
        std::thread::spawn(move || {
            let _ = serve(&b, s);
        });
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The presigned GET of the AWS SigV4 documentation, the known-good control:
    /// the stand-in accepts it, and refuses it with one character changed.
    #[test]
    fn checks_the_documented_presigned_request() {
        let q = "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20130524%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20130524T000000Z&X-Amz-Expires=86400&X-Amz-SignedHeaders=host&X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"; // secret-scan: allow the AWS documentation example key
        let (host, key, secret) = ("examplebucket.s3.amazonaws.com", "AKIAIOSFODNN7EXAMPLE", "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY"); // secret-scan: allow the AWS documentation example key
        assert!(signed("GET", "/test.txt", q, host, key, secret, None));
        assert!(!signed("GET", "/test.txu", q, host, key, secret, None));
        assert!(!signed("PUT", "/test.txt", q, host, key, secret, None));
        assert!(!signed("GET", "/test.txt", q, host, key, "another", None));
        let day = amz_time("20130524T000000Z").unwrap();
        assert_eq!(day, 1_369_353_600);
        assert!(signed("GET", "/test.txt", q, host, key, secret, Some(day + 86_400)));
        assert!(!signed("GET", "/test.txt", q, host, key, secret, Some(day + 86_401)), "expired");
    }
}
