//! The local API, version 1: a Unix socket in the node's home.
//!
//! A client connects, writes one request line and reads the answer until the node
//! closes the connection. Requests: `status`, `invite`, `stop`. Answers are lines of
//! `key value` (see `docs/local-api.md` in the spec), so that any program can drive
//! a node without linking this code. Only the user who owns the home can reach the
//! socket: it lives in the home directory, which `begin` and `join` make private.

use crate::node::Input;
use std::path::Path;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

/// The version line every answer starts with.
pub const API_VERSION: &str = "api 1";

/// Listens on `path` and hands each request to the node's loop.
///
/// # Errors
/// When the socket cannot be made.
pub(crate) fn serve(path: &Path, to_node: UnboundedSender<Input>) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(answer(stream, to_node.clone()));
        }
    });
    Ok(())
}

async fn answer(stream: UnixStream, to_node: UnboundedSender<Input>) {
    let (r, mut w) = stream.into_split();
    let mut line = String::new();
    if BufReader::new(r).read_line(&mut line).await.is_err() {
        return;
    }
    let (tx, rx) = oneshot::channel();
    if to_node.send(Input::Control(line.trim().to_string(), tx)).is_err() {
        return;
    }
    if let Ok(reply) = rx.await {
        let _ = w.write_all(format!("{API_VERSION}\n{reply}").as_bytes()).await;
    }
    let _ = w.shutdown().await;
}

/// Sends one request to the node whose socket is at `path`; the answer without its
/// version line, or `None` when no node answers there.
pub async fn request(path: &Path, what: &str) -> Option<String> {
    let mut s = UnixStream::connect(path).await.ok()?;
    s.write_all(format!("{what}\n").as_bytes()).await.ok()?;
    let mut out = String::new();
    tokio::io::AsyncReadExt::read_to_string(&mut s, &mut out).await.ok()?;
    out.strip_prefix(API_VERSION).map(|r| r.trim_start_matches('\n').to_string())
}
