//! The lines on the USB cable between a board and the computer.
//!
//! The cable is a serial line that also carries the board's log, so the protocol
//! is lines of text: a line that starts with `#` and a letter is a message, any
//! other line is the log, for a person (OfflineCoin's cable worked the same way
//! and survived its boards). Bytes travel as hex: twice the length, but no
//! escaping, and a lost or garbled line is simply a line that does not parse.
//!
//! The same lines serve both jobs of the cable: putting settings and an identity
//! in (`Part`, `Whole`, `Do`), and carrying the board's connections when the
//! computer is its way to the network (`Open`, `Opened`, `Data`, `Close`), which
//! is how a board reaches the isolated lab.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Write;

/// Bytes of data per line: 2 KB of hex, small enough for the board's receive
/// buffer to take a line while the program is busy.
pub const CHUNK: usize = 1024;

/// The longest name of an item the computer puts in: a chain's storage key
/// (`chain-<identity>-<batch>`) is about 70 bytes.
pub const MAX_NAME: usize = 160;

/// The longest line either side reads; a longer one is dropped whole. A part
/// line is the tag, the item's name, its offset and a whole chunk of hex.
pub const MAX_LINE: usize = 2 * CHUNK + MAX_NAME + 32;

/// One message on the cable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// The board started, or answers `Do("hello")`: its firmware build and its
    /// identity, if it has one.
    Hello {
        /// The firmware's build number.
        build: String,
        /// The identity's text.
        identity: Option<String>,
    },
    /// The computer's clock (Unix seconds): the board has no clock of its own
    /// that survives a restart.
    Time(u64),
    /// The board asks the computer to open a connection to `addr`.
    Open {
        /// The board's number for the connection.
        conn: u64,
        /// `ip:port`.
        addr: String,
    },
    /// The computer opened the connection.
    Opened(u64),
    /// The computer could not open it.
    Failed(u64),
    /// Bytes on a connection, either way.
    Data {
        /// The connection.
        conn: u64,
        /// The bytes.
        bytes: Vec<u8>,
    },
    /// A connection closed, either way.
    Close(u64),
    /// Part of a named item the computer puts in, at byte `at`.
    Part {
        /// The item.
        name: String,
        /// Where these bytes go in it.
        at: u32,
        /// The bytes.
        bytes: Vec<u8>,
    },
    /// The named item is whole: its length and SHA-256. The board uses it only if
    /// both match what arrived.
    Whole {
        /// The item.
        name: String,
        /// Its length.
        len: u32,
        /// Its SHA-256.
        digest: [u8; 32],
    },
    /// A command: `hello`, `status`, `restart`, `forget`.
    Do(String),
    /// One line of an answer; the key `end` ends it.
    Reply {
        /// What the line says.
        key: String,
        /// Its value.
        value: String,
    },
}

impl Line {
    /// The line's text, without the line end.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Hello { build, identity } => format!("#h {build} {}", identity.as_deref().unwrap_or("-")),
            Self::Time(t) => format!("#t {t}"),
            Self::Open { conn, addr } => format!("#o {conn} {addr}"),
            Self::Opened(c) => format!("#k {c}"),
            Self::Failed(c) => format!("#f {c}"),
            Self::Data { conn, bytes } => format!("#d {conn} {}", hex(bytes)),
            Self::Close(c) => format!("#c {c}"),
            Self::Part { name, at, bytes } => format!("#p {name} {at} {}", hex(bytes)),
            Self::Whole { name, len, digest } => format!("#w {name} {len} {}", hex(digest)),
            Self::Do(what) => format!("#x {what}"),
            Self::Reply { key, value } => format!("#r {key} {value}"),
        }
    }

    /// Reads a line; `None` for the log and for anything malformed.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let line = line.trim_end_matches(['\r', '\n']);
        let rest = line.strip_prefix('#')?;
        let (tag, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        let mut words = rest.splitn(3, ' ');
        let mut word = || words.next().filter(|w| !w.is_empty());
        let num = |w: Option<&str>| w.and_then(|w| w.parse::<u64>().ok());
        Some(match tag {
            "h" => {
                let build = word()?.to_string();
                Self::Hello { build, identity: word().filter(|i| *i != "-").map(ToString::to_string) }
            }
            "t" => Self::Time(num(word())?),
            "o" => Self::Open { conn: num(word())?, addr: word()?.to_string() },
            "k" => Self::Opened(num(word())?),
            "f" => Self::Failed(num(word())?),
            "d" => Self::Data { conn: num(word())?, bytes: unhex(word()?)? },
            "c" => Self::Close(num(word())?),
            "p" => {
                let name = word()?.to_string();
                let at = u32::try_from(num(word())?).ok()?;
                // An item taken out is empty, and its one part has no hex.
                Self::Part { name, at, bytes: unhex(word().unwrap_or_default())? }
            }
            "w" => {
                let name = word()?.to_string();
                let len = u32::try_from(num(word())?).ok()?;
                Self::Whole { name, len, digest: unhex(word()?)?.try_into().ok()? }
            }
            "x" => Self::Do(word()?.to_string()),
            "r" => Self::Reply { key: word()?.to_string(), value: rest.split_once(' ').map_or("", |(_, v)| v).to_string() },
            _ => return None,
        })
    }
}

/// Lower-case hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// The bytes of a hex string; `None` if it is not one.
#[must_use]
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| char::from(c).to_digit(16).and_then(|d| u8::try_from(d).ok());
    let b = text.as_bytes();
    if !b.len().is_multiple_of(2) {
        return None;
    }
    b.chunks_exact(2).map(|p| Some(digit(*p.first()?)? << 4 | digit(*p.get(1)?)?)).collect()
}

/// Gathers bytes into lines, dropping any longer than [`MAX_LINE`].
#[derive(Debug, Default)]
pub struct Lines {
    line: Vec<u8>,
    too_long: bool,
}

impl Lines {
    /// Feeds bytes; calls `each` with every whole line.
    pub fn push(&mut self, bytes: &[u8], mut each: impl FnMut(&str)) {
        for &b in bytes {
            if b == b'\n' || b == b'\r' {
                if !self.too_long && !self.line.is_empty() {
                    each(core::str::from_utf8(&self.line).unwrap_or(""));
                }
                self.line.clear();
                self.too_long = false;
            } else if self.line.len() < MAX_LINE {
                self.line.push(b);
            } else {
                self.too_long = true;
            }
        }
    }
}

/// The largest item the computer puts in (a signed record is about 30 KB).
pub const MAX_ITEM: usize = 64 * 1024;

/// Gathers one item from `Part` lines; the computer sends one item at a time,
/// from its start, and ends it with `Whole`.
#[derive(Debug, Default)]
pub struct Inbox {
    name: String,
    bytes: Vec<u8>,
}

impl Inbox {
    /// A `Part` line; false if it does not continue the item (it is dropped then,
    /// and the computer sees no `Whole` acknowledged).
    pub fn part(&mut self, name: &str, at: u32, bytes: &[u8]) -> bool {
        if at == 0 {
            self.name = name.to_string();
            self.bytes.clear();
        }
        let fits = self.name == name && usize::try_from(at).is_ok_and(|a| a == self.bytes.len()) && self.bytes.len() + bytes.len() <= MAX_ITEM;
        if fits {
            self.bytes.extend_from_slice(bytes);
        } else {
            self.bytes.clear();
        }
        fits
    }

    /// A `Whole` line: the item, if its length and SHA-256 match what arrived.
    pub fn whole(&mut self, name: &str, len: u32, digest: &[u8; 32]) -> Option<Vec<u8>> {
        use sha2::{Digest as _, Sha256};
        let item = core::mem::take(&mut self.bytes);
        let right = self.name == name && usize::try_from(len).is_ok_and(|l| l == item.len()) && Sha256::digest(&item).as_slice() == digest;
        right.then_some(item)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn every_line_reads_back() {
        let lines = [
            Line::Hello { build: "7".into(), identity: Some("333abc".into()) },
            Line::Hello { build: "7".into(), identity: None },
            Line::Time(1_764_000_000),
            Line::Open { conn: 3, addr: "10.33.0.2:3333".into() },
            Line::Opened(3),
            Line::Failed(4),
            Line::Data { conn: 3, bytes: vec![0, 1, 0xfe, 0xff] },
            Line::Close(3),
            Line::Part { name: "record".into(), at: 1024, bytes: vec![9; 10] },
            Line::Whole { name: "record".into(), len: 29_000, digest: [7; 32] },
            Line::Do("status".into()),
            Line::Reply { key: "heap".into(), value: "12 of 34".into() },
        ];
        for l in lines {
            assert_eq!(Line::parse(&l.text()), Some(l.clone()), "{}", l.text());
        }
    }

    #[test]
    fn the_log_and_garbage_are_not_messages() {
        for s in ["epoch 5 began", "#", "#d 3 abc", "#d x 00", "#z 1", "#w r 5 00"] {
            assert_eq!(Line::parse(s), None, "{s}");
        }
    }

    #[test]
    fn an_item_is_used_only_whole_and_unchanged() {
        use sha2::{Digest as _, Sha256};
        let item: Vec<u8> = (0..3000u32).map(|i| i as u8).collect();
        let digest: [u8; 32] = Sha256::digest(&item).into();
        let mut inbox = Inbox::default();
        for (k, part) in item.chunks(CHUNK).enumerate() {
            assert!(inbox.part("signed", (k * CHUNK) as u32, part));
        }
        assert_eq!(inbox.whole("signed", 3000, &digest), Some(item.clone()));
        assert!(inbox.part("signed", 0, &item[..CHUNK]));
        assert!(!inbox.part("signed", 2 * CHUNK as u32, &item[2 * CHUNK..]), "a part was lost");
        assert_eq!(inbox.whole("signed", 3000, &digest), None);
        assert!(inbox.part("wifi", 0, &item[..10]));
        assert_eq!(inbox.whole("wifi", 10, &digest), None, "another digest");
    }

    /// 12-23: the screen's language could not be taken out after the board had
    /// started: the empty item's part was not read, so its `Whole` had no name.
    #[test]
    fn an_empty_item_arrives_on_a_board_that_just_started() {
        use sha2::{Digest as _, Sha256};
        let part = Line::Part { name: "lang".into(), at: 0, bytes: vec![] };
        assert_eq!(Line::parse(&part.text()), Some(part.clone()));
        let mut inbox = Inbox::default();
        assert!(inbox.part("lang", 0, &[]));
        assert_eq!(inbox.whole("lang", 0, &Sha256::digest([]).into()), Some(vec![]));
    }

    /// 11-30: a chain item's parts were dropped on the board as overlong, as
    /// MAX_LINE left 64 bytes beside the hex and its name alone took 70.
    #[test]
    fn a_whole_part_with_the_longest_name_is_one_line() {
        let name = "n".repeat(MAX_NAME);
        let text = Line::Part { name, at: u32::MAX, bytes: vec![0xab; CHUNK] }.text();
        let mut got = Vec::new();
        Lines::default().push(format!("{text}\n").as_bytes(), |s| got.push(s.to_string()));
        assert_eq!(got, [text]);
    }

    #[test]
    fn lines_split_and_overlong_ones_drop() {
        let mut got = Vec::new();
        let mut l = Lines::default();
        l.push(b"one\r\ntw", |s| got.push(s.to_string()));
        l.push(b"o\n", |s| got.push(s.to_string()));
        l.push(&vec![b'a'; MAX_LINE + 5], |s| got.push(s.to_string()));
        l.push(b"\nthree\n", |s| got.push(s.to_string()));
        assert_eq!(got, ["one", "two", "three"]);
    }
}
