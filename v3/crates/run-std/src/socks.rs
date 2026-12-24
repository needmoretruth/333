//! How the node reaches others: directly, or only through a Tor transport's SOCKS
//! port (design 11.2).
//!
//! Through Tor every connection goes to the SOCKS port with the address as a name
//! (SOCKS5 address type 3), so Tor resolves names and onion addresses and the
//! machine never asks its own resolver. Each connection authenticates with the
//! address it dials as user name: Tor's `IsolateSOCKSAuth` (on by default, and in
//! arti) then gives each peer its own circuit, so one exit or relay cannot link two
//! of this node's peers by their shared circuit. There is no fallback: while the
//! transport is down, every dial fails and the node says so.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// How a dial leaves this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    /// Straight to the address (no transport module installed).
    Direct,
    /// Through this SOCKS5 port of the Tor transport.
    Socks(SocketAddr),
    /// A Tor transport is installed but not ready: nothing leaves.
    Down,
}

/// How long a dial may take; through Tor a new circuit takes seconds.
const DIAL: Duration = Duration::from_secs(10);
const DIAL_TOR: Duration = Duration::from_secs(60);

/// Splits `host:port` (or `[v6]:port`).
fn split(target: &str) -> Option<(&str, u16)> {
    let (host, port) = target.rsplit_once(':')?;
    let host = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    (!host.is_empty() && host.len() <= 255).then_some(())?;
    Some((host, port.parse().ok()?))
}

/// The SOCKS5 CONNECT request for `target`.
fn request(target: &str) -> Option<Vec<u8>> {
    let (host, port) = split(target)?;
    let mut out = vec![5, 1, 0];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            out.push(1);
            out.extend_from_slice(&ip.octets());
        }
        Ok(IpAddr::V6(ip)) => {
            out.push(4);
            out.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            out.push(3);
            out.push(u8::try_from(host.len()).ok()?);
            out.extend_from_slice(host.as_bytes());
        }
    }
    out.extend_from_slice(&port.to_be_bytes());
    Some(out)
}

/// The user name/password sub-negotiation (RFC 1929): the isolation key as user.
fn auth(isolation: &str) -> Vec<u8> {
    let user = isolation.as_bytes().get(..isolation.len().min(255)).unwrap_or_default();
    let mut out = vec![1, u8::try_from(user.len()).unwrap_or(0)];
    out.extend_from_slice(user);
    out.extend_from_slice(&[1, b'x']);
    out
}

async fn handshake(s: &mut TcpStream, target: &str, isolation: &str) -> io::Result<()> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    s.write_all(&[5, 1, 2]).await?;
    let mut two = [0u8; 2];
    s.read_exact(&mut two).await?;
    if two != [5, 2] {
        return Err(bad());
    }
    s.write_all(&auth(isolation)).await?;
    s.read_exact(&mut two).await?;
    if two != [1, 0] {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    s.write_all(&request(target).ok_or_else(bad)?).await?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await?;
    if head.get(..2) != Some(&[5u8, 0][..]) {
        return Err(io::ErrorKind::ConnectionRefused.into());
    }
    let rest = match head.get(3) {
        Some(1) => 4 + 2,
        Some(4) => 16 + 2,
        Some(3) => usize::from(s.read_u8().await?) + 2,
        _ => return Err(bad()),
    };
    let mut skip = vec![0u8; rest];
    s.read_exact(&mut skip).await?;
    Ok(())
}

/// Opens a connection to `target` (`host:port`) the way `via` says.
///
/// # Errors
/// When the transport is down, the address is not one this way can reach, or the
/// connection fails or takes too long.
pub async fn connect(via: Via, target: &str) -> io::Result<TcpStream> {
    connect_apart(via, target, target).await
}

/// [`connect`], through Tor on the circuit of `isolation`: connections given
/// different ones do not share a circuit, though they go to one address.
///
/// # Errors
/// As [`connect`].
pub async fn connect_apart(via: Via, target: &str, isolation: &str) -> io::Result<TcpStream> {
    let timeout = |e| io::Error::new(io::ErrorKind::TimedOut, e);
    match via {
        Via::Down => Err(io::Error::new(io::ErrorKind::NotConnected, "the Tor transport is not ready")),
        Via::Direct => {
            // Names are not looked up directly: that would need a thread pool, and
            // records carry addresses.
            let addr: SocketAddr = target.parse().map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
            tokio::time::timeout(DIAL, crate::egress::connect(addr)).await.map_err(timeout)?
        }
        Via::Socks(proxy) => {
            let go = async {
                let mut s = crate::egress::connect(proxy).await?;
                handshake(&mut s, target, isolation).await?;
                Ok(s)
            };
            tokio::time::timeout(DIAL_TOR, go).await.map_err(timeout)?
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn names_go_to_tor_as_names() {
        assert_eq!(request("abc.onion:3333").unwrap(), [&[5u8, 1, 0, 3, 9][..], b"abc.onion", &[0x0d, 0x05]].concat());
        assert_eq!(request("10.0.0.1:80").unwrap(), [5, 1, 0, 1, 10, 0, 0, 1, 0, 80]);
        assert_eq!(request("[::1]:80").unwrap()[3], 4);
        assert!(request("noport").is_none() && request(":80").is_none());
        assert_eq!(auth("a:1"), [1, 3, b'a', b':', b'1', 1, b'x']);
    }

    /// A SOCKS5 server that checks what the node sends and then echoes.
    async fn fake_tor(l: TcpListener) -> Vec<u8> {
        let (mut s, _) = l.accept().await.unwrap();
        let mut greet = [0u8; 3];
        s.read_exact(&mut greet).await.unwrap();
        assert_eq!(greet, [5, 1, 2], "user name auth only, so Tor isolates each peer");
        s.write_all(&[5, 2]).await.unwrap();
        let mut head = [0u8; 2];
        s.read_exact(&mut head).await.unwrap();
        let mut user = vec![0u8; usize::from(head[1])];
        s.read_exact(&mut user).await.unwrap();
        let mut pass = [0u8; 2];
        s.read_exact(&mut pass).await.unwrap();
        s.write_all(&[1, 0]).await.unwrap();
        let mut req = [0u8; 5];
        s.read_exact(&mut req).await.unwrap();
        let mut name = vec![0u8; usize::from(req[4]) + 2];
        s.read_exact(&mut name).await.unwrap();
        s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
        s.write_all(b"hi").await.unwrap();
        user
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_dial_through_socks_names_the_peer_and_isolates_it() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = l.local_addr().unwrap();
        let server = tokio::spawn(fake_tor(l));
        let mut s = connect(Via::Socks(proxy), "peer.onion:3333").await.unwrap();
        let mut hi = [0u8; 2];
        s.read_exact(&mut hi).await.unwrap();
        assert_eq!(&hi, b"hi");
        assert_eq!(server.await.unwrap(), b"peer.onion:3333");
        assert_eq!(connect(Via::Down, "10.0.0.1:1").await.unwrap_err().kind(), io::ErrorKind::NotConnected);
        assert!(connect(Via::Direct, "name.example:1").await.is_err(), "no direct name lookups");
    }
}
