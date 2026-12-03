//! Frames read a piece at a time, and a frame of records split into single records.
//!
//! The protocol lets a frame be 2 MB, and a peer sends Items frames of up to 128 KB
//! (48 records of 30 KB). A board has about 200 KB for everything once Wi-Fi is up
//! (measured: `docs/plans` 6.2 and the unit's notes), so it cannot hold such a frame,
//! nor the copy decoding makes. The design says records are taken one at a time
//! (6.2); this reader is where that happens: an Items frame comes out as its
//! records, each as soon as its last byte arrived. The last record comes out as
//! an Items frame of one, so the engine still counts one Items frame per frame
//! the peer sent (its reconciliation waits for that many); the others go to
//! [`n333_engine::Engine::take_record`], which checks and stores a record exactly
//! as a received one.
//!
//! Every other kind of frame is small and comes out whole, up to [`MAX_WHOLE`];
//! a bigger one, or a record over [`MAX_RECORD`], ends the connection.

use alloc::vec;
use alloc::vec::Vec;
use n333_msg::{Item, Items};
use n333_wire::{Frame, Kind, LENGTH_LEN};

/// The largest frame other than Items the board takes whole.
pub const MAX_WHOLE: usize = 64 * 1024;
/// The largest single record the board takes (a signed record is about 30 KB).
pub const MAX_RECORD: usize = 64 * 1024;

/// What a connection's bytes came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// A whole frame.
    Frame(Frame),
    /// One record of an Items frame (not its last).
    Record(Item),
}

/// The connection sent what the board does not take; it is to be closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// Where the reader is inside an Items frame.
#[derive(Debug)]
enum Want {
    /// The number of records.
    Count,
    /// A record's kind and length.
    Header,
    /// A record's bytes.
    Bytes { kind: u16, len: usize },
}

#[derive(Debug)]
enum Body {
    Whole { kind: u16, left: usize, bytes: Vec<u8> },
    Items { left: usize, records: u64, want: Want, acc: Vec<u8> },
}

/// One connection's reader.
#[derive(Debug, Default)]
pub struct Reader {
    head: Vec<u8>,
    body: Option<Body>,
}

/// A postcard varint at the start of `b`: its value and length; `Ok(None)` while
/// incomplete.
fn varint(b: &[u8]) -> Result<Option<(u64, usize)>, Refused> {
    let mut v = 0u64;
    for (i, byte) in b.iter().enumerate() {
        if i >= 10 {
            return Err(Refused);
        }
        v |= u64::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            return Ok(Some((v, i + 1)));
        }
    }
    Ok(None)
}

impl Reader {
    /// Feeds bytes that arrived; pushes what they completed onto `out`.
    ///
    /// # Errors
    /// [`Refused`] for a frame or record too big for the board, or a malformed one.
    pub fn push(&mut self, mut bytes: &[u8], out: &mut Vec<Piece>) -> Result<(), Refused> {
        while !bytes.is_empty() {
            let used = match self.body.take() {
                None => self.take_head(bytes, out)?,
                Some(body) => self.take_body(body, bytes, out)?,
            };
            bytes = bytes.get(used..).unwrap_or_default();
        }
        Ok(())
    }

    /// The length prefix and the kind.
    fn take_head(&mut self, bytes: &[u8], out: &mut Vec<Piece>) -> Result<usize, Refused> {
        let need = LENGTH_LEN + 2 - self.head.len();
        let n = need.min(bytes.len());
        self.head.extend_from_slice(bytes.get(..n).unwrap_or_default());
        if self.head.len() == LENGTH_LEN + 2 {
            let h: [u8; LENGTH_LEN + 2] = self.head.as_slice().try_into().map_err(|_| Refused)?;
            self.head.clear();
            let len = n333_wire::frame_length([h[0], h[1], h[2], h[3]]).ok_or(Refused)?;
            let (kind, left) = (u16::from_be_bytes([h[4], h[5]]), len - 2);
            self.body = Some(if kind == Kind::Items.number() {
                Body::Items { left, records: 0, want: Want::Count, acc: Vec::new() }
            } else if left <= MAX_WHOLE {
                Body::Whole { kind, left, bytes: Vec::with_capacity(left) }
            } else {
                return Err(Refused);
            });
            if left == 0 {
                let body = self.body.take().ok_or(Refused)?;
                return self.take_body(body, &[], out).map(|_| n);
            }
        }
        Ok(n)
    }

    fn take_body(&mut self, body: Body, bytes: &[u8], out: &mut Vec<Piece>) -> Result<usize, Refused> {
        match body {
            Body::Whole { kind, left, bytes: mut got } => {
                let n = left.min(bytes.len());
                got.extend_from_slice(bytes.get(..n).unwrap_or_default());
                if n == left {
                    out.push(Piece::Frame(Frame { kind, body: got }));
                } else {
                    self.body = Some(Body::Whole { kind, left: left - n, bytes: got });
                }
                Ok(n)
            }
            Body::Items { left, records, want, acc } => self.take_items(left, records, want, acc, bytes, out),
        }
    }

    /// One step inside an Items frame: at most the bytes of the element it is in.
    fn take_items(&mut self, left: usize, mut records: u64, want: Want, mut acc: Vec<u8>, bytes: &[u8], out: &mut Vec<Piece>) -> Result<usize, Refused> {
        let used;
        let next = match want {
            Want::Count | Want::Header => {
                let Some(&b) = bytes.first() else { return Err(Refused) };
                acc.push(b);
                used = 1;
                self.header(&want, &mut records, &mut acc)?
            }
            Want::Bytes { kind, len } => {
                used = (len - acc.len()).min(bytes.len()).min(left);
                acc.extend_from_slice(bytes.get(..used).unwrap_or_default());
                if acc.len() < len {
                    Some(Want::Bytes { kind, len })
                } else {
                    let item = Item { kind, bytes: core::mem::take(&mut acc) };
                    records -= 1;
                    if records == 0 {
                        out.push(Piece::Frame(Frame::of(Kind::Items.number(), &Items { items: vec![item] })));
                        None
                    } else {
                        out.push(Piece::Record(item));
                        Some(Want::Header)
                    }
                }
            }
        };
        let left = left.checked_sub(used).ok_or(Refused)?;
        match next {
            None if left == 0 => {}
            // A count of nothing: an empty Items frame, which must end there.
            Some(Want::Count) if records == 0 && acc.is_empty() && left == 0 => {
                out.push(Piece::Frame(Frame::of(Kind::Items.number(), &Items { items: Vec::new() })))
            }
            Some(Want::Count) if records == 0 && acc.is_empty() => return Err(Refused),
            Some(want) if left > 0 => self.body = Some(Body::Items { left, records, want, acc }),
            _ => return Err(Refused),
        }
        Ok(used)
    }

    /// Reads the count or a record's header once its varints are whole.
    fn header(&self, want: &Want, records: &mut u64, acc: &mut Vec<u8>) -> Result<Option<Want>, Refused> {
        if let Want::Count = want {
            return Ok(Some(match varint(acc)? {
                None => Want::Count,
                Some((0, _)) => {
                    acc.clear();
                    Want::Count
                }
                Some((n, _)) => {
                    (*records, *acc) = (n, Vec::new());
                    Want::Header
                }
            }));
        }
        let Some((kind, k)) = varint(acc)? else { return Ok(Some(Want::Header)) };
        let Some((len, _)) = varint(acc.get(k..).unwrap_or_default())? else { return Ok(Some(Want::Header)) };
        let kind = u16::try_from(kind).map_err(|_| Refused)?;
        let len = usize::try_from(len).ok().filter(|l| *l <= MAX_RECORD && *l > 0).ok_or(Refused)?;
        acc.clear();
        Ok(Some(Want::Bytes { kind, len }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn items(sizes: &[usize]) -> Items {
        Items { items: sizes.iter().enumerate().map(|(i, s)| Item { kind: 20 + i as u16, bytes: vec![i as u8 + 1; *s] }).collect() }
    }

    fn read_all(bytes: &[u8], step: usize) -> Result<Vec<Piece>, Refused> {
        let (mut r, mut out) = (Reader::default(), Vec::new());
        for c in bytes.chunks(step) {
            r.push(c, &mut out)?;
        }
        Ok(out)
    }

    #[test]
    fn an_items_frame_comes_out_record_by_record() {
        let all = items(&[10, 40_000, 200, 5]);
        let wire = Frame::of(Kind::Items.number(), &all).to_bytes();
        for step in [1, 7, 1000, wire.len()] {
            let got = read_all(&wire, step).unwrap();
            assert_eq!(got.len(), 4, "step {step}");
            for (g, want) in got.iter().zip(&all.items).take(3) {
                assert_eq!(g, &Piece::Record(want.clone()));
            }
            let last = Frame::of(Kind::Items.number(), &Items { items: vec![all.items[3].clone()] });
            assert_eq!(got[3], Piece::Frame(last));
        }
    }

    #[test]
    fn other_frames_and_empty_items_pass_whole_and_back_to_back() {
        let a = Frame { kind: 1, body: vec![5; 300] };
        let b = Frame::of(Kind::Items.number(), &Items { items: Vec::new() });
        let c = Frame { kind: 9, body: Vec::new() };
        let mut wire = a.to_bytes();
        wire.extend(b.to_bytes());
        wire.extend(c.to_bytes());
        for step in [1, 3, wire.len()] {
            assert_eq!(read_all(&wire, step).unwrap(), vec![Piece::Frame(a.clone()), Piece::Frame(b.clone()), Piece::Frame(c.clone())]);
        }
    }

    #[test]
    fn what_does_not_fit_or_does_not_parse_is_refused() {
        let big = Frame { kind: 1, body: vec![0; MAX_WHOLE + 1] }.to_bytes();
        assert_eq!(read_all(&big, 4096), Err(Refused));
        let huge = Frame::of(Kind::Items.number(), &items(&[MAX_RECORD + 1])).to_bytes();
        assert_eq!(read_all(&huge, 4096), Err(Refused));
        // An Items frame whose records run past its end.
        let mut short = Frame::of(Kind::Items.number(), &items(&[100])).to_bytes();
        short[3] -= 50;
        short.truncate(short.len() - 50);
        assert_eq!(read_all(&short, 13), Err(Refused));
    }
}
