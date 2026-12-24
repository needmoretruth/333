//! Where a home's backup is kept: the file `backup` in the home, which
//! `333-nano` writes and 333 Standard reads to say where it is.
//!
//! ```text
//! computer         in a file of its own outside the home; its path is the second line
//! folder           in this file: the backup is the second line
//! none             not on this computer, as its owner chose
//! ```
//!
//! The file outside is `333-backups/NAME.txt` in the user's home folder
//! ([`dir`]): in sight, on every system alike, and never asked about, where
//! macOS asks before a program may enter Documents and Windows may copy that
//! folder to a server.
//!
//! A home of an earlier release has no such file, and neither has a computer
//! that runs further nodes of an identity made elsewhere (`333-nano node copy`
//! carries no backup): nothing is kept there until its owner types the backup.

use crate::os;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The name of the file in the home.
pub const FILE: &str = "backup";

/// The folder of the backups in the user's home folder.
pub const DIR: &str = "333-backups";

/// Where a backup is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A file of its own on this computer, outside the home.
    Computer,
    /// The home itself, in the file.
    Folder,
    /// Nowhere on this computer.
    Nowhere,
}

impl Place {
    /// Every place, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Computer, Self::Folder, Self::Nowhere];

    /// The word of the file and of the command line.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Computer => "computer",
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

/// The folder the backups of this user's names are saved in; `None` for a user
/// without a home folder.
#[must_use]
pub fn dir() -> Option<PathBuf> {
    os::user_home().filter(|h| h.is_absolute()).map(|h| h.join(DIR))
}

/// Where the home keeps its backup and the line that goes with it; `None` for
/// a home that never kept one, or whose file cannot be read.
#[must_use]
pub fn read(home: &Path) -> Option<(Place, String)> {
    let text = fs::read_to_string(home.join(FILE)).ok()?;
    let mut lines = text.lines();
    Some((Place::parse(lines.next()?.trim())?, lines.next().unwrap_or_default().to_string()))
}

/// Where the home keeps its backup and the file it is in, for a program that
/// only says so.
#[must_use]
pub fn place(home: &Path) -> Option<(Place, Option<PathBuf>)> {
    read(home).map(|(p, line)| {
        let at = match p {
            Place::Computer => Some(PathBuf::from(line)),
            Place::Folder => Some(std::path::absolute(home).unwrap_or_else(|_| home.into()).join(FILE)),
            Place::Nowhere => None,
        };
        (p, at)
    })
}

/// Writes where the backup is kept.
///
/// # Errors
/// When the file cannot be written.
pub fn write(home: &Path, place: Place, line: &str) -> io::Result<()> {
    save(&home.join(FILE), &format!("{}\n{line}\n", place.word()))
}

/// Writes a file for its owner to read only. Written beside the old one and
/// renamed over it: a crash leaves the old one or the new one.
///
/// # Errors
/// When the file cannot be written.
pub fn save(at: &Path, text: &str) -> io::Result<()> {
    let next = at.with_extension("next");
    let _ = fs::remove_file(&next);
    let mut f = os::create_private(&next)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(&next, at)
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
        let out = home.join("333-backups").join("3331a.txt");
        for (p, line, at) in
            [(Place::Folder, "a b c", Some(home.join(FILE))), (Place::Computer, out.to_str().unwrap(), Some(out.clone())), (Place::Nowhere, "", None)]
        {
            write(&home, p, line).unwrap();
            assert_eq!(read(&home), Some((p, line.to_string())));
            assert_eq!(place(&home), Some((p, at)));
            assert_eq!(Place::parse(p.word()), Some(p));
        }
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(home.join(FILE)).unwrap().permissions()) & 0o777, 0o600);
        fs::write(home.join(FILE), "elsewhere\n").unwrap();
        assert_eq!(read(&home), None);
        fs::remove_dir_all(&home).unwrap();
    }
}
