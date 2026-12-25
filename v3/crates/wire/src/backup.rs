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

/// What is wrong with a backup somebody typed ([`backup_fault`]). Groups are counted
/// from 1, as [`backup_grouped`] writes them after `333backup1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupFault {
    /// It does not begin with `333backup1`.
    Start,
    /// It holds this character, which no backup has, in this group.
    Letter(char, usize),
    /// So many characters are missing.
    Short(usize),
    /// So many are too many.
    Long(usize),
    /// Its characters do not go together: the group with the wrong one, where one other
    /// character alone makes it whole.
    Typo(Option<usize>),
}

/// The characters of a backup after its name and `1`.
const TAIL: usize = 58;

/// What is wrong with `text` as a backup, `None` when it is one. Upper case, lower case
/// and spaces are all the same here. It says where to look and never what belongs there:
/// a correction of its own could be another backup than the one written down.
#[must_use]
pub fn backup_fault(text: &str) -> Option<BackupFault> {
    let joined: String = text.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    if parse_backup(&joined).is_some() {
        return None;
    }
    let Some(rest) = joined.strip_prefix(BACKUP_HRP).and_then(|r| r.strip_prefix('1')) else { return Some(BackupFault::Start) };
    let letters: &str = bech32::LETTERS;
    if let Some((n, c)) = rest.chars().enumerate().find(|(_, c)| !letters.contains(*c)) {
        return Some(BackupFault::Letter(c, n / 4 + 1));
    }
    if rest.len() != TAIL {
        return Some(if rest.len() < TAIL { BackupFault::Short(TAIL - rest.len()) } else { BackupFault::Long(rest.len() - TAIL) });
    }
    let from = joined.len() - TAIL;
    let whole = |at: usize, c: char| {
        let other: String = joined.chars().enumerate().map(|(n, own)| if n == from + at { c } else { own }).collect();
        parse_backup(&other).is_some()
    };
    let at = (0..TAIL).find(|at| letters.chars().any(|c| whole(*at, c)));
    Some(BackupFault::Typo(at.map(|at| at / 4 + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_backup_says_where_to_look() {
        let whole = backup_grouped(&[0x5a; 32]);
        assert_eq!((backup_fault(&whole), backup_fault(&whole.to_uppercase())), (None, None));
        let groups: alloc::vec::Vec<&str> = whole.split(' ').collect();
        let with = |n: usize, group: &str| {
            let mut g = groups.clone();
            g[n] = group;
            g.join(" ")
        };
        for (n, own) in groups.iter().enumerate().skip(1) {
            let other = if own.ends_with('q') { 'p' } else { 'q' };
            let wrong = alloc::format!("{}{other}", &own[..own.len() - 1]);
            assert_eq!(backup_fault(&with(n, &wrong)), Some(BackupFault::Typo(Some(n))));
        }
        assert_eq!(backup_fault(&with(3, "qqbq")), Some(BackupFault::Letter('b', 3)));
        assert_eq!(backup_fault(&groups[..groups.len() - 1].join(" ")), Some(BackupFault::Short(2)));
        assert_eq!(backup_fault(&alloc::format!("{whole}qqq")), Some(BackupFault::Long(3)));
        assert_eq!(backup_fault(&groups[1..].join(" ")), Some(BackupFault::Start));
        assert_eq!(backup_fault("333backup1"), Some(BackupFault::Short(58)));
        let two = with(2, "qqqq").replace(groups[9], "pppp");
        assert!(matches!(backup_fault(&two), Some(BackupFault::Typo(_))));
    }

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
