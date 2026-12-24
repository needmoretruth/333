//! The circuits of a Tor module, told through its folder (`<home>/modules/arti`):
//! the module writes [`FILE`], one line for each connection it carries, and drops
//! every circuit for new ones when somebody of the same user puts [`RENEW`] there.
//! The file is for its owner only and gone with the module's run.

use crate::kept;
use std::path::Path;

/// The file of the circuits.
pub const FILE: &str = "circuits";
/// The file that asks for new ones; the module takes it away.
pub const RENEW: &str = "new-circuits";

/// The most lines that are read: a node has far fewer connections.
const MOST: usize = 4096;

/// The way one connection takes through Tor.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Circuit {
    /// Whether it ends at an onion service, so that no exit is on it.
    pub onion: bool,
    /// The address of each Tor server on this side of it, the first first.
    pub hops: Vec<String>,
}

/// Writes the circuits into the module's folder `dir`.
///
/// # Errors
/// When the file cannot be written.
pub fn write(dir: &Path, all: &[Circuit]) -> std::io::Result<()> {
    let text: String = all.iter().map(|c| format!("{} {}\n", if c.onion { "onion" } else { "exit" }, c.hops.join(" "))).collect();
    kept::save(&dir.join(FILE), &text)
}

/// Reads them; none where there is no such file. A line this reader does not know is
/// passed over.
#[must_use]
pub fn read(dir: &Path) -> Vec<Circuit> {
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
    let of = |l: &str| {
        let mut words = l.split_ascii_whitespace();
        let onion = match words.next()? {
            "onion" => true,
            "exit" => false,
            _ => return None,
        };
        let hops: Vec<String> = words.map(str::to_string).collect();
        (!hops.is_empty() && hops.len() <= 8).then_some(Circuit { onion, hops })
    };
    text.lines().take(MOST).filter_map(of).collect()
}

/// Asks the module for new circuits.
///
/// # Errors
/// When the module has no folder, or it cannot be written to.
pub fn renew(dir: &Path) -> std::io::Result<()> {
    std::fs::write(dir.join(RENEW), b"")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn circuits_are_read_as_they_were_written() {
        let d = std::env::temp_dir().join(format!("n333-circuits-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(read(&d), []);
        let all = [Circuit { onion: true, hops: vec!["192.0.2.1".into(), "2001:db8::1".into()] }, Circuit { onion: false, hops: vec!["192.0.2.9".into()] }];
        write(&d, &all).unwrap();
        assert_eq!(read(&d), all);
        std::fs::write(d.join(FILE), "new 1\nexit\n\nexit 192.0.2.9\n").unwrap();
        assert_eq!(read(&d).len(), 1);
        renew(&d).unwrap();
        assert!(d.join(RENEW).exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
