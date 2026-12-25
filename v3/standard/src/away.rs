//! The names put away in a home. A home runs one name; another it had is in
//! `<home>/names/<when>/`, laid out as a home of its own: the name, its journal, its
//! prayers, its backup, the keys of its onion address, what it said of itself
//! (`settings`) and how it connected (`way`). Nothing of one name stays where the other
//! goes on, or others could tell that the two are one.
//!
//! Changing the name is written down before it is begun (`names/moving`), and a change
//! that was cut short is taken back: the name before it is the name again. Nothing is
//! moved while the node runs.

use crate::status::Name;
use n333_modkit::way::{self, Way};
use n333_modkit::{kept, os};
use n333_run_std::{Home, Settings, prayers};
use std::io;
use std::path::{Path, PathBuf};

/// The folder of the names put away.
const DIR: &str = "names";
/// Says which name is on its way where, while one is.
const MOVING: &str = "moving";
/// Says which name connected directly when a plugin took the node to Tor.
const BEFORE: &str = "before";
/// Where a name is until it is whole; one cut short is deleted from here.
const UNMADE: &str = "unmade";

/// What of a home belongs to its name: the name itself first, for without it the
/// rest is no one's. The keys of its onion address are among it, and the address: the
/// same one under two names says they are one. So are its letters: answered under
/// another name, they say the same. A name kept without a network stays so wherever it
/// goes (`offline`), and the names it prays for from a file go with it. So do what its
/// computers are called, and its nodes that were removed.
const OF_A_NAME: [&str; 12] = [
    "identities",
    "offline",
    "journal",
    "backup",
    "prayers",
    "modules/arti/state",
    "modules/arti/onion",
    "modules/tor",
    "modules/mail",
    "modules/offline",
    crate::computers::FILE,
    crate::grow::REMOVED,
];

/// How a name connected when it was put away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    /// Directly.
    Direct,
    /// Through Tor, or held back from anything else.
    Tor,
    /// Through a VPN.
    Vpn,
}

/// A name put away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Away {
    /// Its folder's name.
    pub dir: String,
    /// The name; more than one where the home ran several.
    pub ids: Vec<String>,
    /// How it connected.
    pub went: Went,
    /// The prayers it has on record.
    pub prayers: usize,
    /// When it was put away (unix seconds).
    pub since: u64,
}

/// The names of a home.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    /// Those it runs.
    pub own: Vec<String>,
    /// Those put away, the last one first.
    pub away: Vec<Away>,
    /// The name that connected directly before a plugin took the node to Tor.
    before: Option<String>,
}

/// What going back to before a plugin took the node to Tor comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back<'a> {
    /// The name is the same: only the connection changes.
    Same,
    /// This name comes back, and the one that runs now is put away.
    To(&'a Away),
}

impl Names {
    /// Reads those of `home`.
    #[must_use]
    pub fn read(home: &Path) -> Self {
        let dir = home.join(DIR);
        let all = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| away(&dir, e.file_name().to_str()?));
        let mut away: Vec<Away> = all.collect();
        away.sort_by(|a, b| (b.since, &b.dir).cmp(&(a.since, &a.dir)));
        let mut before = std::fs::read_to_string(dir.join(BEFORE)).ok().map(|t| t.trim().to_string());
        // The name that went directly goes by another now: the way back is that one's.
        if let Some(now) = before.as_ref().and_then(|id| moved(home, id)) {
            note_before(home, &now);
            before = Some(now);
        }
        Self { own: ids(home), away, before }
    }

    /// These names as the running node says them in `said`. A name whose keys are on
    /// the user's other computer moves without its file here: the node goes on under
    /// the new name, and the file has the one before it.
    #[must_use]
    pub fn as_said(&self, said: &[Name]) -> Option<Self> {
        let now = |id: &String| {
            let runs = said.iter().any(|n| n.own && n.id == *id);
            said.iter().find(|n| !runs && n.own && n.was.contains(id)).map_or_else(|| id.clone(), |n| n.id.clone())
        };
        let own: Vec<String> = self.own.iter().map(now).collect();
        (own != self.own).then(|| Self { own, ..self.clone() })
    }

    /// The way back, while the name that went directly is still here.
    #[must_use]
    pub fn back(&self) -> Option<Back<'_>> {
        let id = self.before.as_ref()?;
        if self.own.contains(id) { Some(Back::Same) } else { self.away.iter().find(|a| a.ids.contains(id)).map(Back::To) }
    }

    /// The name that went through Tor last, to go on with it there.
    #[must_use]
    pub fn on_tor(&self) -> Option<&Away> {
        self.away.iter().find(|a| a.went == Went::Tor)
    }
}

/// What says that the names of `home` changed since the last look.
#[must_use]
pub fn stamp(home: &Path) -> [Option<std::time::SystemTime>; 2] {
    [DIR, "identities"].map(|d| std::fs::metadata(home.join(d)).ok().and_then(|m| m.modified().ok()))
}

fn private(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    os::make_private_dir(dir)
}

fn ids(home: &Path) -> Vec<String> {
    Home::new(home.to_path_buf()).identities().unwrap_or_default().iter().map(|(_, i)| i.identity().text()).collect()
}

/// The name of `home` that `id` moved to, if one did (spec/stable.md 12.9).
fn moved(home: &Path, id: &str) -> Option<String> {
    let all = Home::new(home.to_path_buf()).identities().ok()?;
    all.iter().find(|(_, i)| i.ancestor().is_some_and(|a| a.text() == id)).map(|(_, i)| i.identity().text())
}

fn away(dir: &Path, name: &str) -> Option<Away> {
    let since = name.split('-').next()?.parse().ok()?;
    let at = dir.join(name);
    let ids = ids(&at);
    let went = match way::state(&at) {
        // None was put away before a name kept how it went: those had gone directly.
        Ok(_) if !way::recorded(&at) => Went::Direct,
        Ok(s) if s.way == Way::Direct => Went::Direct,
        Ok(s) if s.way == Way::Vpn => Went::Vpn,
        _ => Went::Tor,
    };
    (!ids.is_empty()).then(|| Away { dir: name.into(), ids, went, prayers: prayers::read(&at).len(), since })
}

/// Notes that the name `id` connected directly until a plugin took it to Tor.
pub(crate) fn note_before(home: &Path, id: &str) {
    if private(&home.join(DIR)).is_ok() {
        let _ = kept::save(&home.join(DIR).join(BEFORE), &format!("{id}\n"));
    }
}

/// Whether a change of the name of `home` was begun and is neither whole nor taken
/// back: which name it holds is not sure, so its node does not run and its way stays.
pub(crate) fn is_open(home: &Path) -> bool {
    home.join(DIR).join(MOVING).exists()
}

/// Lets go of the way back.
pub(crate) fn forget_before(home: &Path) {
    let _ = std::fs::remove_file(home.join(DIR).join(BEFORE));
}

/// Where the name `dir` is.
pub(crate) fn place(home: &Path, dir: &str) -> PathBuf {
    home.join(DIR).join(dir)
}

/// What a home says of its name in its settings, taken from `from`: its tag, and the
/// addresses and the invitation others know it by.
fn dress(s: &Settings, from: &Settings) -> Settings {
    let f = from.clone();
    Settings { affiliation: f.affiliation, message: f.message, listen: f.listen, bind: f.bind, websocket: f.websocket, join: f.join, ..s.clone() }
}

/// Moves the parts of a name from `from` to `to`. What makes it a name goes first when
/// it leaves a home and comes last when it enters one: a home never runs half of one.
fn move_parts(from: &Path, to: &Path, enters: bool) -> io::Result<()> {
    let mut parts: Vec<&str> = OF_A_NAME.into_iter().filter(|p| from.join(p).exists()).collect();
    if enters {
        parts.reverse();
    }
    for part in parts {
        let at = to.join(part);
        if let Some(d) = at.parent() {
            std::fs::create_dir_all(d)?;
        }
        if at.exists() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} is there already", at.display())));
        }
        std::fs::rename(from.join(part), at)?;
    }
    Ok(())
}

fn say_moving(home: &Path, line: &str) -> io::Result<()> {
    kept::save(&home.join(DIR).join(MOVING), &format!("{line}\n"))
}

/// How the home goes, to be kept with its name: read before anything is changed.
#[derive(Clone, Debug)]
pub(crate) struct Going {
    file: Option<Vec<u8>>,
    direct: bool,
}

impl Going {
    pub(crate) fn of(home: &Path) -> Self {
        Self { file: std::fs::read(home.join(way::FILE)).ok(), direct: way::way(home).is_ok_and(|w| w == Way::Direct) }
    }

    fn keep(&self, at: &Path) -> io::Result<()> {
        match &self.file {
            Some(text) => std::fs::write(at.join(way::FILE), text),
            // A home that says nothing goes directly once it is read as put away.
            None if self.direct => Ok(()),
            None => way::keep_to_tor(at),
        }
    }
}

/// Puts the name `home` runs away with its settings `s` and how it went; the folder it
/// is in. The change is open until [`done`] or [`undo`].
pub(crate) fn put_away(home: &Path, s: &Settings, going: &Going, now: u64) -> io::Result<String> {
    private(&home.join(DIR))?;
    let dir = (0..).map(|n| if n == 0 { now.to_string() } else { format!("{now}-{n}") }).find(|d| !place(home, d).exists()).unwrap_or_default();
    let to = place(home, &dir);
    private(&to)?;
    going.keep(&to)?;
    Home::new(to.clone()).save_settings(s)?;
    say_moving(home, &format!("out {dir}"))?;
    move_parts(home, &to, false)?;
    // From here on, what is in the home is the other name's.
    let bare = dress(s, &Settings::default());
    say_moving(home, &format!("in {dir} {UNMADE}"))?;
    Home::new(home.to_path_buf()).save_settings(&bare)?;
    Ok(dir)
}

/// Brings the name in the folder `from` into the home its own name was put away from,
/// to `dir`.
pub(crate) fn bring(home: &Path, dir: &str, from: &str) -> io::Result<()> {
    let at = place(home, from);
    let (theirs, own) = (Home::new(at.clone()).settings()?, Home::new(home.to_path_buf()));
    say_moving(home, &format!("in {dir} {from}"))?;
    own.save_settings(&dress(&own.settings()?, &theirs))?;
    move_parts(&at, home, true)
}

/// The change is whole. What is left of the folder `from` of the name that came is
/// only what said how it had gone.
pub(crate) fn done(home: &Path, from: Option<&str>) -> io::Result<()> {
    std::fs::remove_file(home.join(DIR).join(MOVING))?;
    if let Some(at) = from.map(|f| place(home, f)).filter(|at| !at.join("identities").exists()) {
        let _ = std::fs::remove_dir_all(at);
    }
    Ok(())
}

/// Takes back a change of the name that is not whole: the name put away runs again,
/// and the one that was coming is where it was. When a file cannot be moved, it is
/// tried again the next time the window opens.
pub(crate) fn undo(home: &Path) -> io::Result<()> {
    let Ok(line) = std::fs::read_to_string(home.join(DIR).join(MOVING)) else { return Ok(()) };
    let words: Vec<&str> = line.split_whitespace().collect();
    let dir = match words.as_slice() {
        ["out", dir] => dir,
        ["in", dir, from] => {
            let back = place(home, from);
            private(&back)?;
            move_parts(home, &back, false)?;
            say_moving(home, &format!("out {dir}"))?;
            dir
        }
        _ => return done(home, None),
    };
    let at = place(home, dir);
    if let Ok(s) = Home::new(at.clone()).settings()
        && at.join("settings").exists()
    {
        let own = Home::new(home.to_path_buf());
        own.save_settings(&dress(&own.settings()?, &s))?;
    }
    move_parts(&at, home, true)?;
    done(home, Some(dir))?;
    let _ = std::fs::remove_dir_all(place(home, UNMADE));
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;
    use n333_crypto::Seed;
    use n333_engine::Local;
    use std::collections::BTreeMap;
    use std::fs;

    #[test]
    fn a_name_moved_by_the_other_computer_goes_by_the_new_one() {
        let names = Names { own: vec!["333a".into(), "333c".into()], ..Names::default() };
        let said = |id: &str, was: &[&str]| Name { id: id.into(), own: true, was: was.iter().map(|w| (*w).to_string()).collect(), ..Name::default() };
        let moved = names.as_said(&[said("333b", &["333a"]), said("333c", &[])]).unwrap();
        assert_eq!(moved.own, ["333b", "333c"]);
        assert_eq!(moved.as_said(&[said("333b", &["333a"]), said("333c", &[])]), None);
        assert_eq!(names.as_said(&[]), None, "a node that has not said anything yet");
    }

    /// What a node leaves of the name made of `seed`, each file saying whose it is.
    fn fill(h: &Path, seed: u8) -> String {
        let (local, _) = Local::create(Seed::from_bytes([seed; 32]), 100, 4).unwrap();
        Home::new(h.to_path_buf()).save_identity(local.seed(), &local.inception, local.roots()).unwrap();
        for part in ["journal/values", "backup", "modules/arti/onion", "modules/arti/state/keys", "modules/mail/peers"] {
            let at = h.join(part);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, seed.to_string()).unwrap();
        }
        fs::write(h.join("prayers"), (1..=seed).map(|n| format!("{n} 5000 3\n")).collect::<String>()).unwrap();
        local.inception.identity().text()
    }

    /// A home that connects directly under the name of seed 1.
    fn home(tag: &str) -> (PathBuf, String) {
        let h = std::env::temp_dir().join(format!("n333-away-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&h);
        fs::create_dir_all(h.join("modules/arti")).unwrap();
        // Of the computer, not of a name.
        fs::write(h.join("modules/arti/shared"), "both").unwrap();
        let id = fill(&h, 1);
        way::choose_direct(&h).unwrap();
        let s = Settings {
            affiliation: "kr".into(),
            message: "peace".into(),
            listen: Some("203.0.113.7:3333".into()),
            bind: Some("[::]:3333".into()),
            neighbours: 5,
            ..Settings::default()
        };
        Home::new(h.clone()).save_settings(&s).unwrap();
        (h, id)
    }

    /// Every file of a name in `h`, and what the settings say of it.
    fn all(h: &Path) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let mut open: Vec<PathBuf> = OF_A_NAME.iter().map(|p| h.join(p)).filter(|p| p.exists()).collect();
        while let Some(p) = open.pop() {
            if p.is_dir() {
                open.extend(fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            } else {
                out.insert(p.strip_prefix(h).unwrap().display().to_string(), String::from_utf8_lossy(&fs::read(&p).unwrap()).into_owned());
            }
        }
        let s = Home::new(h.to_path_buf()).settings().unwrap();
        out.insert("settings".into(), format!("{} {} {:?} {:?} {:?}", s.affiliation, s.message, s.listen, s.bind, s.neighbours));
        out
    }

    /// Puts the name of `h` away as [`crate::link`] does, and makes the one of `seed`.
    fn renew(h: &Path, seed: u8, now: u64) -> (String, String) {
        let going = Going::of(h);
        way::keep_to_tor(h).unwrap();
        let dir = put_away(h, &Home::new(h.to_path_buf()).settings().unwrap(), &going, now).unwrap();
        let id = fill(h, seed);
        done(h, None).unwrap();
        (dir, id)
    }

    #[test]
    fn two_names_never_hold_anything_of_each_other() {
        let (h, first) = home("apart");
        let one = all(&h);
        note_before(&h, &first);
        let (dir, second) = renew(&h, 2, 100);
        let two = all(&h);
        assert_eq!(two.get("settings").map(String::as_str), Some("  None None 5"), "what the old name said of itself is gone, the rest stays");
        assert!(two.iter().filter(|(k, _)| *k != "settings").all(|(k, v)| one.get(k) != Some(v)), "{two:?}");
        assert_eq!(all(&place(&h, &dir)), one, "put away whole");
        let n = Names::read(&h);
        assert_eq!((n.own.as_slice(), n.away.len()), ([second.clone()].as_slice(), 1));
        assert!(matches!(n.back(), Some(Back::To(a)) if a.ids == [first.clone()] && a.went == Went::Direct && a.prayers == 1 && a.since == 100));
        assert!(n.on_tor().is_none());

        // Back to the first: the second is kept, as one that goes through Tor.
        let to = put_away(&h, &Home::new(h.clone()).settings().unwrap(), &Going::of(&h), 200).unwrap();
        bring(&h, &to, &dir).unwrap();
        done(&h, Some(&dir)).unwrap();
        assert_eq!((all(&h), all(&place(&h, &to))), (one, two));
        assert!(!place(&h, &dir).exists() && !is_open(&h));
        let n = Names::read(&h);
        assert_eq!(n.back(), Some(Back::Same), "the name is back, and Tor stays until its user goes");
        assert_eq!(n.on_tor().map(|a| (a.ids.clone(), a.prayers)), Some((vec![second], 2)));
        assert_eq!(fs::read_to_string(h.join("modules/arti/shared")).unwrap(), "both");
        fs::remove_dir_all(&h).unwrap();
    }

    /// Wherever it is cut short, the name before it is whole again and so is the other.
    #[test]
    fn a_change_cut_short_leaves_the_name_before_it() {
        let (h, _) = home("cut");
        let (dir, _) = renew(&h, 2, 100);
        let (mine, other) = (all(&h), all(&place(&h, &dir)));
        let parts: Vec<&str> = OF_A_NAME.into_iter().filter(|p| h.join(p).exists()).collect();
        let step = |from: &Path, to: &Path, part: &str| {
            fs::create_dir_all(to.join(part).parent().unwrap()).unwrap();
            fs::rename(from.join(part), to.join(part)).unwrap();
        };
        for cut in 0..=2 * parts.len() {
            let to = place(&h, "200");
            private(&to).unwrap();
            Going::of(&h).keep(&to).unwrap();
            Home::new(to.clone()).save_settings(&Home::new(h.clone()).settings().unwrap()).unwrap();
            say_moving(&h, "out 200").unwrap();
            parts.iter().take(cut).for_each(|p| step(&h, &to, p));
            if cut > parts.len() {
                say_moving(&h, &format!("in 200 {dir}")).unwrap();
                let own = Home::new(h.clone());
                own.save_settings(&dress(&own.settings().unwrap(), &Home::new(place(&h, &dir)).settings().unwrap())).unwrap();
                parts.iter().rev().take(cut - parts.len()).for_each(|p| step(&place(&h, &dir), &h, p));
            }
            assert!(is_open(&h));
            undo(&h).unwrap();
            assert_eq!((all(&h), all(&place(&h, &dir))), (mine.clone(), other.clone()), "cut after {cut}");
            assert!(!is_open(&h) && !to.exists());
        }
        // A name that could not be made leaves nothing.
        put_away(&h, &Home::new(h.clone()).settings().unwrap(), &Going::of(&h), 300).unwrap();
        fs::create_dir_all(h.join("journal")).unwrap();
        fs::write(h.join("journal/values"), "half").unwrap();
        undo(&h).unwrap();
        assert_eq!((all(&h), Names::read(&h).away.len()), (mine, 1));
        assert!(!place(&h, UNMADE).exists());
        fs::remove_dir_all(&h).unwrap();
    }

    /// One that does not fit, for whatever reason, changes nothing.
    #[test]
    fn a_name_that_cannot_come_in_is_refused_whole() {
        let (h, _) = home("full");
        let (dir, _) = renew(&h, 2, 100);
        let mine = all(&h);
        let to = put_away(&h, &Home::new(h.clone()).settings().unwrap(), &Going::of(&h), 200).unwrap();
        fs::remove_file(place(&h, &dir).join("settings")).unwrap();
        fs::create_dir(place(&h, &dir).join("settings")).unwrap();
        assert!(bring(&h, &to, &dir).is_err());
        undo(&h).unwrap();
        assert_eq!(all(&h), mine);
        fs::remove_dir_all(&h).unwrap();
    }
}
