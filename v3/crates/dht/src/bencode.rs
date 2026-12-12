//! Bencoding (BEP 3), the encoding of the mainline DHT's messages.
//!
//! Only what KRPC needs: integers, byte strings, lists and dictionaries. Decoding
//! takes untrusted datagrams, so it bounds nesting and refuses anything left over.

use alloc::vec::Vec;

/// The deepest nesting a decoded value may have (KRPC needs three).
const MAX_DEPTH: u8 = 8;

/// A bencoded value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// `i<n>e`.
    Int(i64),
    /// `<len>:<bytes>`.
    Bytes(Vec<u8>),
    /// `l...e`.
    List(Vec<Value>),
    /// `d...e`, keys in sorted order when encoded.
    Dict(Vec<(Vec<u8>, Value)>),
}

impl Value {
    /// A byte string value.
    #[must_use]
    pub fn bytes(b: &[u8]) -> Self {
        Self::Bytes(b.to_vec())
    }

    /// The value under `key` of a dictionary.
    #[must_use]
    pub fn get(&self, key: &[u8]) -> Option<&Self> {
        match self {
            Self::Dict(d) => d.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The bytes of a byte string.
    #[must_use]
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(b) => Some(b),
            _ => None,
        }
    }

    /// The number of an integer.
    #[must_use]
    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }
}

fn put_len(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(alloc::format!("{}:", b.len()).as_bytes());
    out.extend_from_slice(b);
}

/// Encodes a value; dictionary keys are written sorted, as BEP 3 requires.
#[must_use]
pub fn encode(v: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    write(&mut out, v);
    out
}

fn write(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Int(n) => out.extend_from_slice(alloc::format!("i{n}e").as_bytes()),
        Value::Bytes(b) => put_len(out, b),
        Value::List(l) => {
            out.push(b'l');
            for x in l {
                write(out, x);
            }
            out.push(b'e');
        }
        Value::Dict(d) => {
            let mut sorted: Vec<&(Vec<u8>, Value)> = d.iter().collect();
            sorted.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            out.push(b'd');
            for (k, x) in sorted {
                put_len(out, k);
                write(out, x);
            }
            out.push(b'e');
        }
    }
}

/// Decodes one value that fills `bytes` exactly.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<Value> {
    let (v, rest) = read(bytes, 0)?;
    rest.is_empty().then_some(v)
}

/// The number written before `end` at the start of `b`, and what follows `end`.
fn number(b: &[u8], end: u8) -> Option<(i64, &[u8])> {
    let at = b.iter().position(|x| *x == end)?;
    let (digits, rest) = (b.get(..at)?, b.get(at + 1..)?);
    let n: i64 = core::str::from_utf8(digits).ok()?.parse().ok()?;
    Some((n, rest))
}

fn read(b: &[u8], depth: u8) -> Option<(Value, &[u8])> {
    if depth > MAX_DEPTH {
        return None;
    }
    match b.first()? {
        b'i' => number(b.get(1..)?, b'e').map(|(n, rest)| (Value::Int(n), rest)),
        b'l' | b'd' => {
            let dict = b.first() == Some(&b'd');
            let (mut rest, mut items, mut pairs) = (b.get(1..)?, Vec::new(), Vec::new());
            while rest.first()? != &b'e' {
                let (v, r) = read(rest, depth + 1)?;
                rest = r;
                if dict {
                    let Value::Bytes(k) = v else { return None };
                    let (x, r) = read(rest, depth + 1)?;
                    rest = r;
                    pairs.push((k, x));
                } else {
                    items.push(v);
                }
            }
            Some((if dict { Value::Dict(pairs) } else { Value::List(items) }, rest.get(1..)?))
        }
        b'0'..=b'9' => {
            let (n, rest) = number(b, b':')?;
            let n = usize::try_from(n).ok()?;
            Some((Value::Bytes(rest.get(..n)?.to_vec()), rest.get(n..)?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_sorts_keys() {
        let v = Value::Dict(alloc::vec![(b"z".to_vec(), Value::Int(-3)), (b"a".to_vec(), Value::List(alloc::vec![Value::bytes(b"spam")]))]);
        let e = encode(&v);
        assert_eq!(e, b"d1:al4:spame1:zi-3ee");
        assert_eq!(decode(&e).and_then(|d| d.get(b"z").and_then(Value::as_int)), Some(-3));
        assert_eq!(decode(b"4:spa"), None);
        assert_eq!(decode(b"i1ei2e"), None);
        assert_eq!(decode(&[b'l'; 64]), None);
    }
}
