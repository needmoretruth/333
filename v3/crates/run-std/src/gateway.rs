//! A node's WebSocket gateway (spec/stable.md 13): browser tabs reach the
//! network through it, as a page can open WebSockets but no TCP connection.
//!
//! Each WebSocket carries, in binary messages, exactly the bytes a TCP
//! connection to this node would: the gateway opens one to the node's own
//! listener and copies both ways, so the tab seals end to end with the node
//! and the gateway reads nothing. A plain request (no upgrade) is answered with
//! the node behind it and its network ([`answer`]), so a page needs only the
//! gateway's address. The node judges each connection by the address it came from
//! ([`crate::serving::source_of`]): [`real`] gives it the tab's, not the
//! gateway's own. Behind a proxy on this machine or its private network (the
//! one that holds the certificate a page needs for `wss://`), that address is
//! the one the proxy names in `Cf-Connecting-Ip` or last in `X-Forwarded-For`;
//! from anywhere else those headers are ignored.

use futures_util::{SinkExt, StreamExt};
use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

/// WebSockets open at once; more wait to be accepted.
pub const MOST: usize = 256;

/// The largest message a tab may send: a sealed chunk of the largest frame is
/// far smaller.
const MESSAGE_MAX: usize = 1 << 20;

/// The most a request's head may take, and how long.
const HEAD_MAX: usize = 8 * 1024;
const HEAD_TIME: Duration = Duration::from_secs(10);

/// The node's listener's address, as each relay connection seen from it, to
/// the address the tab came from.
static REAL: Mutex<BTreeMap<SocketAddr, SocketAddr>> = Mutex::new(BTreeMap::new());

/// The address a connection the listener accepted from `peer` came from: the
/// tab's, when `peer` is one of this gateway's relays.
pub(crate) fn real(peer: SocketAddr) -> SocketAddr {
    REAL.lock().unwrap_or_else(PoisonError::into_inner).get(&peer).copied().unwrap_or(peer)
}

/// What a plain request is told, one fact a line: the node behind the gateway
/// (`identity@ip:port`), the network's epoch length in seconds (`net 19980`)
/// and its genesis (`genesis 333…`), while the node knows it.
#[must_use]
pub fn answer(node: &str, net: u32, genesis: Option<n333_wire::Identity>) -> String {
    let genesis = genesis.map(|g| format!("\ngenesis {}", g.text())).unwrap_or_default();
    format!("{node}\nnet {net}{genesis}")
}

/// Whether a proxy at `ip` may name the address it is forwarding: one on this
/// machine or its private network.
fn trusted(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_loopback() || v.is_private(),
        IpAddr::V6(v) => v
            .to_ipv4_mapped()
            .map_or_else(|| v.is_loopback() || v.segments().first().is_some_and(|s| s & 0xfe00 == 0xfc00), |v4| v4.is_loopback() || v4.is_private()),
    }
}

/// The address a request from `peer` with `header` (a header's value by name)
/// stands for.
fn forwarded(peer: SocketAddr, header: impl Fn(&str) -> Option<String>) -> SocketAddr {
    if !trusted(peer.ip()) {
        return peer;
    }
    let named = header("cf-connecting-ip").or_else(|| header("x-forwarded-for").and_then(|v| v.rsplit(',').next().map(str::to_string)));
    named.and_then(|v| v.trim().parse::<IpAddr>().ok()).map_or(peer, |ip| SocketAddr::new(ip, 0))
}

/// Starts the gateway on `local`, in front of the node listening on `node`
/// (the address it binds; an unspecified one is reached on loopback), which
/// says [`answer`]. Returns the address it listens on.
///
/// # Errors
/// When `local` cannot be bound.
pub async fn start(local: SocketAddr, node: SocketAddr, answer: String) -> io::Result<SocketAddr> {
    let listener = crate::egress::listen(local)?;
    let bound = listener.local_addr()?;
    let node = if node.ip().is_unspecified() {
        SocketAddr::new(if node.is_ipv4() { IpAddr::from([127, 0, 0, 1]) } else { IpAddr::from([0, 0, 0, 0, 0, 0, 0, 1]) }, node.port())
    } else {
        node
    };
    let answer: Arc<str> = answer.into();
    let open = Arc::new(Semaphore::new(MOST));
    tokio::spawn(async move {
        loop {
            let Ok(permit) = open.clone().acquire_owned().await else { return };
            let Ok((stream, peer)) = listener.accept().await else { continue };
            let answer = answer.clone();
            tokio::spawn(async move {
                serve(stream, peer, node, &answer).await;
                drop(permit);
            });
        }
    });
    Ok(bound)
}

/// The request's head, peeked: left in the socket for the WebSocket handshake.
async fn head(stream: &TcpStream) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; HEAD_MAX];
    let peek = async {
        loop {
            let n = stream.peek(&mut buf).await.ok()?;
            let seen = buf.get(..n)?;
            if seen.windows(4).any(|w| w == b"\r\n\r\n") {
                return Some(seen.to_vec());
            }
            if n == 0 || n == HEAD_MAX {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(HEAD_TIME, peek).await.ok()?
}

/// Whether the head asks for a WebSocket.
fn upgrade(head: &[u8]) -> bool {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    req.parse(head).is_ok() && req.headers.iter().any(|h| h.name.eq_ignore_ascii_case("upgrade") && h.value.eq_ignore_ascii_case(b"websocket"))
}

async fn serve(mut stream: TcpStream, peer: SocketAddr, node: SocketAddr, answer: &str) {
    let Some(head) = head(&stream).await else { return };
    if !upgrade(&head) {
        // The request is read whole (it was peeked) and answered with the node.
        let mut sink = vec![0u8; head.len()];
        let _ = stream.read_exact(&mut sink).await;
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}\n",
            answer.len() + 1
        );
        let _ = stream.write_all(reply.as_bytes()).await;
        return;
    }
    let source = Arc::new(Mutex::new(peer));
    let seen = source.clone();
    let callback = move |req: &Request, res: Response| {
        let header = |name: &str| req.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = forwarded(peer, header);
        Ok(res)
    };
    let config = WebSocketConfig::default().max_message_size(Some(MESSAGE_MAX)).max_frame_size(Some(MESSAGE_MAX));
    let Ok(Ok(ws)) = tokio::time::timeout(HEAD_TIME, tokio_tungstenite::accept_hdr_async_with_config(stream, callback, Some(config))).await else { return };
    // Bound before it connects, so the node finds the tab's address however
    // soon it looks.
    let Ok(socket) = crate::egress::tcp_from(SocketAddr::new(node.ip(), 0)) else { return };
    let Ok(relay) = socket.local_addr() else { return };
    let tab = *source.lock().unwrap_or_else(PoisonError::into_inner);
    REAL.lock().unwrap_or_else(PoisonError::into_inner).insert(relay, tab);
    if let Ok(tcp) = socket.connect(node).await {
        let _ = tcp.set_nodelay(true);
        relay_both(ws, tcp).await;
    }
    REAL.lock().unwrap_or_else(PoisonError::into_inner).remove(&relay);
}

/// Copies the WebSocket's binary messages to the node and the node's bytes
/// back, until either side ends.
async fn relay_both(ws: tokio_tungstenite::WebSocketStream<TcpStream>, tcp: TcpStream) {
    let (mut ws_out, mut ws_in) = ws.split();
    let (mut tcp_in, mut tcp_out) = tcp.into_split();
    let up = async {
        while let Some(Ok(m)) = ws_in.next().await {
            match m {
                Message::Binary(b) => {
                    if tcp_out.write_all(&b).await.is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
        let _ = tcp_out.shutdown().await;
    };
    let down = async {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match tcp_in.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let Some(bytes) = buf.get(..n) else { break };
                    if ws_out.send(Message::binary(bytes.to_vec())).await.is_err() {
                        break;
                    }
                }
            }
        }
        let _ = ws_out.close().await;
    };
    tokio::select! {
        () = up => {}
        () = down => {}
    }
}

#[cfg(test)]
#[path = "gateway_tests.rs"]
mod tests;
