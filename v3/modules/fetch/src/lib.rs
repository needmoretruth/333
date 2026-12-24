//! A small HTTP/1.1 client for one job: GET a file, or the rest of one from a
//! byte offset, following redirects, over TLS (rustls, the server's certificate
//! checked by the operating system's own store of authorities) or
//! plain HTTP, straight out or through a SOCKS5 proxy that is handed the name
//! (Tor: the machine's resolver never sees it).
//!
//! Nothing it brings is trusted for having come over TLS: every file is checked
//! against its source's signed manifest afterwards. TLS only keeps an onlooker
//! from reading which versions this machine asks for.

#![forbid(unsafe_code)]

pub mod release;
mod route;
pub use route::{Held, route};

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rustls_platform_verifier::BuilderVerifierExt;

/// In every error of a host that was not reached at all.
pub const UNREACHED: &str = "no connection";

/// How long a connection or a read may stall.
const STALL: Duration = Duration::from_secs(30);
/// The most redirects followed (a release URL redirects once, to its storage).
const MAX_REDIRECTS: usize = 5;
/// The most bytes of a response head.
const MAX_HEAD: usize = 16 * 1024;

/// How connections leave the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    /// Straight out.
    Direct,
    /// Through a SOCKS5 proxy (the Tor module's port), which resolves names.
    Socks(SocketAddr),
}

/// A URL this client reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    tls: bool,
    host: String,
    port: u16,
    path: String,
}

impl Url {
    /// Reads `http://` and `https://` URLs.
    pub fn parse(s: &str) -> Option<Self> {
        let (tls, rest) = if let Some(r) = s.strip_prefix("https://") { (true, r) } else { (false, s.strip_prefix("http://")?) };
        let (authority, path) = rest.find('/').map_or((rest, "/"), |i| (rest.get(..i).unwrap_or(rest), rest.get(i..).unwrap_or("/")));
        let default = if tls { 443 } else { 80 };
        let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
            let (h, after) = v6.split_once(']')?;
            (h.to_string(), after.strip_prefix(':').map_or(Some(default), |p| p.parse().ok())?)
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h.to_string(), p.parse().ok()?),
                None => (authority.to_string(), default),
            }
        };
        let fine = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b)) && !path.contains([' ', '\r', '\n']);
        fine.then(|| Self { tls, host, port, path: path.to_string() })
    }

    /// `location` read against this URL (absolute, or a path on the same host).
    fn join(&self, location: &str) -> Option<Self> {
        if location.starts_with('/') {
            return Self::parse(&format!("{}://{}:{}{location}", if self.tls { "https" } else { "http" }, self.authority(), self.port));
        }
        Self::parse(location)
    }

    /// The name or address it is on.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Its port.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// `HOST:PORT`, in small letters.
    #[must_use]
    pub fn at(&self) -> String {
        format!("{}:{}", self.authority(), self.port).to_ascii_lowercase()
    }

    /// Whether it is read over TLS.
    #[must_use]
    pub const fn is_tls(&self) -> bool {
        self.tls
    }

    fn authority(&self) -> String {
        if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() }
    }
}

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

fn tls_config() -> Result<Arc<rustls::ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            // The system's store, not a list built into this program: a list fixed
            // at release goes stale as authorities are added and retired, and then
            // the updater could never reach the release that would bring a new one.
            let c = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .map_err(|e| e.to_string())?
                .with_platform_verifier()
                .map_err(|e| format!("the system's certificate store: {e}"))?
                .with_no_client_auth();
            Ok(Arc::new(c))
        })
        .clone()
}

/// A connection through a SOCKS5 proxy to `host:port`, the name resolved by the
/// proxy. The user name `who` keeps what is asked under it on circuits of its own.
fn socks(proxy: SocketAddr, host: &str, port: u16, who: &str) -> io::Result<TcpStream> {
    let mut s = TcpStream::connect_timeout(&proxy, STALL)?;
    s.set_read_timeout(Some(STALL))?;
    s.write_all(&[5, 1, 2])?;
    let mut two = [0u8; 2];
    s.read_exact(&mut two)?;
    if two != [5, 2] {
        return Err(io::Error::other("the SOCKS proxy refused user name authentication"));
    }
    let mut user = vec![1, u8::try_from(who.len()).map_err(|_| io::Error::other("user name too long"))?];
    user.extend_from_slice(who.as_bytes());
    user.extend_from_slice(&[1, b'x']);
    s.write_all(&user)?;
    s.read_exact(&mut two)?;
    let name = u8::try_from(host.len()).map_err(|_| io::Error::other("host name too long"))?;
    let mut req = vec![5, 1, 0, 3, name];
    req.extend_from_slice(host.as_bytes());
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req)?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head)?;
    if head[1] != 0 {
        return Err(io::Error::other(format!("the SOCKS proxy could not reach {host}:{port} (reply {})", head[1])));
    }
    let rest = match head[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut n = [0u8; 1];
            s.read_exact(&mut n)?;
            usize::from(n[0]) + 2
        }
        _ => return Err(io::Error::other("a malformed SOCKS reply")),
    };
    s.read_exact(&mut vec![0u8; rest])?;
    Ok(s)
}

/// Connects to `u`; `public`: only to an address of the internet at large, as the
/// name says now (a name may lead to this computer or this home).
fn connect(u: &Url, via: Via, who: &str, public: Option<&dyn Fn(std::net::IpAddr) -> bool>) -> Result<Box<dyn Stream>, String> {
    let at = format!("{}:{}", u.host, u.port);
    let tcp = match via {
        Via::Direct => {
            let addrs: Vec<SocketAddr> = (u.host.as_str(), u.port).to_socket_addrs().map_err(|e| format!("{at}: {UNREACHED} ({e})"))?.collect();
            let mut fine = addrs.iter().filter(|a| public.is_none_or(|is| is(a.ip())));
            fine.find_map(|a| TcpStream::connect_timeout(a, STALL).ok()).ok_or(format!("{at}: {UNREACHED}"))?
        }
        // However the proxy says so: Tor that is not ready yet, a host it did not
        // reach, or no proxy there at all.
        Via::Socks(p) => socks(p, &u.host, u.port, who).map_err(|e| format!("{at}: {UNREACHED} ({e})"))?,
    };
    tcp.set_read_timeout(Some(STALL)).map_err(|e| e.to_string())?;
    tcp.set_write_timeout(Some(STALL)).map_err(|e| e.to_string())?;
    if !u.tls {
        return Ok(Box::new(tcp));
    }
    let name = rustls::pki_types::ServerName::try_from(u.host.clone()).map_err(|e| format!("{at}: {e}"))?;
    let conn = rustls::ClientConnection::new(tls_config()?, name).map_err(|e| format!("{at}: {e}"))?;
    Ok(Box::new(rustls::StreamOwned::new(conn, tcp)))
}

/// A response head.
#[derive(Debug, PartialEq, Eq)]
struct Head {
    status: u16,
    headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

fn read_head(r: &mut impl BufRead) -> Result<Head, String> {
    let mut lines = Vec::new();
    let mut total = 0;
    loop {
        let mut line = String::new();
        let n = r.read_line(&mut line).map_err(|e| e.to_string())?;
        total += n;
        if n == 0 || total > MAX_HEAD {
            return Err("a malformed HTTP response".into());
        }
        let line = line.trim_end().to_string();
        if line.is_empty() {
            break;
        }
        lines.push(line);
    }
    let status = lines.first().and_then(|l| l.split(' ').nth(1)).and_then(|s| s.parse().ok()).ok_or("a malformed HTTP status line")?;
    let headers = lines.iter().skip(1).filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    Ok(Head { status, headers })
}

/// A body sent in chunks (`Transfer-Encoding: chunked`).
struct Chunked<R> {
    r: R,
    left: u64,
    done: bool,
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done {
            return Ok(0);
        }
        if self.left == 0 {
            let mut line = String::new();
            self.r.read_line(&mut line)?;
            if line.trim().is_empty() {
                line.clear();
                self.r.read_line(&mut line)?;
            }
            let size = line.trim().split(';').next().unwrap_or("");
            self.left = u64::from_str_radix(size, 16).map_err(|_| io::Error::other("a malformed chunk"))?;
            if self.left == 0 {
                self.done = true;
                return Ok(0);
            }
        }
        let want = usize::try_from(self.left).unwrap_or(usize::MAX).min(buf.len());
        let n = self.r.read(buf.get_mut(..want).unwrap_or_default())?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n as u64;
        Ok(n)
    }
}

/// Writes the body to `out`, at most `max` bytes.
fn body(r: impl BufRead, head: &Head, out: &mut impl Write, max: u64) -> Result<u64, String> {
    let mut reader: Box<dyn Read> = if head.get("transfer-encoding").is_some_and(|t| t.eq_ignore_ascii_case("chunked")) {
        Box::new(Chunked { r, left: 0, done: false })
    } else if let Some(len) = head.get("content-length").and_then(|l| l.parse::<u64>().ok()) {
        if len > max {
            return Err(format!("larger than the {max} bytes expected"));
        }
        Box::new(r.take(len))
    } else {
        Box::new(r)
    };
    let n = io::copy(&mut (&mut reader).take(max + 1), out).map_err(|e| e.to_string())?;
    if n > max { Err(format!("larger than the {max} bytes expected")) } else { Ok(n) }
}

/// Brings `url` into `file` from byte `from` (what the file already holds),
/// at most `max` bytes in all. A server that ignores the range sends the whole
/// file, and the file starts over.
///
/// # Errors
/// No connection, an HTTP error, too many redirects or too many bytes.
pub fn fetch_into(url: &str, from: u64, via: Via, file: &mut File, max: u64) -> Result<(), String> {
    let mut u = Url::parse(url).ok_or_else(|| format!("{url}: not an http(s) URL"))?;
    for _ in 0..=MAX_REDIRECTS {
        let mut s = connect(&u, via, "update", None)?;
        let range = if from > 0 { format!("Range: bytes={from}-\r\n") } else { String::new() };
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: 333-mod-update\r\nAccept-Encoding: identity\r\nConnection: close\r\n{range}\r\n",
            u.path,
            u.authority()
        );
        s.write_all(req.as_bytes()).map_err(|e| format!("{url}: {e}"))?;
        let mut r = BufReader::new(s);
        let head = read_head(&mut r).map_err(|e| format!("{url}: {e}"))?;
        match head.status {
            301 | 302 | 303 | 307 | 308 => {
                u = head.get("location").and_then(|l| u.join(l)).ok_or_else(|| format!("{url}: a redirect without a usable location"))?;
            }
            206 if from > 0 && head.get("content-range").is_some_and(|c| c.starts_with(&format!("bytes {from}-"))) => {
                file.seek(SeekFrom::Start(from)).map_err(|e| e.to_string())?;
                return body(r, &head, file, max.saturating_sub(from)).map(drop).map_err(|e| format!("{url}: {e}"));
            }
            200 => {
                file.set_len(0).map_err(|e| e.to_string())?;
                file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                return body(r, &head, file, max).map(drop).map_err(|e| format!("{url}: {e}"));
            }
            416 if from >= max => return Ok(()),
            s => return Err(format!("{url}: HTTP {s}")),
        }
    }
    Err(format!("{url}: too many redirects"))
}

/// One question to a server and what goes with it.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    /// What is sent; without it the request only asks.
    pub body: Option<&'a str>,
    /// What kind of thing that is (`application/json` when left out).
    pub kind: Option<&'a str>,
    /// More lines of the head. Those this client writes itself are left out.
    pub headers: &'a [(String, String)],
    /// Who asks: the name in the head and on the proxy.
    pub who: &'a str,
    /// Which addresses a name may lead to when it is resolved here; any when `None`.
    pub to: Option<&'a dyn Fn(std::net::IpAddr) -> bool>,
}

/// The head of a request, up to its empty line.
fn head_of(u: &Url, r: &Request<'_>) -> Result<String, String> {
    let mut out = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
        if r.body.is_some() { "POST" } else { "GET" },
        u.path,
        if u.port == if u.tls { 443 } else { 80 } { u.authority() } else { format!("{}:{}", u.authority(), u.port) },
        r.who
    );
    let own = ["host", "user-agent", "accept-encoding", "connection", "content-length", "transfer-encoding", "content-type", "upgrade", "te", "expect"];
    for (k, v) in r.headers {
        let fine = !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !v.contains(['\r', '\n', '\0']);
        if !fine {
            return Err(format!("{k:?}: not a line of a head"));
        }
        if !own.contains(&k.to_ascii_lowercase().as_str()) {
            out.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    if let Some(b) = r.body {
        let kind = r.kind.unwrap_or("application/json");
        if kind.contains(['\r', '\n', '\0']) {
            return Err("not a kind of thing".into());
        }
        out.push_str(&format!("Content-Type: {kind}\r\nContent-Length: {}\r\n", b.len()));
    }
    out.push_str("\r\n");
    Ok(out)
}

/// Asks `url` and reads the answer whole, at most `max` bytes, whatever its number.
/// A redirect is followed only where `may` says so, and never with the body.
///
/// # Errors
/// No connection, a head that cannot be sent, a redirect that may not be followed,
/// or too many bytes.
pub fn exchange(url: &Url, r: &Request<'_>, via: Via, max: u64, may: &dyn Fn(&Url) -> bool) -> Result<(u16, Vec<u8>), String> {
    let mut u = url.clone();
    let mut r = *r;
    for _ in 0..=MAX_REDIRECTS {
        let mut s = connect(&u, via, r.who, r.to)?;
        let at = u.at();
        let sent = s.write_all(head_of(&u, &r)?.as_bytes()).and_then(|()| s.write_all(r.body.unwrap_or_default().as_bytes()));
        sent.map_err(|e| format!("{at}: {e}"))?;
        let mut from = BufReader::new(s);
        let head = read_head(&mut from).map_err(|e| format!("{at}: {e}"))?;
        if let Some(to) = head.get("location").filter(|_| matches!(head.status, 301 | 302 | 303 | 307 | 308)) {
            u = u.join(to).filter(may).ok_or_else(|| format!("{at}: it leads to {to}, which may not be read"))?;
            (r.body, r.kind) = (None, None);
            continue;
        }
        let mut out = Vec::new();
        body(from, &head, &mut out, max).map_err(|e| format!("{at}: {e}"))?;
        return Ok((head.status, out));
    }
    Err(format!("{}: too many redirects", url.at()))
}

/// Reads `url` whole into memory, at most `max` bytes.
///
/// # Errors
/// As [`fetch_into`].
pub fn read(url: &str, via: Via, max: u64, scratch: &std::path::Path) -> Result<Vec<u8>, String> {
    let mut f = File::options().read(true).write(true).create(true).truncate(true).open(scratch).map_err(|e| e.to_string())?;
    fetch_into(url, 0, via, &mut f, max)?;
    let bytes = std::fs::read(scratch).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(scratch);
    bytes
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn urls_read_with_ports_paths_and_brackets() {
        let u = Url::parse("https://github.com/a/b/download").unwrap();
        assert_eq!((u.tls, u.host.as_str(), u.port, u.path.as_str()), (true, "github.com", 443, "/a/b/download"));
        let v = Url::parse("http://[::1]:8080/x").unwrap();
        assert_eq!((v.host.as_str(), v.port, v.authority()), ("::1", 8080, "[::1]".to_string()));
        assert_eq!(Url::parse("http://10.0.0.1").unwrap().path, "/");
        assert!(Url::parse("ftp://x/y").is_none() && Url::parse("http://a b/").is_none() && Url::parse("http:///x").is_none());
        assert_eq!(u.join("/c").unwrap().path, "/c");
        assert_eq!(u.join("https://objects.example/z?sig=1").unwrap().host, "objects.example");
    }

    #[test]
    fn heads_and_chunked_bodies_read() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nX-A: b\r\n\r\n3\r\nabc\r\n2;ext\r\nde\r\n0\r\n\r\n";
        let mut r = BufReader::new(&raw[..]);
        let head = read_head(&mut r).unwrap();
        assert_eq!((head.status, head.get("x-a")), (200, Some("b")));
        let mut out = Vec::new();
        assert_eq!(body(r, &head, &mut out, 10).unwrap(), 5);
        assert_eq!(out, b"abcde");
        let big = b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\nhello world";
        let mut r = BufReader::new(&big[..]);
        let head = read_head(&mut r).unwrap();
        assert!(body(r, &head, &mut Vec::new(), 10).unwrap_err().contains("larger"));
    }

    /// A host Tor did not reach is one that was not reached, not a download that stopped.
    #[test]
    fn a_proxy_that_reaches_nothing_reads_as_no_connection() {
        let scratch = std::env::temp_dir().join(format!("333-fetch-socks-{}", std::process::id()));
        let answers: [&'static [u8]; 3] = [&[5, 2, 1, 0, 5, 4, 0, 1], &[5, 2], &[5, 255]];
        for answer in answers {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let at = l.local_addr().unwrap();
            let proxy = std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                s.write_all(answer).unwrap();
                s.shutdown(std::net::Shutdown::Write).unwrap();
                let _ = s.read_to_end(&mut Vec::new());
            });
            let e = read("https://github.com/x", Via::Socks(at), 10, &scratch).unwrap_err();
            assert!(e.contains(UNREACHED), "{e}");
            proxy.join().unwrap();
            // Nothing listens there any more.
            assert!(read("https://github.com/x", Via::Socks(at), 10, &scratch).unwrap_err().contains(UNREACHED));
        }
    }

    /// The release's manifest from GitHub, which redirects to its file server
    /// (release-assets.githubusercontent.com), its chain checked by the system's
    /// store; and the control: certificates no store should take are refused.
    /// Over the internet, so only on asking: `cargo test -- --ignored`.
    #[test]
    #[ignore = "reaches github.com and badssl.com"]
    fn release_files_come_over_tls_the_system_checks() {
        let scratch = std::env::temp_dir().join(format!("333-update-tls-{}", std::process::id()));
        let url = "https://github.com/needmoretruth/333/releases/download/v0.33.3/333-manifest.txt";
        let bytes = read(url, Via::Direct, 1 << 20, &scratch).unwrap();
        assert!(bytes.starts_with(b"333-manifest 1\n"), "{}", String::from_utf8_lossy(&bytes));
        for bad in ["https://expired.badssl.com/", "https://self-signed.badssl.com/", "https://untrusted-root.badssl.com/", "https://wrong.host.badssl.com/"] {
            let e = read(bad, Via::Direct, 1 << 20, &scratch).unwrap_err();
            assert!(e.contains("certificate") || e.contains("Certificate"), "{bad}: {e}");
        }
    }
}
