//! How a home's node may reach the network: through its Tor module, directly, or
//! not at all.
//!
//! A home that ran through Tor keeps to it. When its Tor module is switched off,
//! removed or lost, the node does not fall back to a direct connection: that
//! would show this computer's address and tie it to the name used through Tor,
//! and what left cannot be called back. Nothing leaves (`Way::Held`) until Tor is
//! on again or the user, told what others then see, chooses to connect without
//! it (`333-nano direct yes`, or the same choice in 333 Standard's window).
//!
//! The home's file `way` remembers it, one line per change, the last one in
//! force:
//!
//! ```text
//! tor <module> <unix milliseconds>     the node ran through this Tor module
//! direct <unix milliseconds>           the user chose to connect without Tor
//! ```
//!
//! It is outside `modules/`, so it outlives that folder. A home of an older
//! release has no such file: the onion address its node wrote down
//! (`modules/<module>/onion`) says that it ran through Tor. Whatever cannot be
//! read counts as used through Tor.

use crate::{Registry, TRANSPORTS};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How the node of a home may reach the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// Straight out: the home never ran through Tor, or its user chose this.
    Direct,
    /// Through this Tor module, installed and switched on.
    Tor(String),
    /// Nowhere: the home ran through Tor (this module, last), no Tor module is on,
    /// and its user has not chosen to connect without it.
    Held(String),
}

/// The name of the file in the home.
pub const FILE: &str = "way";

/// What the file's last line says.
enum Kept {
    Nothing,
    Tor(String),
    Direct,
}

fn file(home: &Path) -> PathBuf {
    home.join(FILE)
}

/// The Tor module to name when nothing says which one was used: one that is
/// installed, else the one that needs no other program.
#[must_use]
pub fn some_module(home: &Path) -> String {
    let have = Registry::of_home(home).modules().unwrap_or_default();
    have.into_iter().map(|m| m.name).find(|n| TRANSPORTS.contains(&n.as_str())).unwrap_or_else(|| "arti".into())
}

fn kept(home: &Path) -> Kept {
    let text = match fs::read_to_string(file(home)) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Kept::Nothing,
        Err(_) => return Kept::Tor(some_module(home)),
    };
    let last: Vec<&str> = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().split(' ').collect();
    match last.as_slice() {
        ["direct", at] if at.parse::<u64>().is_ok() => Kept::Direct,
        ["tor", name, _] if TRANSPORTS.contains(name) => Kept::Tor((*name).to_string()),
        // A line cut short by a full disk, or not ours: not a choice anyone made.
        _ => Kept::Tor(some_module(home)),
    }
}

/// How the node of `home` may reach the network now.
///
/// # Errors
/// When the lists of modules cannot be read: nothing may leave then either.
pub fn way(home: &Path) -> io::Result<Way> {
    let reg = Registry::of_home(home);
    if let Some(name) = reg.transport()? {
        return Ok(Way::Tor(name));
    }
    Ok(match kept(home) {
        Kept::Direct => Way::Direct,
        Kept::Tor(name) => Way::Held(name),
        Kept::Nothing => {
            TRANSPORTS.iter().find(|t| !matches!(onion_file(home, t).try_exists(), Ok(false))).map_or(Way::Direct, |t| Way::Held((*t).to_string()))
        }
    })
}

/// Whether the user chose to connect without Tor, rather than never having used it.
#[must_use]
pub fn chosen_direct(home: &Path) -> bool {
    matches!(kept(home), Kept::Direct)
}

/// Where the node keeps the onion address module `name` last reported.
#[must_use]
pub fn onion_file(home: &Path, name: &str) -> PathBuf {
    Registry::of_home(home).data(name).join("onion")
}

/// Whether `addr` (`HOST:PORT`) is an onion address.
#[must_use]
pub fn is_onion(addr: &str) -> bool {
    addr.rsplit_once(':').is_some_and(|(host, _)| host.ends_with(".onion"))
}

/// Adds `line` with the time now, on disk before this returns: a power cut right
/// after must not lose it.
fn add(home: &Path, line: &str) -> io::Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let mut text = fs::read_to_string(file(home)).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{line} {now}\n"));
    fs::create_dir_all(home)?;
    let tmp = home.join("way.new");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, file(home))
}

/// Notes that the home runs, or ran, through Tor module `name`: from now on it
/// connects without Tor only when its user chooses so again.
///
/// # Errors
/// When the file cannot be written.
pub fn ran_through_tor(home: &Path, name: &str) -> io::Result<()> {
    if matches!(kept(home), Kept::Tor(n) if n == name) && file(home).exists() {
        return Ok(());
    }
    add(home, &format!("tor {name}"))
}

/// Notes that the user, told what others then see, chose to connect without Tor.
///
/// # Errors
/// When the file cannot be written.
pub fn choose_direct(home: &Path) -> io::Result<()> {
    if chosen_direct(home) { Ok(()) } else { add(home, "direct") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Installed, SourceKey};
    use n333_crypto::Seed;

    fn home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("n333-modkit-way-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn install(home: &Path, name: &str) {
        let key = SourceKey::of_seed(&Seed::from_bytes([1; 32]));
        Registry::of_home(home).record(Installed { name: name.into(), version: "0.1.0".into(), sha256: [3; 32], key }).unwrap();
    }

    fn held(name: &str) -> Way {
        Way::Held(name.into())
    }

    #[test]
    fn a_home_that_ran_through_tor_goes_direct_only_when_its_user_chooses_so() {
        let h = home("choice");
        let reg = Registry::of_home(&h);
        assert_eq!(way(&h).unwrap(), Way::Direct, "never used Tor");
        install(&h, "arti");
        reg.set_off("arti", true).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct, "carried by the app and never switched on");
        reg.set_off("arti", false).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Tor("arti".into()));
        ran_through_tor(&h, "arti").unwrap();
        reg.set_off("arti", true).unwrap();
        assert_eq!(way(&h).unwrap(), held("arti"), "switched off");
        reg.forget("arti").unwrap();
        assert_eq!(way(&h).unwrap(), held("arti"), "removed");
        fs::remove_dir_all(&reg.dir).unwrap();
        assert_eq!(way(&h).unwrap(), held("arti"), "the modules folder deleted");
        choose_direct(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct, "chosen");
        // Tor again: the choice was for that time.
        install(&h, "tor");
        assert_eq!(way(&h).unwrap(), Way::Tor("tor".into()));
        ran_through_tor(&h, "tor").unwrap();
        ran_through_tor(&h, "tor").unwrap();
        reg.set_off("tor", true).unwrap();
        assert_eq!(way(&h).unwrap(), held("tor"));
        assert_eq!(fs::read_to_string(h.join(FILE)).unwrap().lines().count(), 3, "one line per change");
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn a_home_of_an_older_release_is_told_by_the_onion_it_wrote_down() {
        let h = home("old");
        install(&h, "arti");
        Registry::of_home(&h).set_off("arti", true).unwrap();
        fs::create_dir_all(onion_file(&h, "arti").parent().unwrap()).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct, "a folder alone says nothing");
        fs::write(onion_file(&h, "arti"), "abc.onion:3333").unwrap();
        assert_eq!(way(&h).unwrap(), held("arti"));
        choose_direct(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct);
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn what_cannot_be_read_holds() {
        let h = home("broken");
        for text in ["", "\n", "direct", "direct 12x", "tor", "yes 5", "direct 5\ntor ar"] {
            fs::write(h.join(FILE), text).unwrap();
            assert_eq!(way(&h).unwrap(), held("arti"), "{text:?}");
        }
        // A line cut short does not spoil the next one.
        choose_direct(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct);
        fs::remove_file(h.join(FILE)).unwrap();
        fs::create_dir(h.join(FILE)).unwrap();
        assert_eq!(way(&h).unwrap(), held("arti"), "not a file");
        assert!(ran_through_tor(&h, "arti").is_ok() || way(&h).unwrap() == held("arti"));
        // The lists of modules unreadable: no answer at all, and nobody goes out on none.
        let reg = Registry::of_home(&h);
        fs::create_dir_all(reg.dir.join("installed")).unwrap();
        assert!(way(&h).is_err());
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn onion_addresses_are_told_from_others() {
        assert!(is_onion("abc.onion:3333") && !is_onion("10.0.0.1:3333") && !is_onion("onion.example:1") && !is_onion("abc.onion"));
    }
}
