//! A newer 333 Standard, for the app this node is part of (`spec/modules.md`,
//! section 8): asks each source for its newest signed list, notes what it found
//! for the window, and brings the installer of a newer version here, with the one
//! of the version that runs, to go back to. It installs nothing: `333-install`
//! does, once the user, or their choice to have it done by itself, says so.

use crate::check;
use n333_fetch::release::{pair, pinned, watched};
use n333_fetch::{Held, UNREACHED, Via, read};
use n333_modkit::copy::{List, SIG_NAME, TEXT_NAME};
use n333_modkit::keyset::KeySet;
use n333_modkit::update::{Found, Here, Kind, LINUX_STORE, MAX_NEWS, NEWS_NAME, Note, Refused, Release, State, dir, kept, news_of, version_dir};
use n333_modkit::{Registry, manifest::newer};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// What went wrong: a word the window knows it by, and what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Trouble(pub &'static str, pub String);

impl Trouble {
    /// A download that did not finish.
    pub(crate) fn download(why: &str) -> Self {
        let full = ["(os error 28)", "(os error 112)"].iter().any(|e| why.contains(e));
        Self(
            if full {
                "room"
            } else if why.contains(UNREACHED) {
                "offline"
            } else {
                "download"
            },
            why.into(),
        )
    }

    /// This trouble of one source, then `next` of another: that something came and was
    /// not 333's says more than that the next source did not answer.
    pub(crate) fn then(self, next: Self) -> Self {
        if matches!(self.0, "unsigned" | "changed" | "replayed") && matches!(next.0, "offline" | "download") { self } else { next }
    }

    pub(crate) fn line(&self) -> String {
        format!("trouble {} {}", self.0, self.1.replace('\n', " ")).trim_end().to_string()
    }
}

impl Trouble {
    /// The sentence for one that was noted as `code` and `about`.
    pub(crate) fn line_of(code: &str, about: &str) -> String {
        const CODES: [&str; 9] = ["offline", "room", "download", "held", "unsigned", "changed", "replayed", "key", "none"];
        CODES.iter().find(|c| **c == code).map_or_else(|| format!("{code} {about}"), |c| Self(c, about.into()).to_string())
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            "offline" => write!(f, "The internet could not be reached ({}).", self.1),
            "room" => write!(f, "This computer has no room for the download ({}).", self.1),
            "download" => write!(f, "It could not be downloaded: {}. Running it again goes on from where it stopped.", self.1),
            "held" => write!(f, "Nothing was asked: {}.", self.1),
            "newest" => write!(f, "This is the newest version."),
            "system" => write!(f, "This 333 came from the system's own software manager, which brings it to a newer version."),
            "handed" => write!(f, "This 333 was handed over as files, not installed. Install it from {}", self.1),
            "move" => write!(f, "Move 333 Standard to the Applications folder first."),
            "no-app" => write!(f, "This is a node alone. Bring it to a newer version with: 333-nano update"),
            "busy" => write!(f, "Another download is under way."),
            "none" => write!(f, "There is no plugin {} here.", self.1),
            "file" => write!(f, "{} has no address for newer versions: it is updated with a file its maker gives, in 333 Standard.", self.1),
            "newest-plugin" => write!(f, "{} is the newest version.", self.1),
            "key" => write!(f, "What came is not signed by the maker of the plugin here ({}). Nothing was changed.", self.1),
            "older" => write!(f, "What came is older than the version here ({}). Nothing was changed.", self.1),
            "no-before" => write!(f, "There is no version of {} to go back to.", self.1),
            "unsigned" => write!(f, "What came is not signed by its maker ({}).", self.1),
            "changed" => write!(f, "What came is not the file that was signed ({}).", self.1),
            "replayed" => write!(f, "An older list came than one seen before ({}).", self.1),
            _ => write!(f, "{}", self.1),
        }
    }
}

impl From<Refused> for Trouble {
    fn from(r: Refused) -> Self {
        let (code, about) = r.code();
        Self(code, about)
    }
}

impl From<Held> for Trouble {
    fn from(h: Held) -> Self {
        Self("held", h.to_string())
    }
}

/// What the sources gave: the newest list and where it came from.
pub(crate) type Asked = Result<(List, String), Trouble>;

/// The app of one home.
pub(crate) struct AppUpdate {
    pub home: PathBuf,
    pub keys: KeySet,
    /// The version that runs.
    pub version: String,
    pub here: Here,
    pub target: String,
    /// What the user set, else the official source.
    pub bases: Vec<String>,
    /// Whether to write `at DONE TOTAL` lines.
    pub lines: bool,
}

/// The sources for the app of `home`: the user's mirrors, then the official one
/// unless they turned it off.
pub(crate) fn bases(home: &Path) -> Vec<String> {
    let settings = std::fs::read_to_string(home.join("settings")).unwrap_or_default();
    let web = |u: &&str| u.starts_with("https://") || u.starts_with("http://");
    let mut out: Vec<String> = settings.lines().filter_map(|l| l.strip_prefix("mod.update.mirror ")).map(str::trim).filter(web).map(str::to_string).collect();
    if !Registry::of_home(home).official_off() {
        out.push(n333_modkit::OFFICIAL_URL.to_string());
    }
    out
}

impl AppUpdate {
    /// The kind of installer this app takes.
    fn kind(&self) -> Result<Kind, Trouble> {
        match self.here {
            Here::Kind(k) => Ok(k),
            Here::System => Err(Trouble("system", String::new())),
            Here::Handed => Err(Trouble("handed", "https://github.com/needmoretruth/333/releases/latest".into())),
            Here::Move => Err(Trouble("move", String::new())),
        }
    }

    /// Asks every source for its newest list, made no earlier than one already seen:
    /// the list and the source it came from. One question for the app and the plugins.
    ///
    /// # Errors
    /// When no source gave a list the release keys signed.
    pub(crate) fn ask(&self, via: &Result<Via, Held>) -> Asked {
        self.newest(via.clone()?, State::load(&self.home).seen)
    }

    /// Asks, and notes what came of it: the state it left.
    ///
    /// # Errors
    /// When nothing could be asked.
    #[cfg(test)]
    pub(crate) fn look(&self, via: Result<Via, Held>) -> Result<State, Trouble> {
        self.note(&self.ask(&via), via)
    }

    /// Notes what the sources said ([`Self::ask`]) of the app: the state it left.
    ///
    /// # Errors
    /// When they gave no list; that is noted too.
    pub(crate) fn note(&self, asked: &Asked, via: Result<Via, Held>) -> Result<State, Trouble> {
        let mut state = State::load(&self.home);
        let got = via.map_err(Trouble::from).and_then(|via| asked.as_ref().map(|(list, base)| (list, base, via)).map_err(Trouble::clone));
        let (list, base, via) = match got {
            Ok(g) => g,
            Err(t) => {
                state.trouble = Some((t.0.into(), t.1.clone()));
                let _ = state.save(&self.home);
                return Err(t);
            }
        };
        let had = state.found.take().filter(|f| f.version == list.version && !f.news.is_empty());
        state.checked = UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
        state.seen = state.seen.max(list.issued);
        state.trouble = None;
        if newer(&list.version, &self.version) {
            let news = had.map_or_else(|| self.news(list, base, via), |f| f.news);
            let name = self.kind().ok().and_then(|k| k.file(&self.target)).map(|n| format!("install/{n}"));
            let size = list.files.iter().find(|f| Some(&f.path) == name.as_ref()).map_or(0, |f| f.size);
            state.found = Some(Found { version: list.version.clone(), issued: list.issued, size, news });
        } else {
            // What the version that runs made better stays known: its window says it
            // once, after the update.
            state.found = had.filter(|f| f.version == self.version);
        }
        state.save(&self.home).map_err(|e| Trouble("files", e.to_string()))?;
        self.tidy(&state);
        Ok(state)
    }

    /// The newest list among the sources, made no earlier than `seen`, and its source.
    fn newest(&self, via: Via, seen: u64) -> Result<(List, String), Trouble> {
        let dir = dir(&self.home);
        std::fs::create_dir_all(&dir).map_err(|e| Trouble("files", format!("{}: {e}", dir.display())))?;
        let mut best: Option<(List, String)> = None;
        let mut why = Trouble("download", "no source is set".into());
        for base in &self.bases {
            let base = base.trim_end_matches('/');
            match pair(base, [TEXT_NAME, SIG_NAME], via, &dir) {
                Ok([text, sig]) => match List::signed(&text, &sig, &self.keys) {
                    Some(l) if l.issued < seen => why = Trouble("replayed", base.into()),
                    Some(l) if best.as_ref().is_none_or(|(b, _)| b.issued < l.issued) => best = Some((l, base.into())),
                    Some(_) => {}
                    None => why = Trouble("unsigned", base.into()),
                },
                Err(e) => why = why.then(Trouble::download(&e)),
            }
        }
        best.ok_or(why)
    }

    /// What the release of `list` made better, as far as its signed list vouches.
    fn news(&self, list: &List, base: &str, via: Via) -> Vec<(String, String)> {
        let scratch = dir(&self.home).join("news.part");
        let got = read(&format!("{}/{NEWS_NAME}", pinned(base, &list.version)), via, MAX_NEWS, &scratch);
        let _ = std::fs::remove_file(&scratch);
        got.map(|b| news_of(list, &b)).unwrap_or_default()
    }

    /// Lets go of installers nobody will need: all but those of the version found,
    /// the one that runs and the one before it.
    fn tidy(&self, state: &State) {
        let here = kept(&self.home);
        let before = here.iter().find(|v| newer(&self.version, v));
        let found = state.newer_than(&self.version).map(|f| &f.version);
        for v in &here {
            if *v != self.version && Some(v) != before && Some(v) != found {
                let _ = std::fs::remove_dir_all(version_dir(&self.home, v));
            }
        }
    }

    /// Brings the installer of the version found here, and the one of the version
    /// that runs unless it is kept already. Their versions; the second is `None`
    /// when it could not be had: the update is not held up by it.
    ///
    /// # Errors
    /// When there is nothing newer, or it could not be brought whole.
    pub(crate) fn get(&self, via: Result<Via, Held>) -> Result<(String, Option<String>), Trouble> {
        let kind = self.kind()?;
        let folder = dir(&self.home);
        std::fs::create_dir_all(&folder).map_err(|e| Trouble("files", format!("{}: {e}", folder.display())))?;
        let lock = std::fs::File::options().write(true).create(true).truncate(false).open(folder.join("lock"));
        let lock = lock.map_err(|e| Trouble("files", e.to_string()))?;
        lock.try_lock().map_err(|_| Trouble("busy", String::new()))?;
        let mut state = State::load(&self.home);
        let ready = |v: &str| self.ready(kind, v);
        let found = state.newer_than(&self.version).cloned();
        // Here already: nothing has to leave this computer.
        if let Some(f) = found.as_ref().filter(|f| ready(&f.version).is_some() && self.old_kept(kind)) {
            return Ok((f.version.clone(), Some(self.version.clone())));
        }
        let via = via?;
        if found.is_none() {
            state = self.note(&self.ask(&Ok(via)), Ok(via))?;
        }
        let found = state.newer_than(&self.version).ok_or(Trouble("newest", self.version.clone()))?;
        let new = self.list_of(kind, &found.version, via)?;
        new.forward(&self.version, state.seen)?;
        let old = if self.old_kept(kind) { None } else { self.list_of(kind, &self.version, via).ok() };
        let total = new.file.size + old.as_ref().map_or(0, |o| o.file.size);
        self.bring(&new, via, 0, total)?;
        let old = match old {
            Some(o) => self.bring(&o, via, new.file.size, total).is_ok(),
            None => self.old_kept(kind),
        };
        Ok((new.list.version.clone(), old.then(|| self.version.clone())))
    }

    /// The release `version` whose checked installer is here.
    fn ready(&self, kind: Kind, version: &str) -> Option<Release> {
        let dir = version_dir(&self.home, version);
        Release::read(&dir, kind, &self.target, &self.keys).ok().filter(|r| r.list.version == version && r.installer(&dir).is_ok())
    }

    /// Whether the installer of the version that runs is kept: by root on Linux,
    /// once 333 put it in itself, else here.
    fn old_kept(&self, kind: Kind) -> bool {
        let by_root = || std::fs::read_to_string(Path::new(LINUX_STORE).join("current").join(TEXT_NAME)).ok();
        let linux = matches!(kind, Kind::Rpm | Kind::Deb | Kind::Arch);
        (linux && by_root().and_then(|t| List::parse(&t)).is_some_and(|l| l.version == self.version)) || self.ready(kind, &self.version).is_some()
    }

    /// Brings the signed list of release `version` into its folder.
    fn list_of(&self, kind: Kind, version: &str, via: Via) -> Result<Release, Trouble> {
        let dir = version_dir(&self.home, version);
        if let Ok(r) = Release::read(&dir, kind, &self.target, &self.keys)
            && r.list.version == version
        {
            return Ok(r);
        }
        std::fs::create_dir_all(&dir).map_err(|e| Trouble("files", format!("{}: {e}", dir.display())))?;
        let mut why = Trouble("download", "no source is set".into());
        for base in &self.bases {
            match pair(&pinned(base, version), [TEXT_NAME, SIG_NAME], via, &dir) {
                Ok([text, sig]) => match Release::of(text, sig, kind, &self.target, &self.keys) {
                    Ok(r) if r.list.version == version => {
                        let put = |n: &str, b: &[u8]| n333_modkit::installed::replace(&dir.join(n), b).map_err(|e| Trouble("files", e.to_string()));
                        put(SIG_NAME, &r.signed[1])?;
                        put(TEXT_NAME, &r.signed[0])?;
                        return Ok(r);
                    }
                    // A mirror that carries another release now.
                    Ok(_) => {}
                    Err(e) => why = e.into(),
                },
                Err(e) => why = why.then(Trouble::download(&e)),
            }
        }
        Err(why)
    }

    /// Brings the installer of `r` into its folder, saying how far it is of `total`,
    /// `before` of which came earlier.
    fn bring(&self, r: &Release, via: Via, before: u64, total: u64) -> Result<(), Trouble> {
        let dir = version_dir(&self.home, &r.list.version);
        let part = dir.join(format!("{}.part", r.name()));
        let bases: Vec<String> = self.bases.iter().map(|b| pinned(b, &r.list.version)).collect();
        let mut errors = Vec::new();
        let say = |have: u64| {
            if self.lines {
                let _ = writeln!(std::io::stdout(), "at {} {total}", (before + have).min(total));
            }
        };
        let now = || std::fs::metadata(&part).map_or(0, |m| m.len());
        let came = watched(now, say, || check::bring(&dir, r.name(), r.file.size, &|b| r.file.matches(b), &bases, via, &mut errors));
        if came {
            say(r.file.size);
            return Ok(());
        }
        let why = |e: &String| if e.contains("not the file") { Trouble("changed", r.name().into()) } else { Trouble::download(e) };
        Err(errors.iter().map(why).reduce(Trouble::then).unwrap_or_else(|| Trouble::download("no source is set")))
    }

    /// What a look by itself, beside a running node, comes to: whether the user is to
    /// be told of the version it found, or it installs itself, as they chose; and what
    /// the node shows of it.
    pub(crate) fn after(&self, state: &State, via: Result<Via, Held>, by_itself: bool) -> Option<(Then, String)> {
        let f = state.newer_than(&self.version)?;
        let said = |n: Note| n.read(&self.home).as_deref() == Some(f.version.as_str());
        let then = if said(Note::Later) {
            Then::Nothing
        } else if by_itself && matches!(self.here, Here::Kind(_)) && self.get(via).is_ok() {
            Then::Install
        } else if said(Note::Told) {
            Then::Nothing
        } else {
            Then::Tell
        };
        Some((then, format!("333 Standard {} is out; open 333 Standard to install it", f.version)))
    }
}

/// What a version that was found is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Then {
    /// Its user knows of it.
    Nothing,
    /// They are to be told.
    Tell,
    /// It installs itself.
    Install,
}
