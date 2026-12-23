//! The VPN lock's door for the programs beside the node: a SOCKS5 proxy on a
//! loopback port that opens each connection through `crate::egress`, so the
//! update and archive modules, the Tor transports and `333-nano module` reach
//! outside only through the VPN, and while it is off not at all. A name given
//! to it (`socks5h`) is looked up through the VPN as the node's own are.
//!
//! The door of `crate::fallback` is the same proxy with the bare way behind it.
//!
//! It takes the `CONNECT` command alone, with no password or with one it does
//! not check (Tor offers one to keep its circuits apart). It listens on loopback
//! only: what reaches it is this machine's own.

use crate::egress;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// How long a client may take with its request, and a connection to open.
const WITHIN: Duration = Duration::from_secs(30);

/// Where the connections of a proxy go.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Exit {
    /// As everything of the node: through the VPN, or nowhere.
    Kept,
    /// Straight out, while `crate::fallback` has the bare way open.
    Bare,
}

impl Exit {
    async fn resolve(self, name: &str) -> Vec<SocketAddr> {
        if self == Self::Bare { egress::resolve_bare(name).await } else { egress::resolve(name).await }
    }

    async fn connect(self, to: SocketAddr) -> io::Result<TcpStream> {
        if self == Self::Bare { egress::connect_bare(to).await } else { egress::connect(to).await }
    }
}

/// A listener on a free loopback port, and the port.
///
/// # Errors
/// When no loopback port can be had.
pub(crate) fn listen() -> io::Result<(TcpListener, u16)> {
    let l = egress::listen(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
    let port = l.local_addr()?.port();
    Ok((l, port))
}

/// Takes one client's request and carries its connection until either end closes it.
pub(crate) async fn carry(s: TcpStream, exit: Exit) {
    if let Ok(Ok((mut client, mut out))) = tokio::time::timeout(WITHIN, serve(s, exit)).await {
        let _ = tokio::io::copy_bidirectional(&mut client, &mut out).await;
    }
}

/// Starts the proxy on a free loopback port and returns the port.
///
/// # Errors
/// When no loopback port can be had.
pub(crate) fn start() -> io::Result<u16> {
    let (l, port) = listen()?;
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            tokio::spawn(carry(s, Exit::Kept));
        }
    });
    Ok(port)
}

/// A reply with `code` (SOCKS5: 0 succeeded, 1 failed, 2 not allowed, 4 host
/// unreachable, 7 command not supported, 8 address type not supported).
async fn reply(s: &mut TcpStream, code: u8) -> io::Result<()> {
    s.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0]).await
}

fn bad() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}

/// The greeting: no password, or one taken unchecked.
async fn greet(s: &mut TcpStream) -> io::Result<()> {
    let mut head = [0u8; 2];
    s.read_exact(&mut head).await?;
    let [5, n] = head else { return Err(bad()) };
    let mut methods = vec![0u8; usize::from(n)];
    s.read_exact(&mut methods).await?;
    if methods.contains(&0) {
        s.write_all(&[5, 0]).await?;
    } else if methods.contains(&2) {
        s.write_all(&[5, 2]).await?;
        let mut v = [0u8; 2];
        s.read_exact(&mut v).await?;
        let mut user = vec![0u8; usize::from(v[1])];
        s.read_exact(&mut user).await?;
        let mut len = [0u8; 1];
        s.read_exact(&mut len).await?;
        let mut pass = vec![0u8; usize::from(len[0])];
        s.read_exact(&mut pass).await?;
        s.write_all(&[1, 0]).await?;
    } else {
        s.write_all(&[5, 0xff]).await?;
        return Err(bad());
    }
    Ok(())
}

/// The addresses of the target of address type `atyp` (a name resolved the way
/// `exit` goes), or `None` for an address type SOCKS5 does not have.
async fn target(s: &mut TcpStream, atyp: u8, exit: Exit) -> io::Result<Option<Vec<SocketAddr>>> {
    Ok(Some(match atyp {
        1 => {
            let mut b = [0u8; 6];
            s.read_exact(&mut b).await?;
            let [a, b0, c, d, p0, p1] = b;
            vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::new(a, b0, c, d)), u16::from_be_bytes([p0, p1]))]
        }
        4 => {
            let mut b = [0u8; 18];
            s.read_exact(&mut b).await?;
            let (ip, port) = b.split_at(16);
            let ip: [u8; 16] = ip.try_into().map_err(|_| bad())?;
            let port: [u8; 2] = port.try_into().map_err(|_| bad())?;
            vec![SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip)), u16::from_be_bytes(port))]
        }
        3 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len).await?;
            let mut name = vec![0u8; usize::from(len[0]) + 2];
            s.read_exact(&mut name).await?;
            let port = name.split_off(name.len() - 2);
            let host = String::from_utf8(name).map_err(|_| bad())?;
            let port = u16::from_be_bytes(port.try_into().map_err(|_| bad())?);
            exit.resolve(&format!("{host}:{port}")).await
        }
        _ => return Ok(None),
    }))
}

/// Takes one client's request and opens its connection.
async fn serve(mut s: TcpStream, exit: Exit) -> io::Result<(TcpStream, TcpStream)> {
    greet(&mut s).await?;
    let mut req = [0u8; 4];
    s.read_exact(&mut req).await?;
    let [5, cmd, _, atyp] = req else { return Err(bad()) };
    let Some(targets) = target(&mut s, atyp, exit).await? else {
        reply(&mut s, 8).await?;
        return Err(bad());
    };
    if cmd != 1 {
        reply(&mut s, 7).await?;
        return Err(bad());
    }
    if exit == Exit::Kept && egress::now() == egress::Egress::Shut {
        reply(&mut s, 2).await?;
        return Err(io::ErrorKind::NotConnected.into());
    }
    for t in &targets {
        if let Ok(Ok(out)) = tokio::time::timeout(WITHIN, exit.connect(*t)).await {
            reply(&mut s, 0).await?;
            return Ok((s, out));
        }
    }
    reply(&mut s, 4).await?;
    Err(io::ErrorKind::ConnectionRefused.into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::socks::{Via, connect};

    #[test]
    fn a_program_reaches_through_the_proxy() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let port = start().unwrap();
            let target = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let at = target.local_addr().unwrap();
            tokio::spawn(async move {
                let (mut s, _) = target.accept().await.unwrap();
                s.write_all(b"333").await.unwrap();
            });
            let mut s = connect(Via::Socks(SocketAddr::from((Ipv4Addr::LOCALHOST, port))), &at.to_string()).await.unwrap();
            let mut got = [0u8; 3];
            s.read_exact(&mut got).await.unwrap();
            assert_eq!(&got, b"333");
        });
    }
}
