//! Where a home's backup is kept: the file `backup` in the home, which
//! `333-nano` writes and 333 Standard reads to say where it is without asking
//! the password store.
//!
//! ```text
//! keyring          in the computer's password store, under the name on the second line
//! folder           in this file: the backup is the second line
//! none             not on this computer, as its owner chose
//! ```
//!
//! A home of an earlier release has no such file, and neither has a computer
//! that runs further nodes of an identity made elsewhere (`333-nano node copy`
//! carries no backup): nothing is kept there until its owner types the backup.

use crate::os;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// The name of the file in the home.
pub const FILE: &str = "backup";

/// Where a backup is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The computer's password store (`n333_keyring`).
    Keyring,
    /// The home itself, in the file.
    Folder,
    /// Nowhere on this computer.
    Nowhere,
}

impl Place {
    /// Every place, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Keyring, Self::Folder, Self::Nowhere];

    /// The word of the file and of the command line.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Keyring => "keyring",
            Self::Folder => "folder",
            Self::Nowhere => "none",
        }
    }

    /// The place a word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.word() == word)
    }
}

/// Where the home keeps its backup and the line that goes with it; `None` for
/// a home that never kept one, or whose file cannot be read.
#[must_use]
pub fn read(home: &Path) -> Option<(Place, String)> {
    let text = fs::read_to_string(home.join(FILE)).ok()?;
    let mut lines = text.lines();
    Some((Place::parse(lines.next()?.trim())?, lines.next().unwrap_or_default().to_string()))
}

/// Where the home keeps its backup, for a program that only says so.
#[must_use]
pub fn place(home: &Path) -> Option<Place> {
    read(home).map(|(p, _)| p)
}

/// Writes where the backup is kept, for its owner to read only. Written beside
/// the file and renamed over it: a crash leaves the old one or the new one.
///
/// # Errors
/// When the file cannot be written.
pub fn write(home: &Path, place: Place, line: &str) -> io::Result<()> {
    let next = home.join("backup.next");
    let _ = fs::remove_file(&next);
    let mut f = os::create_private(&next)?;
    writeln!(f, "{}\n{line}", place.word())?;
    f.sync_all()?;
    drop(f);
    fs::rename(&next, home.join(FILE))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_back_and_an_empty_home_has_none() {
        let home = std::env::temp_dir().join(format!("n333-kept-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        assert_eq!(read(&home), None);
        for (place, line) in [(Place::Folder, "a b c"), (Place::Keyring, "0123"), (Place::Nowhere, "")] {
            write(&home, place, line).unwrap();
            assert_eq!(read(&home), Some((place, line.to_string())));
            assert_eq!(Place::parse(place.word()), Some(place));
        }
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(home.join(FILE)).unwrap().permissions()) & 0o777, 0o600);
        fs::write(home.join(FILE), "elsewhere\n").unwrap();
        assert_eq!(read(&home), None);
        fs::remove_dir_all(&home).unwrap();
    }
}
