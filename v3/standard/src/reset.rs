//! Setting back and taking away, as the nano does them (`333-nano reset`,
//! `333-nano uninstall`): what the window asks for, and what the nano said of it.
//!
//! The nano is asked with `--lines`, one fact a line, and answers through pipes, not
//! through files of the home as [`crate::jobs::nano`] does: that home is what goes.

use n333_modkit::kept::Place;
use n333_modkit::os;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

/// The three.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    /// The settings as at first.
    Settings,
    /// 333 on this computer as before its first name.
    All,
    /// The app off this computer.
    App,
}

/// What the window asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// What each would take and leave; changes nothing.
    Look,
    /// [`Which::Settings`].
    Settings,
    /// [`Which::All`], the backups on this computer with it or not.
    All {
        /// Whether the backups go too.
        backups: bool,
    },
    /// [`Which::App`], the home with it or not, and the backups with that.
    App {
        /// Whether the home goes too.
        data: bool,
        /// Whether the backups go with it.
        backups: bool,
    },
}

impl Ask {
    /// Which of the three it does.
    #[must_use]
    pub const fn which(self) -> Option<Which> {
        match self {
            Self::Look => None,
            Self::Settings => Some(Which::Settings),
            Self::All { .. } => Some(Which::All),
            Self::App { .. } => Some(Which::App),
        }
    }

    /// The nano's words for it, as a person types them too.
    #[must_use]
    pub fn words(self) -> Vec<&'static str> {
        let (mut words, more) = match self {
            Self::Look => return vec!["uninstall"],
            Self::Settings => (vec!["reset", "settings"], [false, false]),
            Self::All { backups } => (vec!["reset", "all"], [false, backups]),
            Self::App { data, backups } => (vec!["uninstall"], [data, data && backups]),
        };
        words.extend(more.into_iter().zip(["data", "backups"]).filter(|(on, _)| *on).map(|(_, word)| word));
        words.push("yes");
        words
    }
}

/// A setting that changes: its name in the file, and what it says now and at first.
pub type Change = [String; 3];

/// A name of the home, and where its backup is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    /// The name.
    pub id: String,
    /// Where its backup is.
    pub place: Place,
    /// The file that is.
    pub file: Option<PathBuf>,
}

/// What the nano said, before or after.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The settings that change.
    pub changes: Vec<Change>,
    /// The home and the bytes in it that go; after an uninstall, the home that stays.
    pub folder: Option<(u64, PathBuf)>,
    /// The names in it, this node's first.
    pub names: Vec<Name>,
    /// What 333 did not make, and stays.
    pub left: Vec<PathBuf>,
    /// Other homes whose nodes stop with the app.
    pub nodes: Vec<PathBuf>,
    /// How the app came here (`rpm`, `mac`, `folder`), and where it is.
    pub app: Option<(String, String)>,
    /// What is left to the user: `type`, `delete`, `eject` or `manager`, and what.
    pub hand: Option<(String, String)>,
    /// The folder of the backups that stay.
    pub backups: Option<PathBuf>,
    /// What could not be taken away, and why.
    pub stuck: Option<String>,
}

impl Facts {
    /// Reads the nano's lines; one it does not know is passed over.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let mut f = Self::default();
        for (word, rest) in text.lines().filter_map(|l| l.split_once(' ')) {
            let two = || rest.split_once(' ').map_or_else(|| (rest.to_string(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
            match word {
                "change" => {
                    let mut parts = rest.split('\t').map(str::to_string);
                    f.changes.push(std::array::from_fn(|_| parts.next().unwrap_or_default()));
                }
                "folder" => {
                    let (size, path) = two();
                    f.folder = size.parse().ok().map(|n| (n, path.into()));
                }
                "name" => {
                    let (place, rest) = two();
                    let (id, file) = rest.split_once(' ').map_or((rest.as_str(), None), |(id, file)| (id, Some(PathBuf::from(file))));
                    if let Some(place) = Place::parse(&place) {
                        f.names.push(Name { id: id.into(), place, file });
                    }
                }
                "left" => f.left.push(rest.into()),
                "node" => f.nodes.push(rest.into()),
                "app" => f.app = Some(two()),
                "hand" => f.hand = Some(two()),
                "backups" => f.backups = Some(rest.into()),
                "trouble" => f.stuck = Some(two().1),
                _ => {}
            }
        }
        f
    }

    /// Whether any backup of its names is on this computer.
    #[must_use]
    pub fn backed(&self) -> bool {
        self.names.iter().any(|n| n.place != Place::Nowhere)
    }
}

/// How the window ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Over {
    /// It closes: another opened, or the uninstaller waits for it.
    Leave,
    /// The app is gone, and this is still there.
    Gone(Arc<Facts>),
}

/// What the window knows of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// What each would take and leave.
    pub facts: Option<Arc<Facts>>,
    /// What runs now.
    pub doing: Option<Which>,
    /// What went wrong last: with which, the nano's code and what it is about.
    pub failed: Option<(Which, String, String)>,
    /// How often the settings were set back since the window opened.
    pub settled: u32,
    /// Set once this window has nothing left to show but this.
    pub over: Option<Over>,
}

impl View {
    /// Whether the window has let go of its home: it writes nothing into it any more.
    #[must_use]
    pub fn let_go(&self) -> bool {
        self.over.is_some() || matches!(self.doing, Some(Which::All | Which::App))
    }
}

/// The code of the nano's last `trouble` line and what it is about.
#[must_use]
pub fn trouble(said: &str) -> (String, String) {
    let line = said.lines().rev().find_map(|l| l.strip_prefix("trouble "));
    let (code, about) = line.map_or(("other", said.lines().last().unwrap_or_default()), |l| l.split_once(' ').unwrap_or((l, "")));
    (code.into(), about.into())
}

/// Runs `333-nano --home HOME WORDS --lines`: what it said, or its trouble.
///
/// # Errors
/// What went wrong, as the nano says it.
pub fn nano(nano: &Path, home: &Path, words: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(nano);
    cmd.arg("--home").arg(home).args(words).arg("--lines").stdin(Stdio::null());
    let done = output(os::no_window(&mut cmd)).map_err(|e| format!("trouble other {}: {e}", nano.display()))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if done.status.success() { Ok(text(&done.stdout)) } else { Err(text(&done.stderr)) }
}

/// Runs `cmd` for what it says. On Windows a node it starts again holds its pipes
/// open, so there its words come through files, outside the home.
fn output(cmd: &mut Command) -> std::io::Result<Output> {
    if cfg!(not(windows)) {
        return cmd.output();
    }
    let at = std::env::temp_dir();
    let files = ["out", "err"].map(|e| at.join(format!("333-standard-{}.{e}", std::process::id())));
    let [out, err] = &files;
    let status = cmd.stdout(std::fs::File::create(out)?).stderr(std::fs::File::create(err)?).status()?;
    let done = Output { status, stdout: std::fs::read(out)?, stderr: std::fs::read(err)? };
    for f in &files {
        let _ = std::fs::remove_file(f);
    }
    Ok(done)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_the_ones_a_person_types() {
        assert_eq!(Ask::Settings.words(), ["reset", "settings", "yes"]);
        assert_eq!(Ask::All { backups: true }.words(), ["reset", "all", "backups", "yes"]);
        assert_eq!(Ask::App { data: true, backups: true }.words(), ["uninstall", "data", "backups", "yes"]);
        assert_eq!(Ask::App { data: false, backups: true }.words(), ["uninstall", "yes"], "the backups go only with the home");
    }

    #[test]
    fn the_lines_of_the_nano_are_read() {
        let f = Facts::read(
            "app rpm\nnode /home/sun/other\nfolder 1200 /home/sun/my 333\nname computer 333a /home/sun/333-backups/333a.txt\nname none 333b\nleft /home/sun/my 333/a b.txt\nchange neighbours\t20\t8\nchange mod.update.auto\ton\t\nhand type sudo rm /x\nsomething new",
        );
        assert_eq!(f.app, Some(("rpm".into(), String::new())));
        assert_eq!(f.folder, Some((1200, "/home/sun/my 333".into())));
        assert_eq!((f.names.len(), f.names[0].place, f.names[1].place, f.backed()), (2, Place::Computer, Place::Nowhere, true));
        assert_eq!(f.names[0].file, Some("/home/sun/333-backups/333a.txt".into()));
        assert_eq!((f.left, f.nodes), (vec!["/home/sun/my 333/a b.txt".into()], vec!["/home/sun/other".into()]));
        assert_eq!(f.changes[1][1..], ["on", ""].map(String::from));
        assert_eq!(f.hand, Some(("type".into(), "sudo rm /x".into())));
    }

    #[test]
    fn a_trouble_is_a_code_and_what_it_is_about() {
        assert_eq!(trouble("trouble cancelled"), ("cancelled".into(), String::new()));
        assert_eq!(trouble("x\ntrouble stuck /a b: no"), ("stuck".into(), "/a b: no".into()));
        assert_eq!(trouble("Segmentation fault"), ("other".into(), "Segmentation fault".into()));
    }
}
