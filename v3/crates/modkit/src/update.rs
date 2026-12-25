//! Bringing an installed 333 Standard to a newer version (`spec/modules.md`,
//! section 8): which installer this computer takes, the checks an installer
//! passes before anything runs it, and what the module `update`, the window and
//! the program that installs keep and read of each other in the node's home.
//!
//! An installer is checked by the signed list every release carries already, the
//! list of its whole copy ([`crate::copy`]): it names each installer with its size
//! and three digests. [`Release::installer`] gives the very bytes it checked, so
//! who installs writes those bytes to a place of its own and never goes back to
//! the file they came from.

use crate::Registry;
use crate::app::App;
use crate::copy::{File, List, MAX_SIG, MAX_TEXT, SIG_NAME, TEXT_NAME};
use crate::keyset::KeySet;
use crate::manifest::newer;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// FROZEN: every installer of a release: its kind, the target it is for and its
/// name there. An installed app finds its next version by these names, and the signed
/// list holds them under `install/`. A release has the same files under names with the
/// version too, for a person who downloads one (`packages.yml`).
pub const INSTALLERS: [(Kind, &str, &str); 6] = [
    (Kind::Windows, "x86_64-windows", "333-Standard-windows-x86_64-setup.exe"),
    (Kind::Mac, "aarch64-macos", "333-Standard-macos-aarch64.dmg"),
    (Kind::Mac, "x86_64-macos", "333-Standard-macos-x86_64.dmg"),
    (Kind::Deb, "x86_64-linux", "333-standard_amd64.deb"),
    (Kind::Rpm, "x86_64-linux", "333-standard-x86_64.rpm"),
    (Kind::Arch, "x86_64-linux", "333-standard-x86_64.pkg.tar.zst"),
];

/// What the latest release made better, in the words a user reads, on a release
/// and (under `read/`) in its signed list.
pub const NEWS_NAME: &str = "333-news.txt";
/// The first line of [`NEWS_NAME`].
const NEWS_HEADER: &str = "333-news 1";
/// The most bytes the news may have.
pub const MAX_NEWS: u64 = 8 << 10;
/// The most lines of news a window shows.
pub const NEWS_LINES: usize = 3;

/// The program that installs, beside the app's own.
pub const PROGRAM: &str = "333-install";
/// The program of the app that opens plugins and runs what they bring, apart from
/// the window.
pub const PLUGIN: &str = "333-plugin";
/// The folder of the program that installs, on Linux.
pub const LINUX_DIR: &str = "/usr/lib/333";
/// Where it keeps what was installed, on Linux: written by root alone.
pub const LINUX_STORE: &str = "/var/lib/333-standard";
/// The file a package says its kind in, beside the modules it installs.
pub const PACKAGE: &str = "package";
/// Where pacman notes what is installed, a folder for each package.
pub const PACMAN: &str = "/var/lib/pacman/local";

/// How an app was installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An rpm package (Fedora, RHEL, openSUSE).
    Rpm,
    /// A deb package (Debian, Ubuntu).
    Deb,
    /// An Arch package.
    Arch,
    /// A macOS app.
    Mac,
    /// The Windows installer.
    Windows,
}

impl Kind {
    /// The word a package says it by ([`PACKAGE`]).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Rpm => "rpm",
            Self::Deb => "deb",
            Self::Arch => "arch",
            Self::Mac => "mac",
            Self::Windows => "windows",
        }
    }

    /// The Linux package that says `word`.
    #[must_use]
    pub fn of_package(word: &str) -> Option<Self> {
        [Self::Rpm, Self::Deb, Self::Arch].into_iter().find(|k| k.word() == word.trim())
    }

    /// The package installed in `dir` ([`LINUX_DIR`]), by what it says of itself.
    /// pacman writes the files of a package one by one, so a computer that goes off
    /// meanwhile can lack that word; what pacman noted in `pacman` tells it then.
    /// `None` for a package of somebody else.
    #[must_use]
    pub fn installed(dir: &Path, pacman: &Path) -> Option<Self> {
        let said = std::fs::read_to_string(dir.join(PACKAGE)).unwrap_or_default();
        Self::of_package(&said).or_else(|| {
            let ours = |(entry, whole): (PathBuf, bool)| {
                let files = std::fs::read_to_string(entry.join("files")).unwrap_or_default();
                !whole || files.lines().any(|l| l.strip_prefix("usr/lib/333/") == Some(PACKAGE))
            };
            noted_by_pacman(pacman).into_iter().any(ours).then_some(Self::Arch)
        })
    }

    /// The installer's name on a release, when there is one for `target`.
    #[must_use]
    pub fn file(self, target: &str) -> Option<&'static str> {
        INSTALLERS.iter().find(|(k, t, _)| *k == self && *t == target).map(|(_, _, n)| *n)
    }
}

/// What pacman noted of 333 Standard in `pacman`, and whether each entry is whole: it
/// makes the folder before it writes the package's files, and what is in it after.
#[must_use]
pub fn noted_by_pacman(pacman: &Path) -> Vec<(PathBuf, bool)> {
    let ours = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("333-standard-"));
    let all = std::fs::read_dir(pacman).into_iter().flatten().flatten().map(|e| e.path());
    all.filter(|p| ours(p)).map(|p| (p.clone(), ["desc", "files"].iter().all(|f| p.join(f).is_file()))).collect()
}

/// Who can bring the app to a newer version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Here {
    /// The app itself, with this kind of installer.
    Kind(Kind),
    /// The system's own software manager, whose package it came in.
    System,
    /// Nobody but its user: files somebody handed over, run as they lie.
    Handed,
    /// A macOS app run from its disk image, or from the hidden place macOS runs a
    /// downloaded app from: it has to be among the applications first.
    Move,
}

impl Here {
    /// The app that `nano` is part of; `None` for a node alone.
    #[must_use]
    pub fn of(nano: &Path) -> Option<Self> {
        App::of(nano).map(|a| Self::of_app(&a, Path::new("/run/ostree-booted").exists(), Path::new(PACMAN)))
    }

    /// `whole`: whether the system is one image that packages are not added to.
    fn of_app(app: &App, whole: bool, pacman: &Path) -> Self {
        let target = crate::target_here();
        let there = |k: Kind| if k.file(&target).is_some() { Self::Kind(k) } else { Self::Handed };
        if app.is_mac() {
            let root = app.root.to_string_lossy();
            return if root.starts_with("/Volumes/") || root.contains("/AppTranslocation/") { Self::Move } else { there(Kind::Mac) };
        }
        if app.is_flat() {
            // Inno Setup puts its uninstaller beside what it installed.
            let set_up = cfg!(windows) && app.root.join("unins000.exe").is_file();
            return if set_up { there(Kind::Windows) } else { Self::Handed };
        }
        match Kind::installed(&app.root.join("lib/333"), pacman) {
            Some(k) if !whole => there(k),
            _ => Self::System,
        }
    }
}

/// Why a file is not installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The list is not signed by every release key.
    Unsigned,
    /// The release is not newer than what is installed: its version.
    Older(String),
    /// The list was made before one this computer saw already.
    Replayed,
    /// The release has no installer for this system.
    NoInstaller,
    /// The file is not the one the signed list names.
    Changed(String),
    /// A file could not be read or written.
    Files(String),
}

impl Refused {
    /// The word a window knows it by, and what it is about.
    #[must_use]
    pub fn code(&self) -> (&'static str, String) {
        match self {
            Self::Unsigned => ("unsigned", String::new()),
            Self::Older(v) => ("older", v.clone()),
            Self::Replayed => ("replayed", String::new()),
            Self::NoInstaller => ("no-installer", String::new()),
            Self::Changed(f) => ("changed", f.clone()),
            Self::Files(why) => ("files", why.clone()),
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsigned => write!(f, "its list of files is not signed by 333's release keys"),
            Self::Older(v) => write!(f, "{v} is not newer than the 333 installed here"),
            Self::Replayed => write!(f, "its list is older than one this computer already saw"),
            Self::NoInstaller => write!(f, "it has no installer for this system"),
            Self::Changed(n) => write!(f, "{n} is not the file 333 released"),
            Self::Files(why) => write!(f, "{why}"),
        }
    }
}

/// Reads the file at `path`, at most `max` bytes: a plain file, followed through
/// no link.
fn read(path: &Path, max: u64) -> Result<Vec<u8>, Refused> {
    let at = |e: std::io::Error| Refused::Files(format!("{}: {e}", path.display()));
    if !std::fs::symlink_metadata(path).map_err(at)?.is_file() {
        return Err(Refused::Files(format!("{}: not a file", path.display())));
    }
    let mut out = Vec::new();
    std::fs::File::open(path).map_err(at)?.take(max.saturating_add(1)).read_to_end(&mut out).map_err(at)?;
    if out.len() as u64 > max { Err(Refused::Changed(name_of(path))) } else { Ok(out) }
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The signed list of a release and the installer of one system in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The list.
    pub list: List,
    /// The installer's line in it.
    pub file: File,
    /// The list's exact bytes and its signatures.
    pub signed: [Vec<u8>; 2],
}

impl Release {
    /// Reads a list only when every key of `keys` signed it and it names the
    /// installer of `kind` for `target`.
    ///
    /// # Errors
    /// [`Refused::Unsigned`] or [`Refused::NoInstaller`].
    pub fn of(text: Vec<u8>, sig: Vec<u8>, kind: Kind, target: &str, keys: &KeySet) -> Result<Self, Refused> {
        let list = List::signed(&text, &sig, keys).ok_or(Refused::Unsigned)?;
        let path = format!("install/{}", kind.file(target).ok_or(Refused::NoInstaller)?);
        let file = list.files.iter().find(|f| f.path == path).cloned().ok_or(Refused::NoInstaller)?;
        Ok(Self { list, file, signed: [text, sig] })
    }

    /// [`Self::of`] the two files in the folder `dir`.
    ///
    /// # Errors
    /// Also when they cannot be read.
    pub fn read(dir: &Path, kind: Kind, target: &str, keys: &KeySet) -> Result<Self, Refused> {
        Self::of(read(&dir.join(TEXT_NAME), MAX_TEXT)?, read(&dir.join(SIG_NAME), MAX_SIG)?, kind, target, keys)
    }

    /// The installer's file name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.file.path.rsplit('/').next().unwrap_or_default()
    }

    /// Refuses a release that would not bring this computer forward: one no newer
    /// than `version`, or one whose list was made before `seen`, the newest list
    /// this computer knows.
    ///
    /// # Errors
    /// [`Refused::Older`] or [`Refused::Replayed`].
    pub fn forward(&self, version: &str, seen: u64) -> Result<(), Refused> {
        if !newer(&self.list.version, version) {
            return Err(Refused::Older(self.list.version.clone()));
        }
        if self.list.issued < seen { Err(Refused::Replayed) } else { Ok(()) }
    }

    /// The bytes of the installer in the folder `dir`, once they are the ones the
    /// signed list names: what is returned is what was checked, whatever becomes
    /// of the file afterwards.
    ///
    /// # Errors
    /// [`Refused::Changed`], or when it cannot be read.
    pub fn installer(&self, dir: &Path) -> Result<Vec<u8>, Refused> {
        let bytes = read(&dir.join(self.name()), self.file.size)?;
        if self.file.matches(&bytes) { Ok(bytes) } else { Err(Refused::Changed(self.name().into())) }
    }
}

/// The lines of news the signed `list` vouches for, as `(language, line)`.
#[must_use]
pub fn news_of(list: &List, bytes: &[u8]) -> Vec<(String, String)> {
    let ours = list.files.iter().any(|f| f.path == format!("read/{NEWS_NAME}") && f.matches(bytes));
    std::str::from_utf8(bytes).ok().filter(|_| ours).and_then(|t| news(t, &list.version)).unwrap_or_default()
}

/// Reads the news of `version`; `None` when it is of another or malformed. Lines
/// are `en WORDS` and `ko WORDS`, at most [`NEWS_LINES`] of each.
#[must_use]
pub fn news(text: &str, version: &str) -> Option<Vec<(String, String)>> {
    let mut lines = text.lines();
    if lines.next()? != NEWS_HEADER || lines.next()?.strip_prefix("version ")? != version {
        return None;
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for l in lines.filter(|l| !l.is_empty()) {
        let (lang, words) = l.split_once(' ').filter(|(l, w)| ["en", "ko"].contains(l) && !w.trim().is_empty() && !w.contains(char::is_control))?;
        if out.iter().filter(|(l, _)| l == lang).count() < NEWS_LINES {
            out.push((lang.into(), words.trim().into()));
        }
    }
    Some(out)
}

/// A newer version found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The version.
    pub version: String,
    /// When its list was made.
    pub issued: u64,
    /// The bytes of its installer for this computer; 0 when this app cannot
    /// install it itself.
    pub size: u64,
    /// What it made better, by language.
    pub news: Vec<(String, String)>,
}

/// What the last look for a newer version found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// When it last asked and got an answer (Unix seconds), 0 for never.
    pub checked: u64,
    /// When the newest list seen was made: an older one is passed over.
    pub seen: u64,
    /// Why the last look got no answer: a word and what it is about.
    pub trouble: Option<(String, String)>,
    /// The newer version, if there is one.
    pub found: Option<Found>,
}

/// The file a window holds locked in its home while it is open.
pub const WINDOW: &str = "standard-window";

/// Whether a window is open on the home `home`.
#[must_use]
pub fn window_open(home: &Path) -> bool {
    std::fs::File::open(home.join(WINDOW)).is_ok_and(|f| f.try_lock().is_err())
}

/// What the parts of an app say to each other in a file of [`dir`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// The version the user was told of outside the window.
    Told,
    /// The version the user put off, or went back from.
    Later,
    /// What became of the last update, for the window that opens after it:
    /// `new VERSION`, `back VERSION`, `gone-back VERSION` or `trouble CODE ABOUT`.
    After,
    /// Written by a window started after an update once it shows itself.
    Opened,
}

impl Note {
    const fn name(self) -> &'static str {
        match self {
            Self::Told => "told",
            Self::Later => "later",
            Self::After => "after",
            Self::Opened => "opened",
        }
    }

    /// Its file in `home`.
    #[must_use]
    pub fn path(self, home: &Path) -> PathBuf {
        dir(home).join(self.name())
    }

    /// What it says; `None` when it was not written.
    #[must_use]
    pub fn read(self, home: &Path) -> Option<String> {
        std::fs::read_to_string(self.path(home)).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
    }

    /// Writes it.
    ///
    /// # Errors
    /// When the folder cannot be written.
    pub fn write(self, home: &Path, text: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(dir(home))?;
        crate::installed::replace(&self.path(home), format!("{text}\n").as_bytes())
    }

    /// Takes it away.
    pub fn clear(self, home: &Path) {
        let _ = std::fs::remove_file(self.path(home));
    }
}

/// The folder in `home` for updating the app: the state, the notes, and a folder
/// named after each version whose installer is here.
#[must_use]
pub fn dir(home: &Path) -> PathBuf {
    Registry::of_home(home).data("update").join("app")
}

/// The folder of the installer of `version`, with its signed list.
#[must_use]
pub fn version_dir(home: &Path, version: &str) -> PathBuf {
    dir(home).join(version)
}

impl State {
    /// Reads the state of `home`; empty when nobody looked yet.
    #[must_use]
    pub fn load(home: &Path) -> Self {
        Self::parse(&std::fs::read_to_string(dir(home).join("state")).unwrap_or_default())
    }

    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for l in text.lines() {
            match l.split_once(' ') {
                Some(("checked", v)) => s.checked = v.parse().unwrap_or(0),
                Some(("seen", v)) => s.seen = v.parse().unwrap_or(0),
                Some(("trouble", v)) => {
                    let (code, about) = v.split_once(' ').unwrap_or((v, ""));
                    s.trouble = Some((code.into(), about.into()));
                }
                Some(("found", v)) => {
                    let mut w = v.split(' ');
                    if let (Some(version), Some(issued), Some(size)) =
                        (w.next().filter(|v| List::versioned(v)), w.next().and_then(|n| n.parse().ok()), w.next().and_then(|n| n.parse().ok()))
                    {
                        s.found = Some(Found { version: version.into(), issued, size, news: Vec::new() });
                    }
                }
                Some(("news", v)) => {
                    if let (Some(f), Some((lang, line))) = (s.found.as_mut(), v.split_once(' ')) {
                        f.news.push((lang.into(), line.into()));
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let one = |t: &str| t.replace(['\n', '\r'], " ");
        let mut out = format!("checked {}\nseen {}\n", self.checked, self.seen);
        if let Some((code, about)) = &self.trouble {
            out.push_str(&format!("trouble {code} {}\n", one(about)));
        }
        if let Some(f) = &self.found {
            out.push_str(&format!("found {} {} {}\n", f.version, f.issued, f.size));
            for (lang, line) in &f.news {
                out.push_str(&format!("news {lang} {}\n", one(line)));
            }
        }
        out
    }

    /// Writes the state into `home`.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn save(&self, home: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir(home))?;
        crate::installed::replace(&dir(home).join("state"), self.text().as_bytes())
    }

    /// The version found, when it is newer than `version`, the one that runs.
    #[must_use]
    pub fn newer_than(&self, version: &str) -> Option<&Found> {
        self.found.as_ref().filter(|f| newer(&f.version, version))
    }
}

/// The versions whose installers lie in `home`, newest first.
#[must_use]
pub fn kept(home: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir(home))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join(TEXT_NAME).is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|v| List::versioned(v))
        .collect();
    out.sort_by(|a, b| if newer(a, b) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater });
    out
}

/// The version an app of `version`, installed by `kind`, can go back to.
#[must_use]
pub fn previous(home: &Path, kind: Kind, version: &str) -> Option<String> {
    match kind {
        // Root keeps it, so nobody else can change what is put back.
        Kind::Rpm | Kind::Deb | Kind::Arch => previous_in(Path::new(LINUX_STORE), version),
        Kind::Mac | Kind::Windows => kept(home).into_iter().find(|v| newer(version, v)),
    }
}

/// The version in the folder `previous` of `store`, when it is before `version`.
#[must_use]
pub fn previous_in(store: &Path, version: &str) -> Option<String> {
    let text = std::fs::read_to_string(store.join("previous").join(TEXT_NAME)).ok()?;
    List::parse(&text).map(|l| l.version).filter(|v| newer(version, v))
}

/// The `trouble` line of a program that failed, else its last words as one.
#[must_use]
pub fn trouble(done: &Output) -> String {
    let said = String::from_utf8_lossy(&done.stderr).replace('\r', "\n");
    let line = said.lines().rev().find_map(|l| l.find("trouble ").and_then(|at| l.get(at..)));
    // AppleScript puts the exit status after what it was told.
    line.map_or_else(
        || format!("trouble other {}", said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim()),
        |l| l.trim_end().trim_end_matches(" (1)").to_string(),
    )
}

/// Runs `/usr/lib/333/<name> WORDS` as root, once the system's own window has
/// asked who may: `update` for `333-install put`, which installs only what 333
/// signed, `remove` for `333-install remove`.
///
/// # Errors
/// `trouble CODE ABOUT` ([`trouble`]): `cancelled` where who was asked said no, and
/// `no-agent COMMAND` where no window can ask: what a person types instead.
pub fn as_root(name: &str, words: &[&std::ffi::OsStr]) -> Result<(), String> {
    let program = Path::new(LINUX_DIR).join(name);
    // What a person types where no such window can open.
    let by_hand = || {
        let quoted = |w: &std::ffi::OsStr| {
            let w = w.to_string_lossy();
            if w.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)) { w.into_owned() } else { format!("'{}'", w.replace('\'', "'\\''")) }
        };
        let words: Vec<String> = words.iter().map(|w| quoted(w)).collect();
        format!("trouble no-agent sudo {} {}", program.display(), words.join(" ")).trim_end().to_string()
    };
    let mut c = Command::new("/usr/bin/pkexec");
    c.arg("--disable-internal-agent").arg(&program).args(words).stdin(Stdio::null());
    let Ok(done) = c.output() else { return Err(by_hand()) };
    match done.status.code() {
        Some(0) => Ok(()),
        Some(126) => Err("trouble cancelled".into()),
        Some(127) => Err(by_hand()),
        _ => Err(trouble(&done)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_crypto::Seed;

    const TARGET: &str = "x86_64-linux";

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("n333-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_release_reads_only_signed_and_its_installer_only_whole() {
        let d = folder("release");
        let seed = Seed::from_bytes([7; 32]);
        let keys = KeySet::of_seed(&seed).unwrap();
        let news_text = b"333-news 1\nversion 0.333.3\nen Better\nko \xEC\x83\x88\xEB\xA1\x9C\n";
        let files = vec![File::of("install/333-standard-x86_64.rpm", b"rpm bytes"), File::of("read/333-news.txt", news_text)];
        let text = List { version: "0.333.3".into(), issued: 50, files }.text();
        let sig = crate::keyset::sign(&seed, text.as_bytes(), [1; 32], 0).unwrap();
        std::fs::write(d.join(TEXT_NAME), &text).unwrap();
        std::fs::write(d.join(SIG_NAME), &sig).unwrap();
        std::fs::write(d.join("333-standard-x86_64.rpm"), b"rpm bytes").unwrap();

        let r = Release::read(&d, Kind::Rpm, TARGET, &keys).unwrap();
        assert_eq!(r.installer(&d).unwrap(), b"rpm bytes");
        assert_eq!(news_of(&r.list, news_text), [("en".to_string(), "Better".to_string()), ("ko".to_string(), "새로".to_string())]);
        assert!(news_of(&r.list, b"333-news 1\nversion 0.333.3\nen Worse\n").is_empty(), "news the list does not name");
        assert_eq!(Release::read(&d, Kind::Deb, TARGET, &keys), Err(Refused::NoInstaller), "a system the list has nothing for");

        assert_eq!(r.forward("0.333.2", 50), Ok(()));
        assert_eq!(r.forward("0.333.3", 0), Err(Refused::Older("0.333.3".into())));
        assert_eq!(r.forward("0.333.10", 0), Err(Refused::Older("0.333.3".into())));
        assert_eq!(r.forward("0.333.2", 51), Err(Refused::Replayed));

        for bad in [&b"rpm byte"[..], b"rpm bytes!", b"rpm bytez", b""] {
            std::fs::write(d.join("333-standard-x86_64.rpm"), bad).unwrap();
            assert_eq!(r.installer(&d), Err(Refused::Changed("333-standard-x86_64.rpm".into())), "{bad:?}");
        }
        std::fs::write(d.join(TEXT_NAME), text.replace("issued 50", "issued 51")).unwrap();
        assert_eq!(Release::read(&d, Kind::Rpm, TARGET, &keys), Err(Refused::Unsigned));
        std::fs::write(d.join(TEXT_NAME), &text).unwrap();
        let other = KeySet::of_seed(&Seed::from_bytes([8; 32])).unwrap();
        assert_eq!(Release::read(&d, Kind::Rpm, TARGET, &other), Err(Refused::Unsigned));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_state_and_notes_read_back() {
        let home = folder("state");
        assert_eq!(State::load(&home), State::default());
        let s = State {
            checked: 5,
            seen: 9,
            trouble: Some(("offline".into(), "x: no connection".into())),
            found: Some(Found { version: "0.333.3".into(), issued: 9, size: 33, news: vec![("ko".into(), "더 빨라짐".into())] }),
        };
        s.save(&home).unwrap();
        assert_eq!(State::load(&home), s);
        assert!(s.newer_than("0.333.2").is_some() && s.newer_than("0.333.3").is_none());
        assert_eq!(Note::Later.read(&home), None);
        Note::Later.write(&home, "0.333.3").unwrap();
        assert_eq!(Note::Later.read(&home).as_deref(), Some("0.333.3"));
        Note::Later.clear(&home);
        assert_eq!(Note::Later.read(&home), None);
        for v in ["0.333.2", "0.333.10", "0.333.9"] {
            std::fs::create_dir_all(version_dir(&home, v)).unwrap();
            std::fs::write(version_dir(&home, v).join(TEXT_NAME), "").unwrap();
        }
        assert_eq!(kept(&home), ["0.333.10", "0.333.9", "0.333.2"]);
        assert_eq!(previous(&home, Kind::Windows, "0.333.10").as_deref(), Some("0.333.9"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn news_is_of_its_version_and_plain() {
        assert!(news("333-news 1\nversion 0.333.3\nen A\nen B\nen C\nen D\n", "0.333.3").is_some_and(|n| n.len() == NEWS_LINES));
        for bad in ["", "333-news 1\nversion 0.333.2\nen A\n", "333-news 1\nversion 0.333.3\nfr A\n", "333-news 1\nversion 0.333.3\nen \x1b[2J\n"] {
            assert_eq!(news(bad, "0.333.3"), None, "{bad:?}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_package_says_who_updates_it() {
        let d = folder("here");
        let (bin, lib) = (d.join("usr/bin"), d.join("usr/lib/333"));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(lib.join("modules")).unwrap();
        for p in ["333-standard", "333-nano"] {
            std::fs::write(bin.join(p), "").unwrap();
        }
        std::fs::write(lib.join("modules").join(crate::manifest::TEXT_NAME), "").unwrap();
        let app = App::of(&bin.join("333-nano")).unwrap();
        let noted = d.join("pacman");
        let entry = noted.join("333-standard-0.333.3-1");
        assert_eq!(Here::of_app(&app, false, &noted), Here::System, "a package that says nothing is somebody else's");
        std::fs::create_dir_all(&entry).unwrap();
        assert_eq!(Kind::installed(&lib, &noted), Some(Kind::Arch), "pacman was cut off before it wrote that word");
        std::fs::write(entry.join("desc"), "").unwrap();
        std::fs::write(entry.join("files"), "%FILES%\nusr/bin/333-nano\n").unwrap();
        assert_eq!(Kind::installed(&lib, &noted), None, "somebody else's, whole");
        std::fs::write(entry.join("files"), "%FILES%\nusr/lib/333/package\n").unwrap();
        assert_eq!(Kind::installed(&lib, &noted), Some(Kind::Arch), "333's, and the word is lost");
        std::fs::write(lib.join(PACKAGE), "deb\n").unwrap();
        let wanted = if crate::target_here() == TARGET { Here::Kind(Kind::Deb) } else { Here::Handed };
        assert_eq!(Here::of_app(&app, false, &noted), wanted);
        assert_eq!(Here::of_app(&app, true, &noted), Here::System, "an image-based system takes no package");
        assert_eq!(Here::of_app(&App::of_folder(&d, TARGET), false, &noted), Here::Handed);
        assert_eq!(Here::of(Path::new("/nowhere/333-nano")), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_program_of_the_installation_that_failed_says_why() {
        let failed = |stderr: &str| {
            #[cfg(unix)]
            let status = std::os::unix::process::ExitStatusExt::from_raw(256);
            #[cfg(windows)]
            let status = std::os::windows::process::ExitStatusExt::from_raw(1);
            trouble(&Output { status, stdout: Vec::new(), stderr: stderr.into() })
        };
        assert_eq!(failed("Nothing was installed: x.\ntrouble changed 333.rpm\n"), "trouble changed 333.rpm");
        assert_eq!(failed("0:211: execution error: Nothing.\rtrouble unsigned (1)\n"), "trouble unsigned");
        assert_eq!(failed("Segmentation fault\n"), "trouble other Segmentation fault");
    }
}
