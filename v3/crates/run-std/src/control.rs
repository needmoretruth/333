//! The local API, version 1: a Unix socket in the node's home, or on Windows a
//! named pipe named after the home (`n333_modkit::os::control_path`).
//!
//! A client connects, writes one request line and reads the answer until the node
//! closes the connection. Requests: `status`, `invite`, `servers`, `nodes`, `tags`, `stop`.
//! Answers are lines of
//! `key value` (see `spec/stable.md`, section 8), so that any program can drive
//! a node without linking this code. Only the user who owns the home can reach the
//! socket: it lives in the home directory, which `begin` and `join` make private.
//! The pipe takes local clients only and is made as the first of its name, so a
//! program that made the name first cannot stand in for the node.

use crate::node::Input;
use std::future::Future;
use std::path::Path;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

/// The version line every answer starts with.
pub const API_VERSION: &str = "api 1";

/// The server's side of one local connection.
#[cfg(unix)]
pub type Served = tokio::net::UnixStream;
/// The server's side of one local connection.
#[cfg(windows)]
pub type Served = tokio::net::windows::named_pipe::NamedPipeServer;

/// The client's side of one local connection.
#[cfg(unix)]
pub type Client = tokio::net::UnixStream;
/// The client's side of one local connection.
#[cfg(windows)]
pub type Client = tokio::net::windows::named_pipe::NamedPipeClient;

/// Listens on `path` and hands each request to the node's loop.
///
/// # Errors
/// When the socket cannot be made.
pub(crate) fn serve(path: &Path, to_node: UnboundedSender<Input>) -> std::io::Result<()> {
    each(path, move |s| answer(s, to_node.clone()))
}

/// Listens on the socket `path` and runs `take` on each connection (a module
/// with a local API of its own listens the same way, spec/messages.md).
///
/// # Errors
/// When the socket cannot be made.
#[cfg(unix)]
pub fn each<F: Future<Output = ()> + Send + 'static>(path: &Path, take: impl Fn(Served) -> F + Send + 'static) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path);
    let listener = tokio::net::UnixListener::bind(path)?;
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(take(stream));
        }
    });
    Ok(())
}

/// Listens on the pipe `path` and runs `take` on each connection, while the next
/// instance waits for the next client.
///
/// # Errors
/// When the pipe cannot be made (another node of this home has it).
#[cfg(windows)]
pub fn each<F: Future<Output = ()> + Send + 'static>(path: &Path, take: impl Fn(Served) -> F + Send + 'static) -> std::io::Result<()> {
    use tokio::net::windows::named_pipe::ServerOptions;
    let mut server = ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).create(path)?;
    let path = path.to_path_buf();
    tokio::spawn(async move {
        loop {
            if server.connect().await.is_err() {
                return;
            }
            let Ok(next) = ServerOptions::new().reject_remote_clients(true).create(&path) else { return };
            tokio::spawn(take(std::mem::replace(&mut server, next)));
        }
    });
    Ok(())
}

async fn answer<S: AsyncRead + AsyncWrite + Unpin>(stream: S, to_node: UnboundedSender<Input>) {
    let (r, mut w) = tokio::io::split(stream);
    let mut line = String::new();
    let mut rest = BufReader::new(r);
    if rest.read_line(&mut line).await.is_err() {
        return;
    }
    // A connection for the module `mail`: it stays open and carries frames.
    if let Some(id) = line.trim().strip_prefix("carry ").map(crate::carry::whom) {
        let lent = match id {
            Some((id, record)) => {
                let (tx, rx) = oneshot::channel();
                let _ = to_node.send(Input::Carry(id, record, tx));
                rx.await.ok().flatten()
            }
            None => None,
        };
        return crate::carry::serve(rest.into_inner().unsplit(w), lent).await;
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
    let mut s = connect(path).await?;
    s.write_all(format!("{what}\n").as_bytes()).await.ok()?;
    let mut out = String::new();
    tokio::io::AsyncReadExt::read_to_string(&mut s, &mut out).await.ok()?;
    out.strip_prefix(API_VERSION).map(|r| r.trim_start_matches('\n').to_string())
}

/// Opens a connection to the local API at `path`; `None` when nothing listens there.
#[cfg(unix)]
pub async fn connect(path: &Path) -> Option<Client> {
    tokio::net::UnixStream::connect(path).await.ok()
}

/// A pipe client; a pipe whose instances are all busy is tried again shortly.
#[cfg(windows)]
pub async fn connect(path: &Path) -> Option<Client> {
    /// `ERROR_PIPE_BUSY`.
    const BUSY: i32 = 231;
    for _ in 0..20 {
        match tokio::net::windows::named_pipe::ClientOptions::new().open(path) {
            Ok(c) => return Some(c),
            Err(e) if e.raw_os_error() == Some(BUSY) => tokio::time::sleep(std::time::Duration::from_millis(50)).await,
            Err(_) => return None,
        }
    }
    None
}
