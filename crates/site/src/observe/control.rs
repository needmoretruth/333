//! Asking the running v2 node over its local API (`v2/spec/stable.md` 10).
//!
//! One request line in, then the node writes `api 1` and its answer, one
//! `key value` line each, and closes. Asking this way means the observer never
//! opens the node's seed and never reads anything the node would not say to its
//! owner.

use std::path::Path;
#[cfg(unix)]
use std::time::Duration;

/// The socket's name inside the node's home.
#[cfg(unix)]
const SOCKET_FILE: &str = "control.sock";

/// The version line every answer starts with.
#[cfg(unix)]
const VERSION: &str = "api 1";

/// How long the node may take to answer. A node that is up answers in milliseconds;
/// `nodes` reads every watched document, a few thousand at most.
#[cfg(unix)]
const PATIENCE: Duration = Duration::from_secs(10);

/// The most of an answer that is read: `nodes` is about 900 bytes a node with its
/// holders, so 3,000 watched nodes stay under 4 MiB.
#[cfg(unix)]
const LONGEST: u64 = 8 << 20;

/// The answer to `request` from the node at `home`, without its version line;
/// `None` when no node answers there or the answer is not version 1.
#[cfg(unix)]
pub(crate) fn ask(home: &Path, request: &str) -> Option<String> {
    use std::io::{Read as _, Write as _};
    use std::os::unix::net::UnixStream;

    let mut stream = UnixStream::connect(home.join(SOCKET_FILE)).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    stream.set_write_timeout(Some(PATIENCE)).ok()?;
    stream.write_all(format!("{request}\n").as_bytes()).ok()?;
    let mut said = String::new();
    stream.take(LONGEST).read_to_string(&mut said).ok()?;
    let rest = said.strip_prefix(VERSION)?;
    Some(rest.trim_start_matches('\n').to_owned())
}

/// Nothing can be asked on this system: a node has no Unix socket here.
#[cfg(not(unix))]
pub(crate) fn ask(_home: &Path, _request: &str) -> Option<String> {
    None
}
