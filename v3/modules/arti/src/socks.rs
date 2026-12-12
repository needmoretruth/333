//! A SOCKS5 port on loopback for the node, served by arti (arti-client has no
//! SOCKS server of its own). Each SOCKS user name gets its own circuits: the node
//! names each peer, so no two peers share a circuit (design 11.2). Names are
//! resolved by Tor, never by this machine; `.onion` addresses are reached as
//! onion services.

use arti_client::{IsolationToken, StreamPrefs, TorClient};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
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

async fn serve_one(client: Arc<TorClient<PreferredRuntime>>, names: Arc<Names>, mut s: TcpStream) -> io::Result<()> {
    let ask = handshake(&mut s).await?;
    let mut prefs = StreamPrefs::new();
    prefs.set_isolation(names.token(ask.user));
    prefs.connect_to_onion_services(arti_client::config::BoolOrAuto::Explicit(true));
    match client.connect_with_prefs((ask.host.as_str(), ask.port), &prefs).await {
        Ok(mut tor) => {
            reply(&mut s, 0).await?;
            tokio::io::copy_bidirectional(&mut s, &mut tor).await.map(drop)
        }
        Err(e) => {
            eprintln!("SOCKS {}:{}: {e}", ask.host, ask.port);
            reply(&mut s, 4).await
        }
    }
}

/// Serves the SOCKS port until the listener fails.
pub(crate) async fn serve(listener: TcpListener, client: Arc<TorClient<PreferredRuntime>>) {
    let names = Arc::new(Names::default());
    while let Ok((s, _)) = listener.accept().await {
        tokio::spawn(serve_one(Arc::clone(&client), Arc::clone(&names), s));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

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
