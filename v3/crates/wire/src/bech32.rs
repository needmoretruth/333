//! Bech32m (BIP 350): the text form people copy, type and scan.
//!
//! Chosen on technical merit for a string humans handle: a checksum that detects
//! any error in up to four characters and almost all others, one case only (and
//! all-uppercase is QR alphanumeric mode, about 40 percent smaller codes), an
//! alphabet without the look-alikes `1 b i o`, and a human-readable part that says
//! what the string is. Base32 without a checksum would let a typo name a stranger;
//! hex is 64 characters with no checksum.

use alloc::string::String;
use alloc::vec::Vec;

/// FROZEN: the bech32 alphabet (BIP 173).
const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// The same as text, for whoever looks at what was typed character by character.
pub(crate) const LETTERS: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// FROZEN: the bech32m checksum constant (BIP 350).
const BECH32M: u32 = 0x2bc8_30a3;

fn polymod(values: impl Iterator<Item = u8>) -> u32 {
    const GEN: [u32; 5] = [0x3b6a_57b2, 0x2650_8e6d, 0x1ea1_19fa, 0x3d42_33dd, 0x2a14_62b3];
    let mut chk: u32 = 1;
    for v in values {
        let top = chk >> 25;
        chk = ((chk & 0x01ff_ffff) << 5) ^ u32::from(v);
        for (i, g) in GEN.iter().enumerate() {
            if (top >> i) & 1 == 1 {
                chk ^= g;
            }
        }
    }
    chk
}

fn hrp_expand(hrp: &str) -> impl Iterator<Item = u8> + '_ {
    hrp.bytes().map(|b| b >> 5).chain(core::iter::once(0)).chain(hrp.bytes().map(|b| b & 31))
}

/// Regroups bits: `from`-bit values to `to`-bit values, padding the end with zeros
/// when `pad`, or refusing nonzero padding when not.
fn regroup(data: &[u8], from: u32, to: u32, pad: bool) -> Option<Vec<u8>> {
    let (mut acc, mut bits) = (0u32, 0u32);
    let mut out = Vec::new();
    let max = (1u32 << to) - 1;
    for v in data {
        acc = (acc << from) | u32::from(*v);
        bits += from;
        while bits >= to {
            bits -= to;
            out.push(u8::try_from((acc >> bits) & max).ok()?);
        }
    }
    if pad && bits > 0 {
        out.push(u8::try_from((acc << (to - bits)) & max).ok()?);
    } else if !pad && (bits >= from || (acc << (to - bits)) & max != 0) {
        return None;
    }
    Some(out)
}

/// Encodes `bytes` under the human-readable part `hrp` (lowercase).
#[must_use]
pub(crate) fn encode(hrp: &str, bytes: &[u8]) -> String {
    let data = regroup(bytes, 8, 5, true).unwrap_or_default();
    let pm = polymod(hrp_expand(hrp).chain(data.iter().copied()).chain([0u8; 6])) ^ BECH32M;
    let check = (0..6u32).map(|i| u8::try_from((pm >> (5 * (5 - i))) & 31).unwrap_or(0));
    let mut s = String::with_capacity(hrp.len() + 1 + data.len() + 6);
    s.push_str(hrp);
    s.push('1');
    for v in data.iter().copied().chain(check) {
        s.push(char::from(ALPHABET.get(usize::from(v)).copied().unwrap_or(b'q')));
    }
    s
}

/// Decodes a bech32m string: its human-readable part (lowercase) and its bytes.
/// `None` for mixed case, a bad character, a bad checksum or bad padding.
#[must_use]
pub(crate) fn decode(text: &str) -> Option<(String, Vec<u8>)> {
    if text.len() > 90 || (text.bytes().any(|b| b.is_ascii_lowercase()) && text.bytes().any(|b| b.is_ascii_uppercase())) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let at = lower.rfind('1')?;
    let (hrp, rest) = lower.split_at(at);
    let rest = rest.get(1..)?;
    if hrp.is_empty() || rest.len() < 6 || hrp.bytes().any(|b| !(33..=126).contains(&b)) {
        return None;
    }
    let values: Vec<u8> = rest.bytes().map(|c| ALPHABET.iter().position(|a| *a == c).and_then(|p| u8::try_from(p).ok())).collect::<Option<_>>()?;
    if polymod(hrp_expand(hrp).chain(values.iter().copied())) != BECH32M {
        return None;
    }
    let data = values.get(..values.len() - 6)?;
    Some((String::from(hrp), regroup(data, 5, 8, false)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Valid bech32m strings from BIP 350.
    #[test]
    fn bip_350_vectors_are_accepted() {
        for v in [
            "A1LQFN3A",
            "a1lqfn3a",
            "abcdef1l7aum6echk45nj3s0wdvt2fg8x9yrzpqzd3ryx",
            "split1checkupstagehandshakeupstreamerranterredcaperredlc445v",
            "?1v759aa",
        ] {
            assert!(decode(v).is_some(), "{v}");
        }
    }

    /// Invalid strings from BIP 350, and a bech32 (not m) string.
    #[test]
    fn bip_350_invalid_vectors_are_refused() {
        for v in [
            "1xj0phk",
            "qyrz8wqd2c9m",
            "y1b0jsk6g",
            "lt1igcx5c0",
            "in1muywd",
            "mm1crxm3i",
            "au1s5cgom",
            "M1VUXWEZ",
            "16plkw9",
            "1p2gdwpf",
            "A1LqFN3A",
            "a12uel5l",
        ] {
            assert!(decode(v).is_none(), "{v}");
        }
    }

    #[test]
    fn round_trips_and_detects_a_typo() {
        let bytes = [0x33u8; 32];
        let s = encode("333", &bytes);
        assert_eq!(decode(&s), Some((String::from("333"), bytes.to_vec())));
        assert_eq!(decode(&s.to_ascii_uppercase()), Some((String::from("333"), bytes.to_vec())));
        for i in 4..s.len() {
            let mut typo: Vec<u8> = s.bytes().collect();
            typo[i] = if typo[i] == b'q' { b'p' } else { b'q' };
            assert!(decode(core::str::from_utf8(&typo).unwrap()).is_none(), "typo at {i}");
        }
    }
}
