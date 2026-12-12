//! The text form of a backup (`n333_crypto::Backup`): what a user writes down.

use crate::bech32;
use alloc::string::String;

/// The human-readable part of a backup's text. It is inside the checksum, so a
/// backup can never be read as an identity or the other way round, and a typo in
/// up to four characters is always caught.
pub const BACKUP_HRP: &str = "333backup";

/// The text of a backup's 32 bytes: bech32m with [`BACKUP_HRP`], 68 characters.
#[must_use]
pub fn backup_text(bytes: &[u8; 32]) -> String {
    bech32::encode(BACKUP_HRP, bytes)
}

/// The text to write down: its name, then the rest in groups of four (spaces
/// are ignored when it is typed back, [`parse_backup`]).
#[must_use]
pub fn backup_grouped(bytes: &[u8; 32]) -> String {
    let text = backup_text(bytes);
    let (head, rest) = text.split_at(BACKUP_HRP.len() + 1);
    let mut out = String::from(head);
    for (i, c) in rest.chars().enumerate() {
        if i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Reads a backup's text (any case, spaces ignored, so it may be copied in
/// groups). `None` for a typo, another kind of string or the wrong length.
#[must_use]
pub fn parse_backup(text: &str) -> Option<[u8; 32]> {
    let joined: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (hrp, bytes) = bech32::decode(&joined)?;
    (hrp == BACKUP_HRP).then_some(())?;
    bytes.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_reads_back_and_refuses_identities_and_typos() {
        let b = [0x5a; 32];
        let t = backup_text(&b);
        assert_eq!(t.len(), 68);
        assert_eq!(parse_backup(&t), Some(b));
        assert_eq!(parse_backup(&backup_grouped(&b)), Some(b));
        assert!(backup_grouped(&b).starts_with("333backup1 "));
        let grouped: String = t.chars().enumerate().flat_map(|(i, c)| (i > 0 && i % 4 == 0).then_some(' ').into_iter().chain([c])).collect();
        assert_eq!(parse_backup(&grouped.to_uppercase()), Some(b));
        assert_eq!(parse_backup(&crate::Identity(b).text()), None);
        let mut typo = t.into_bytes();
        typo[30] = if typo[30] == b'q' { b'p' } else { b'q' };
        assert_eq!(parse_backup(core::str::from_utf8(&typo).unwrap()), None);
    }
}
