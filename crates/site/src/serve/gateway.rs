//! `/gateway`: the official node's WebSocket gateway (v2 spec/stable.md 13), at the
//! site's own address so a tab on the333.dev reaches it under the site's certificate.
//!
//! A WebSocket request is handed to the node's gateway as it came, naming the visitor's
//! address in `X-Forwarded-For` (the node answers each address with its own budget, as
//! it would a direct connection), and once both sides agree the two connections are
//! joined byte for byte: the tab seals end to end with the node and nothing here reads
//! it. A plain request is the gateway's own answer, the node behind it. Nothing is
//! written down about either.

use std::sync::Arc;
use std::time::Duration;

use hyper::body::{Body, Bytes};
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::{Request, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

use super::respond::{self, Reply};
use super::state::State;

/// How long the node's gateway may take to answer.
const WITHIN: Duration = Duration::from_secs(5);
/// The most a gateway's answer head may take.
const HEAD_MAX: usize = 8 * 1024;

/// The request headers a WebSocket handshake needs passed on.
const PASSED: [&str; 4] = [
    "sec-websocket-key",
    "sec-websocket-version",
    "sec-websocket-extensions",
    "origin",
];

/// Answer `/gateway`.
pub(crate) async fn answer<B>(state: Arc<State>, request: Request<B>) -> Reply
where
    B: Body + Send + 'static,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let Some(gateway) = state.gateway.clone() else {
        return respond::plain(StatusCode::NOT_FOUND, "no gateway here\n", None);
    };
    let wants = request
        .headers()
        .get(header::UPGRADE)
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"websocket"));
    let head = head(request.headers(), wants);
    let reached = tokio::time::timeout(WITHIN, ask(&gateway, &head)).await;
    let Ok(Some((mut node, status, headers, rest))) = reached else {
        return respond::plain(
            StatusCode::BAD_GATEWAY,
            "the node's gateway did not answer\n",
            None,
        );
    };
    if !wants {
        let mut body = rest;
        let _ = tokio::time::timeout(WITHIN, node.read_to_end(&mut body)).await;
        return respond::with(
            StatusCode::OK,
            "text/plain; charset=utf-8",
            "no-store",
            Bytes::from(body),
        );
    }
    if status != 101 {
        return respond::plain(
            StatusCode::BAD_GATEWAY,
            "the node's gateway refused\n",
            None,
        );
    }
    let mut reply = respond::with(
        StatusCode::SWITCHING_PROTOCOLS,
        "text/plain",
        "no-store",
        Bytes::new(),
    );
    for (name, value) in headers {
        if let (Ok(name), Ok(value)) = (
            header::HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_bytes(&value),
        ) {
            reply.headers_mut().insert(name, value);
        }
    }
    reply.headers_mut().remove(header::CONTENT_TYPE);
    tokio::spawn(async move {
        let Ok(upgraded) = hyper::upgrade::on(request).await else {
            return;
        };
        let mut tab = TokioIo::new(upgraded);
        if !rest.is_empty() && tab.write_all(&rest).await.is_err() {
            return;
        }
        let _ = tokio::io::copy_bidirectional(&mut tab, &mut node).await;
    });
    reply
}

/// The request to the node's gateway: a WebSocket handshake with the visitor's
/// address, or a plain request for the node behind it.
fn head(headers: &HeaderMap, wants: bool) -> String {
    if !wants {
        return "GET / HTTP/1.1\r\nHost: gateway\r\nConnection: close\r\n\r\n".to_owned();
    }
    let mut head =
        "GET / HTTP/1.1\r\nHost: gateway\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
            .to_owned();
    for name in PASSED {
        if let Some(value) = headers.get(name).and_then(|v| v.to_str().ok()) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
    }
    // The visitor as Cloudflare saw it; the tunnel's connector is all the socket shows.
    if let Some(ip) = headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
    {
        head.push_str(&format!("X-Forwarded-For: {ip}\r\n"));
    }
    head.push_str("\r\n");
    head
}

/// The node's gateway's answer: the connection, the status, the headers a
/// handshake answer carries on, and any bytes after the head.
type Answer = (TcpStream, u16, Vec<(String, Vec<u8>)>, Vec<u8>);

async fn ask(gateway: &str, head: &str) -> Option<Answer> {
    let mut node = TcpStream::connect(gateway).await.ok()?;
    node.write_all(head.as_bytes()).await.ok()?;
    let mut buf = Vec::new();
    let end = loop {
        let mut chunk = [0u8; 1024];
        let n = node.read(&mut chunk).await.ok()?;
        if n == 0 || buf.len() > HEAD_MAX {
            return None;
        }
        buf.extend_from_slice(chunk.get(..n)?);
        if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
    };
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut response = httparse::Response::new(&mut headers);
    response.parse(buf.get(..end)?).ok()?;
    let status = response.code?;
    let carried = response
        .headers
        .iter()
        .filter(|h| {
            [
                "upgrade",
                "connection",
                "sec-websocket-accept",
                "sec-websocket-extensions",
            ]
            .iter()
            .any(|n| h.name.eq_ignore_ascii_case(n))
        })
        .map(|h| (h.name.to_ascii_lowercase(), h.value.to_vec()))
        .collect();
    let rest = buf.get(end..)?.to_vec();
    Some((node, status, carried, rest))
}
