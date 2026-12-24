//! A SOCKS5 port on loopback for the node, served by arti (arti-client has no
//! SOCKS server of its own). Each SOCKS user name gets its own circuits: the node
//! names each peer, so no two peers share a circuit (design 11.2). Names are
//! resolved by Tor, never by this machine; `.onion` addresses are reached as
//! onion services.

use arti_client::{IsolationToken, StreamPrefs, TorClient};
use n333_modkit::circuits::{self, Circuit};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tor_linkspec::HasAddrs;
use tor_proto::client::stream::{ClientStreamCtrl, DataStream};
use tor_rtcompat::PreferredRuntime;

/// The most user names remembered; beyond it the memory starts over (later
/// connections of an old name then get new circuits, never shared ones).
const MAX_NAMES: usize = 4096;

/// The isolation token of each SOCKS user name.
#[derive(Default)]
struct Names(Mutex<HashMap<Vec<u8>, IsolationToken>>);

impl Names {
    fn token(&self, name: Option<Vec<u8>>) -> IsolationToken {
        let Some(name) = name else { return IsolationToken::new() };
        let Ok(mut map) = self.0.lock() else { return IsolationToken::new() };
        if map.len() >= MAX_NAMES {
            map.clear();
        }
        *map.entry(name).or_insert_with(IsolationToken::new)
    }
}

/// What a client asked for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    pub user: Option<Vec<u8>>,
    pub host: String,
    pub port: u16,
}

/// Reads a SOCKS5 greeting, the user name if offered, and a CONNECT.
///
/// # Errors
/// Anything but SOCKS5 CONNECT; the client was told why where SOCKS can say it.
pub(crate) async fn handshake<S: AsyncRead + AsyncWrite + Unpin>(s: &mut S) -> io::Result<Ask> {
    let mut two = [0u8; 2];
    s.read_exact(&mut two).await?;
    if two[0] != 5 {
        return Err(io::Error::other("not SOCKS5"));
    }
    let mut methods = vec![0u8; usize::from(two[1])];
    s.read_exact(&mut methods).await?;
    let user = if methods.contains(&2) {
        s.write_all(&[5, 2]).await?;
        s.read_exact(&mut two).await?;
        let mut name = vec![0u8; usize::from(two[1])];
        s.read_exact(&mut name).await?;
        let mut len = [0u8; 1];
        s.read_exact(&mut len).await?;
        s.read_exact(&mut vec![0u8; usize::from(len[0])]).await?;
        s.write_all(&[1, 0]).await?;
        Some(name)
    } else if methods.contains(&0) {
        s.write_all(&[5, 0]).await?;
        None
    } else {
        s.write_all(&[5, 0xFF]).await?;
        return Err(io::Error::other("no SOCKS method in common"));
    };
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await?;
    if head[1] != 1 {
        reply(s, 7).await?;
        return Err(io::Error::other("only CONNECT"));
    }
    let Some(host) = address(s, head[3]).await? else {
        reply(s, 8).await?;
        return Err(io::Error::other("an unknown address type"));
    };
    let mut port = [0u8; 2];
    s.read_exact(&mut port).await?;
    Ok(Ask { user, host, port: u16::from_be_bytes(port) })
}

/// The address of a request with address type `atyp`; `None` for an unknown type.
async fn address<S: AsyncRead + Unpin>(s: &mut S, atyp: u8) -> io::Result<Option<String>> {
    Ok(Some(match atyp {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len).await?;
            let mut name = vec![0u8; usize::from(len[0])];
            s.read_exact(&mut name).await?;
            String::from_utf8(name).map_err(|_| io::Error::other("a host name that is not text"))?
        }
        _ => return Ok(None),
    }))
}

/// A SOCKS5 reply with code `rep` and an empty bound address.
async fn reply<S: AsyncWrite + Unpin>(s: &mut S, rep: u8) -> io::Result<()> {
    s.write_all(&[5, rep, 0, 1, 0, 0, 0, 0, 0, 0]).await
}

/// How many ways of connections that are over are told of.
const PAST: usize = 24;

/// The ways of the connections.
#[derive(Default)]
struct Seen {
    /// How many there were.
    count: u64,
    /// Those there are, by the order they came in.
    open: BTreeMap<u64, Circuit>,
    /// Those the last ones took, the newest first: a node connects for seconds at a time.
    past: VecDeque<Circuit>,
}

/// Which Tor servers each connection goes through, and the word to leave them.
struct Ways {
    names: Names,
    seen: Mutex<Seen>,
    /// How often new circuits were asked for: a connection made before the last time
    /// ends, and the node makes it again.
    asked: watch::Sender<u64>,
}

impl Ways {
    fn new() -> Self {
        Self { names: Names::default(), seen: Mutex::default(), asked: watch::Sender::new(0) }
    }

    fn put(&self, c: Circuit) -> u64 {
        let mut s = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        s.count += 1;
        let at = s.count;
        s.open.insert(at, c);
        at
    }

    /// The connection `at` is over; `left` when its circuit was given up with it.
    fn take(&self, at: u64, left: bool) {
        let mut s = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(c) = s.open.remove(&at).filter(|_| !left) else { return };
        let c = Circuit { open: false, ..c };
        s.past.retain(|p| *p != c);
        s.past.push_front(c);
        s.past.truncate(PAST);
    }

    /// Those there are, then the ways of the last ones that none of these takes.
    fn now(&self) -> Vec<Circuit> {
        let s = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let past = s.past.iter().filter(|p| s.open.values().all(|c| (c.onion, &c.hops) != (p.onion, &p.hops)));
        s.open.values().chain(past).cloned().collect()
    }

    /// Every connection leaves its circuit, and no name gets one it had back.
    fn renew(&self) {
        if let Ok(mut names) = self.names.0.lock() {
            names.clear();
        }
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).past.clear();
        self.asked.send_modify(|n| *n += 1);
    }

    /// Keeps the file of the circuits as they are, and hears who asks for new ones.
    async fn tell(self: Arc<Self>, dir: PathBuf) {
        let mut said = None;
        loop {
            if std::fs::remove_file(dir.join(circuits::RENEW)).is_ok() {
                self.renew();
            }
            let now = self.now();
            if said.as_ref() != Some(&now) && circuits::write(&dir, &now).is_ok() {
                said = Some(now);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}

/// The Tor servers `s` goes through. The far half of the way to an onion service is
/// chosen by the service, and not known here.
fn way_of(s: &DataStream, onion: bool) -> Option<Circuit> {
    let tunnel = s.client_stream_ctrl()?.tunnel()?;
    let path = tunnel.all_paths().into_iter().next()?;
    let hops: Vec<String> = path.iter().filter_map(|h| h.as_chan_target()?.addrs().next().map(|a| a.ip().to_string())).collect();
    (!hops.is_empty()).then_some(Circuit { onion, hops, open: true })
}

async fn serve_one(client: Arc<TorClient<PreferredRuntime>>, ways: Arc<Ways>, mut s: TcpStream) -> io::Result<()> {
    let ask = handshake(&mut s).await?;
    let mut asked = ways.asked.subscribe();
    let mut prefs = StreamPrefs::new();
    prefs.set_isolation(ways.names.token(ask.user));
    prefs.connect_to_onion_services(arti_client::config::BoolOrAuto::Explicit(true));
    match client.connect_with_prefs((ask.host.as_str(), ask.port), &prefs).await {
        Ok(mut tor) => {
            reply(&mut s, 0).await?;
            let at = way_of(&tor, ask.host.ends_with(".onion")).map(|c| ways.put(c));
            let (done, left) = tokio::select! {
                done = tokio::io::copy_bidirectional(&mut s, &mut tor) => (done.map(drop), false),
                _ = asked.changed() => (Ok(()), true),
            };
            if let Some(at) = at {
                ways.take(at, left);
            }
            done
        }
        Err(e) => {
            n333_modkit::errln!("SOCKS {}:{}: {e}", ask.host, ask.port);
            reply(&mut s, 4).await
        }
    }
}

/// Serves the SOCKS port until the listener fails, and tells of its circuits in `dir`.
pub(crate) async fn serve(listener: TcpListener, client: Arc<TorClient<PreferredRuntime>>, dir: PathBuf) {
    let ways = Arc::new(Ways::new());
    forget(&dir);
    tokio::spawn(Arc::clone(&ways).tell(dir));
    while let Ok((s, _)) = listener.accept().await {
        tokio::spawn(serve_one(Arc::clone(&client), Arc::clone(&ways), s));
    }
}

/// Takes away what an earlier run left in `dir`: its circuits are gone, and nobody
/// asks this run for new ones yet.
pub(crate) fn forget(dir: &Path) {
    for f in [circuits::FILE, circuits::RENEW] {
        let _ = std::fs::remove_file(dir.join(f));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn circuits_are_told_and_left_when_asked() {
        let dir = std::env::temp_dir().join(format!("n333-arti-ways-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ways = Arc::new(Ways::new());
        let one = Circuit { onion: true, hops: vec!["192.0.2.1".into(), "192.0.2.2".into()], open: true };
        let at = ways.put(one.clone());
        let (before, mut asked) = (ways.names.token(Some(b"x".to_vec())), ways.asked.subscribe());
        circuits::renew(&dir).unwrap();
        let telling = tokio::spawn(Arc::clone(&ways).tell(dir.clone()));
        tokio::time::timeout(Duration::from_secs(5), asked.changed()).await.unwrap().unwrap();
        assert_ne!(ways.names.token(Some(b"x".to_vec())), before, "an old name gets new circuits");
        assert_eq!((circuits::read(&dir), dir.join(circuits::RENEW).exists()), (vec![one], false));
        ways.take(at, true);
        tokio::time::sleep(Duration::from_millis(1300)).await;
        assert_eq!(circuits::read(&dir), []);
        telling.abort();
        forget(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A node connects for seconds at a time: a page of its circuits would be empty.
    #[test]
    fn the_last_ways_are_told_of_until_they_are_left() {
        let ways = Ways::new();
        let way = |n: usize, open| Circuit { onion: false, hops: vec![format!("192.0.2.{n}")], open };
        for n in 0..PAST + 6 {
            let at = ways.put(way(n, true));
            ways.take(at, false);
        }
        assert_eq!((ways.now().len(), ways.now().first().cloned()), (PAST, Some(way(PAST + 5, false))), "the newest first, and no more than that");
        let at = ways.put(way(PAST + 5, true));
        assert_eq!((ways.now().len(), ways.now().first().cloned()), (PAST, Some(way(PAST + 5, true))), "a way that is open is not told of twice");
        ways.take(at, false);
        assert_eq!(ways.now().len(), PAST);
        ways.renew();
        assert_eq!(ways.now(), []);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_named_connect_to_an_onion_reads_whole() {
        let (mut a, mut b) = tokio::io::duplex(1024);
        let client = tokio::spawn(async move {
            a.write_all(&[5, 1, 2]).await.unwrap();
            let mut r = [0u8; 2];
            a.read_exact(&mut r).await.unwrap();
            assert_eq!(r, [5, 2]);
            a.write_all(&[1, 4, b'p', b'e', b'e', b'r', 1, b'x']).await.unwrap();
            a.read_exact(&mut r).await.unwrap();
            let host = b"abc.onion";
            let mut req = vec![5, 1, 0, 3, 9];
            req.extend_from_slice(host);
            req.extend_from_slice(&3333u16.to_be_bytes());
            a.write_all(&req).await.unwrap();
        });
        let ask = handshake(&mut b).await.unwrap();
        client.await.unwrap();
        assert_eq!(ask, Ask { user: Some(b"peer".to_vec()), host: "abc.onion".into(), port: 3333 });
        let names = Names::default();
        let (one, two) = (names.token(Some(b"x".to_vec())), names.token(Some(b"x".to_vec())));
        assert_eq!(one, two, "one name, one circuit group");
        assert_ne!(names.token(Some(b"y".to_vec())), one);
        assert_ne!(names.token(None), names.token(None), "no name: never shared");
    }
}
