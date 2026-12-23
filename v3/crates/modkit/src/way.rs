//! How a home's node reaches the network: through its Tor module, through one
//! VPN alone, directly, or not at all.
//!
//! The way belongs to the home, not to what happens to be installed. A home that
//! ran through Tor or a VPN keeps to it: when the Tor module is switched off,
//! removed or lost, or the settings that name the VPN are gone, the node does not
//! fall back to a direct connection. That would show this computer's address and
//! tie it to the name, and what left cannot be called back. Nothing leaves
//! ([`Way::Held`], or a VPN lock whose VPN is off) until the way is there again or
//! the user, told what others then see, chooses to connect directly
//! (`333-nano direct yes`, or the same choice in 333 Standard's window).
//!
//! The home's file `way` remembers it, one line per change, the last in force:
//!
//! ```text
//! tor <module> <unix ms>[ <vpn>]   through this Tor module, itself through this VPN
//! vpn <unix ms> <vpn>              through this VPN alone (NAME [ADDRESS], as `vpn` in the settings)
//! direct <unix ms>                 directly
//! unknown <unix ms>                nowhere: how it connected could not be read
//! ```
//!
//! It is outside `modules/` and apart from `settings`, so losing either loses no
//! way. Every node writes it as it starts. A home of an older release has none:
//! its settings say whether it is locked to a VPN, and what a Tor module left in
//! `modules/<module>/` that it ran through Tor. What cannot be read never means
//! directly.

use crate::{Registry, TRANSPORTS};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How the node of a home may reach the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// Straight out: other nodes see this computer's address.
    Direct,
    /// Through this Tor module, installed and switched on.
    Tor(String),
    /// Through the VPN of [`State::vpn`] alone, and nowhere while it is off.
    Vpn,
    /// Nowhere, until its user chooses: the home ran through this Tor module and
    /// none is on, or (`None`) how it ran cannot be read any more.
    Held(Option<String>),
}

/// The way of a home, and the VPN it is locked to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The way.
    pub way: Way,
    /// The VPN (`NAME [ADDRESS]`) every connection goes through: with
    /// [`Way::Vpn`] always, with [`Way::Tor`] when Tor itself goes through one.
    pub vpn: Option<String>,
}

/// The name of the file in the home.
pub const FILE: &str = "way";

/// What the file's last line says.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Kept {
    Nothing,
    /// `unknown`, or not a line anyone wrote whole.
    Broken,
    Tor(String, Option<String>),
    Vpn(String),
    Direct,
}

/// What the settings say of a VPN.
enum Set {
    /// This one.
    Vpn(String),
    /// None, in a file that is whole.
    None,
    /// No file, or not a whole one: it could have named one.
    Lost,
}

fn file(home: &Path) -> PathBuf {
    home.join(FILE)
}

fn kept(home: &Path) -> Kept {
    let bytes = match fs::read(file(home)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Kept::Nothing,
        Err(_) => return Kept::Broken,
    };
    let text = String::from_utf8_lossy(&bytes);
    // A line cut short by a full disk or a power cut is no choice anyone made.
    let Some(last) = text.strip_suffix('\n').and_then(|t| t.lines().last()) else { return Kept::Broken };
    let whole = |at: &str| at.parse::<u64>().is_ok();
    let vpn = |words: &[&str]| Some(words.join(" ")).filter(|w| !w.trim().is_empty());
    match last.split(' ').collect::<Vec<_>>().as_slice() {
        ["direct", at] if whole(at) => Kept::Direct,
        ["tor", name, at, rest @ ..] if TRANSPORTS.contains(name) && whole(at) => Kept::Tor((*name).to_string(), vpn(rest)),
        ["vpn", at, rest @ ..] if whole(at) => vpn(rest).map_or(Kept::Broken, Kept::Vpn),
        _ => Kept::Broken,
    }
}

/// Reads the one line of the settings file (`n333_run_std::home`) a way hangs on.
fn set(home: &Path) -> Set {
    let Ok(text) = fs::read_to_string(home.join("settings")) else { return Set::Lost };
    match text.lines().rev().find_map(|l| l.strip_prefix("vpn ").or_else(|| (l == "vpn").then_some(""))).map(str::trim) {
        Some("") => Set::Lost,
        Some(v) => Set::Vpn(v.to_string()),
        None if text.ends_with('\n') => Set::None,
        None => Set::Lost,
    }
}

/// The Tor module that ran in `home`, by the folder a module gets when it is
/// first started (`modules/<module>/`, its keys and its onion address).
fn ran(home: &Path) -> Option<String> {
    let reg = Registry::of_home(home);
    TRANSPORTS.iter().find(|t| !matches!(reg.data(t).try_exists(), Ok(false))).map(|t| (*t).to_string())
}

/// Whether the home holds a name.
fn named(home: &Path) -> bool {
    match fs::read_dir(home.join("identities")) {
        Ok(mut d) => d.next().is_some(),
        Err(e) => e.kind() != io::ErrorKind::NotFound,
    }
}

/// Whether a node ever ran in `home`: its journal holds something.
fn has_run(home: &Path) -> bool {
    fs::read_dir(home.join("journal")).is_ok_and(|mut d| d.next().is_some())
}

/// How the node of `home` may reach the network now.
///
/// # Errors
/// When the lists of modules cannot be read: nothing may leave then either.
pub fn state(home: &Path) -> io::Result<State> {
    let (kept, set) = (kept(home), set(home));
    let vpn = match (&set, &kept) {
        (Set::Vpn(v), _) | (_, Kept::Vpn(v) | Kept::Tor(_, Some(v))) => Some(v.clone()),
        _ => None,
    };
    let held = |t| State { way: Way::Held(t), vpn: None };
    if let Some(t) = Registry::of_home(home).transport()? {
        return Ok(State { way: Way::Tor(t), vpn });
    }
    Ok(match kept {
        Kept::Tor(t, _) => held(Some(t)),
        _ if vpn.is_some() => State { way: Way::Vpn, vpn },
        Kept::Direct => State { way: Way::Direct, vpn: None },
        Kept::Broken => held(ran(home)),
        Kept::Nothing => match (ran(home), set) {
            (Some(t), _) => held(Some(t)),
            // Every release writes the settings before it makes a name.
            (None, Set::Lost) if named(home) => held(None),
            // A name brought here by hand, without what it left where it ran.
            (None, _) if named(home) && !has_run(home) => held(None),
            (None, _) => State { way: Way::Direct, vpn: None },
        },
        Kept::Vpn(_) => held(None),
    })
}

/// [`State::way`] of the home's [`state`].
///
/// # Errors
/// As [`state`].
pub fn way(home: &Path) -> io::Result<Way> {
    state(home).map(|s| s.way)
}

/// Whether the home says itself how it connects, rather than a new home nobody
/// chose for, or one of an older release.
#[must_use]
pub fn recorded(home: &Path) -> bool {
    kept(home) != Kept::Nothing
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

/// Adds the line of `new`, unless it is in force, on disk before this returns: a
/// power cut right after must not lose it.
fn add(home: &Path, new: &Kept) -> io::Result<()> {
    if kept(home) == *new {
        return Ok(());
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let line = match new {
        Kept::Tor(t, None) => format!("tor {t} {now}"),
        Kept::Tor(t, Some(v)) => format!("tor {t} {now} {v}"),
        Kept::Vpn(v) => format!("vpn {now} {v}"),
        Kept::Direct => format!("direct {now}"),
        Kept::Broken => format!("unknown {now}"),
        Kept::Nothing => return Ok(()),
    };
    let mut text = fs::read(file(home)).unwrap_or_default();
    if !text.is_empty() && !text.ends_with(b"\n") {
        text.push(b'\n');
    }
    text.extend_from_slice(line.as_bytes());
    text.push(b'\n');
    fs::create_dir_all(home)?;
    let tmp = home.join("way.new");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(&text)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, file(home))?;
    // The rename itself, where a folder can be flushed.
    #[cfg(unix)]
    let _ = fs::File::open(home).and_then(|d| d.sync_all());
    Ok(())
}

/// Writes down the way the home goes now, as a node starts: from then on nothing
/// else that is lost or changed can turn it into a direct one.
///
/// # Errors
/// When the way cannot be read, or not written down.
pub fn settle(home: &Path) -> io::Result<State> {
    let s = state(home)?;
    match &s.way {
        Way::Tor(t) => add(home, &Kept::Tor(t.clone(), s.vpn.clone()))?,
        Way::Vpn => add(home, &s.vpn.clone().map_or(Kept::Broken, Kept::Vpn))?,
        Way::Direct => add(home, &Kept::Direct)?,
        // What a Tor module left, in a home that says nothing or nothing whole.
        Way::Held(Some(t)) if !matches!(kept(home), Kept::Tor(..)) => add(home, &Kept::Tor(t.clone(), None))?,
        Way::Held(None) => note_lost(home)?,
        Way::Held(_) => {}
    }
    Ok(s)
}

/// Writes down that the way of the home cannot be read, if so. Called before a journal
/// is opened there: opening one leaves the traces of a home that ran, which would then
/// read as one that always went directly.
///
/// # Errors
/// As [`settle`].
pub fn note_lost(home: &Path) -> io::Result<()> {
    if kept(home) == Kept::Nothing && way(home)? == Way::Held(None) { add(home, &Kept::Broken) } else { Ok(()) }
}

/// Notes that the name of `home` was used through Tor, by whichever module.
///
/// # Errors
/// When the file cannot be written.
pub fn keep_to_tor(home: &Path) -> io::Result<()> {
    let have = Registry::of_home(home).modules().unwrap_or_default();
    let name = have.into_iter().map(|m| m.name).find(|n| TRANSPORTS.contains(&n.as_str()));
    // Else the one that needs no other program.
    add(home, &Kept::Tor(name.unwrap_or_else(|| "arti".into()), None))
}

/// Notes the VPN the user chose (`NAME [ADDRESS]`): with a Tor module on, Tor goes
/// through it; otherwise the node goes through it alone, also in a home that ran
/// through Tor.
///
/// # Errors
/// When the lists of modules cannot be read or the file cannot be written.
pub fn choose_vpn(home: &Path, vpn: &str) -> io::Result<()> {
    let vpn = vpn.to_string();
    add(home, &Registry::of_home(home).transport()?.map_or_else(|| Kept::Vpn(vpn.clone()), |t| Kept::Tor(t, Some(vpn.clone()))))
}

/// Notes that Tor no longer goes through a VPN. Only with a Tor module on: without
/// one, a home locked to a VPN leaves it by [`choose_direct`] alone.
///
/// # Errors
/// When the lists of modules cannot be read or the file cannot be written.
pub fn drop_vpn(home: &Path) -> io::Result<()> {
    Registry::of_home(home).transport()?.map_or(Ok(()), |t| add(home, &Kept::Tor(t, None)))
}

/// Notes that the user, told what others then see, chose to connect directly.
///
/// # Errors
/// When the file cannot be written.
pub fn choose_direct(home: &Path) -> io::Result<()> {
    add(home, &Kept::Direct)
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

    fn name_in(home: &Path) {
        fs::create_dir_all(home.join("identities")).unwrap();
        fs::write(home.join("identities/0"), "x").unwrap();
    }

    fn settings(home: &Path, text: &str) {
        fs::write(home.join("settings"), text).unwrap();
    }

    fn held(name: &str) -> Way {
        Way::Held(Some(name.into()))
    }

    #[test]
    fn a_home_that_ran_through_tor_goes_direct_only_when_its_user_chooses_so() {
        let h = home("choice");
        let reg = Registry::of_home(&h);
        assert_eq!(way(&h).unwrap(), Way::Direct, "new");
        install(&h, "arti");
        reg.set_off("arti", true).unwrap();
        assert_eq!(settle(&h).unwrap().way, Way::Direct, "carried by the app and never switched on");
        reg.set_off("arti", false).unwrap();
        assert_eq!(settle(&h).unwrap().way, Way::Tor("arti".into()));
        reg.set_off("arti", true).unwrap();
        assert_eq!(settle(&h).unwrap().way, held("arti"), "switched off");
        reg.forget("arti").unwrap();
        assert_eq!(way(&h).unwrap(), held("arti"), "removed");
        fs::remove_dir_all(&reg.dir).unwrap();
        assert_eq!(settle(&h).unwrap().way, held("arti"), "the modules folder deleted");
        choose_direct(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct, "chosen");
        // Tor again: the choice was for that time.
        install(&h, "tor");
        settle(&h).unwrap();
        settle(&h).unwrap();
        reg.set_off("tor", true).unwrap();
        assert_eq!(way(&h).unwrap(), held("tor"));
        assert_eq!(fs::read_to_string(h.join(FILE)).unwrap().lines().count(), 4, "one line per change");
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn a_home_locked_to_a_vpn_keeps_to_it_whatever_happens_to_its_settings() {
        let h = home("vpn");
        name_in(&h);
        settings(&h, "net 60\nvpn wg0 10.2.0.2\n");
        let locked = State { way: Way::Vpn, vpn: Some("wg0 10.2.0.2".into()) };
        assert_eq!(settle(&h).unwrap(), locked, "an older release's home");
        for text in ["", "net 60\n", "net 60\nvpn", "net 60\nvpn \n", "net 60\nvp"] {
            settings(&h, text);
            assert_eq!(settle(&h).unwrap(), locked, "{text:?}");
        }
        fs::remove_file(h.join("settings")).unwrap();
        assert_eq!(settle(&h).unwrap(), locked, "no settings");
        settings(&h, "net 60\nvpn tun0\n");
        assert_eq!(settle(&h).unwrap().vpn.as_deref(), Some("tun0"), "another VPN");
        // Tor through the VPN: with Tor off, held until the user picks the VPN alone.
        install(&h, "tor");
        assert_eq!(settle(&h).unwrap(), State { way: Way::Tor("tor".into()), vpn: Some("tun0".into()) });
        settings(&h, "net 60\n");
        assert_eq!(state(&h).unwrap().vpn.as_deref(), Some("tun0"), "Tor goes on through it");
        Registry::of_home(&h).set_off("tor", true).unwrap();
        assert_eq!(state(&h).unwrap(), State { way: held("tor"), vpn: None });
        choose_vpn(&h, "tun0").unwrap();
        assert_eq!(way(&h).unwrap(), Way::Vpn);
        drop_vpn(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Vpn, "without Tor only a choice to connect directly leaves the VPN");
        choose_direct(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct);
        settings(&h, "net 60\nvpn tun0\n");
        assert_eq!(way(&h).unwrap(), Way::Vpn, "named in the settings by hand");
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn a_home_of_an_older_release_is_told_by_what_it_left() {
        let h = home("old");
        let ran_here = |h: &Path| {
            fs::create_dir_all(h.join("journal")).unwrap();
            fs::write(h.join("journal/0"), "x").unwrap();
        };
        name_in(&h);
        assert_eq!(way(&h).unwrap(), Way::Held(None), "a name and no settings: they are lost");
        settings(&h, "");
        assert_eq!(way(&h).unwrap(), Way::Held(None), "emptied by a power cut");
        assert!(!recorded(&h));
        settings(&h, "net 60\n");
        note_lost(&h).unwrap();
        assert!(recorded(&h) && way(&h).unwrap() == Way::Held(None), "a name brought by hand, that never ran here");
        ran_here(&h);
        assert_eq!(settle(&h).unwrap().way, Way::Held(None), "and stays held once it has run held");
        fs::remove_file(h.join(FILE)).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct, "never used Tor");
        install(&h, "arti");
        Registry::of_home(&h).set_off("arti", true).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct, "installed and never run");
        fs::create_dir_all(Registry::of_home(&h).data("arti")).unwrap();
        assert_eq!(settle(&h).unwrap().way, held("arti"));
        fs::remove_dir_all(h.join("modules")).unwrap();
        assert_eq!(way(&h).unwrap(), held("arti"), "written down as it started");
        choose_direct(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct);
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn what_cannot_be_read_holds() {
        let h = home("broken");
        settings(&h, "net 60\n");
        let written = [
            &b""[..],
            b"\n",
            b"direct",
            b"direct 5",
            b"direct 12x\n",
            b"tor\n",
            b"yes 5\n",
            b"direct 5\ntor ar",
            b"direct 5\nvpn 5\n",
            b"direct 5\n\xff\n",
            b"direct 5\n\0\0\0\n",
        ];
        for text in written {
            fs::write(h.join(FILE), text).unwrap();
            assert_eq!(settle(&h).unwrap().way, Way::Held(None), "{text:?}");
        }
        // A line cut short does not spoil the next one.
        choose_direct(&h).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Direct);
        fs::remove_file(h.join(FILE)).unwrap();
        fs::create_dir(h.join(FILE)).unwrap();
        assert_eq!(way(&h).unwrap(), Way::Held(None), "not a file");
        assert!(choose_direct(&h).is_err() && way(&h).unwrap() == Way::Held(None), "a choice that was not written down is none");
        // The lists of modules unreadable: no answer at all, and nobody goes out on none.
        fs::create_dir_all(Registry::of_home(&h).dir.join("installed")).unwrap();
        assert!(way(&h).is_err());
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn onion_addresses_are_told_from_others() {
        assert!(is_onion("abc.onion:3333") && !is_onion("10.0.0.1:3333") && !is_onion("onion.example:1") && !is_onion("abc.onion"));
    }
}
