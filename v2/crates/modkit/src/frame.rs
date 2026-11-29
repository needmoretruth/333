//! The module socket, version 1 (`spec/modules.md`, section 2).
//!
//! Each frame is `length (4 bytes BE, counts what follows) || kind (2 bytes BE) ||
//! body`, the same header as the network's frames, so an implementation in any
//! language reuses its reader. The body is UTF-8 text: lines of `key value` (or a
//! bare `key`), each ended by a line feed. Text rather than a binary format because
//! a module may be written in any language by anyone, and a person reading a
//! captured exchange should understand it. Unknown kinds and unknown keys are
//! skipped, never refused, so either side can grow within version 1.

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// FROZEN: the most a frame's length field may say (kind and body).
pub const MAX_FRAME: usize = 65_536;

/// FROZEN: kind 1, module to node, first: who the module is and what it offers.
pub const HELLO: u16 = 1;
/// FROZEN: kind 2, node to module, the answer to Hello: the module's settings.
pub const SETUP: u16 = 2;
/// FROZEN: kind 3, module to node: the module's state, whole, each time it changes
/// and when asked.
pub const STATE: u16 = 3;
/// FROZEN: kind 4, node to module: send your state now.
pub const ASK: u16 = 4;
/// FROZEN: kind 5, node to module: stop now.
pub const STOP: u16 = 5;

/// FROZEN: the protocol version a Hello names (`protocol 1`).
pub const PROTOCOL: &str = "1";

/// One frame: its kind and its lines in order (a key may repeat).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    /// The kind number.
    pub kind: u16,
    /// The `key value` lines.
    pub lines: Vec<(String, String)>,
}

/// Whether `key` is a valid key: 1 to 32 of `a-z`, `0-9`, `-` and `.`.
#[must_use]
pub fn valid_key(key: &str) -> bool {
    (1..=32).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
}

impl Message {
    /// An empty frame of `kind`.
    #[must_use]
    pub const fn new(kind: u16) -> Self {
        Self { kind, lines: Vec::new() }
    }

    /// Adds a line. A line break inside `value` would end the line early, so each
    /// becomes a space.
    #[must_use]
    pub fn with(mut self, key: &str, value: &str) -> Self {
        self.push(key, value);
        self
    }

    /// Adds a line in place (see [`Message::with`]).
    pub fn push(&mut self, key: &str, value: &str) {
        self.lines.push((key.to_string(), value.replace(['\n', '\r'], " ")));
    }

    /// The first value of `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Every value of `key`, in order.
    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.lines.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// The body text.
    #[must_use]
    pub fn body(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.lines {
            out.push_str(k);
            if !v.is_empty() {
                out.push(' ');
                out.push_str(v);
            }
            out.push('\n');
        }
        out
    }

    /// The whole frame. A frame over [`MAX_FRAME`] is cut at its last whole line
    /// that fits (only a module that floods its state could make one).
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut body = self.body();
        while body.len() + 2 > MAX_FRAME {
            let end = body.trim_end_matches('\n').rfind('\n').map_or(0, |i| i + 1);
            body.truncate(end);
        }
        let len = u32::try_from(body.len() + 2).unwrap_or(0);
        let mut out = Vec::with_capacity(body.len() + 6);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&self.kind.to_be_bytes());
        out.extend_from_slice(body.as_bytes());
        out
    }

    /// Reads a frame's kind and body (what follows the length). `None` when the
    /// body is not UTF-8 or a key is invalid: the sender is broken.
    #[must_use]
    pub fn from_parts(kind: u16, body: &[u8]) -> Option<Self> {
        let text = core::str::from_utf8(body).ok()?;
        let mut lines = Vec::new();
        for line in text.split_terminator('\n') {
            let (k, v) = line.split_once(' ').unwrap_or((line, ""));
            if !valid_key(k) || v.contains('\r') {
                return None;
            }
            lines.push((k.to_string(), v.to_string()));
        }
        Some(Self { kind, lines })
    }
}

/// Reads one frame; `Ok(None)` when the other side closed between frames.
///
/// # Errors
/// On a read error, a cut frame, a length over [`MAX_FRAME`] or a malformed body.
pub async fn read<R: AsyncRead + Unpin>(r: &mut R) -> std::io::Result<Option<Message>> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let n = usize::try_from(u32::from_be_bytes(len)).unwrap_or(usize::MAX);
    if !(2..=MAX_FRAME).contains(&n) {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).await?;
    let (kind, body) = buf.split_at(2);
    let kind = u16::from_be_bytes([kind.first().copied().unwrap_or(0), kind.get(1).copied().unwrap_or(0)]);
    Message::from_parts(kind, body).map(Some).ok_or_else(|| std::io::ErrorKind::InvalidData.into())
}

/// Writes one frame.
///
/// # Errors
/// On a write error.
pub async fn write<W: AsyncWrite + Unpin>(w: &mut W, m: &Message) -> std::io::Result<()> {
    w.write_all(&m.to_bytes()).await?;
    w.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_reads_back_and_skips_nothing() {
        let m = Message::new(STATE).with("ready", "1").with("note", "line\nbreak").with("bare", "");
        let bytes = m.to_bytes();
        assert_eq!(&bytes[4..6], &[0, 3]);
        assert_eq!(std::str::from_utf8(&bytes[6..]).unwrap(), "ready 1\nnote line break\nbare\n");
        let back = Message::from_parts(STATE, &bytes[6..]).unwrap();
        assert_eq!(back.get("note"), Some("line break"));
        assert_eq!(back.get("bare"), Some(""));
        assert!(Message::from_parts(1, b"Bad key\n").is_none());
        assert!(Message::from_parts(1, b"k v\r\n").is_none());
    }

    #[test]
    fn a_huge_state_is_cut_at_a_whole_line() {
        let mut m = Message::new(STATE);
        for i in 0..20_000 {
            m.push("note", &format!("{i}"));
        }
        let bytes = m.to_bytes();
        assert!(bytes.len() <= MAX_FRAME + 4);
        assert!(bytes.ends_with(b"\n"));
        assert!(Message::from_parts(STATE, &bytes[6..]).is_some());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn frames_cross_a_socket() {
        let (mut a, mut b) = tokio::net::UnixStream::pair().unwrap();
        write(&mut a, &Message::new(HELLO).with("module", "meet")).await.unwrap();
        drop(a);
        let got = read(&mut b).await.unwrap().unwrap();
        assert_eq!((got.kind, got.get("module")), (HELLO, Some("meet")));
        assert!(read(&mut b).await.unwrap().is_none());
    }
}
