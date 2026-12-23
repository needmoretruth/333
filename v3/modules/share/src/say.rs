//! What the module says: sentences for a person at a terminal, or, with
//! `--lines`, one `key value` line each for a window that says them in its own
//! language.

use std::io::IsTerminal;
use std::io::Write as _;
use std::path::PathBuf;

/// Something that went wrong, with what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// No copy is kept here yet.
    None,
    /// Nothing at this path is a copy of 333.
    NotACopy(PathBuf),
    /// The list is not signed by the official key set.
    Unsigned(PathBuf),
    /// This file of a copy is not the one its list names.
    Changed(String),
    /// This file of a copy is missing.
    Missing(String),
    /// The place has too little room: free and needed bytes.
    Room(u64, u64),
    /// The place is not a folder.
    NoFolder(PathBuf),
    /// Only a list this program does not have yet can tell whether this is 333's.
    Unproven(String),
    /// This app is of a release that has no signed list of it.
    NoList(String),
    /// No 333 is installed here that could be handed on.
    NoApp,
    /// The place is inside the node's own home.
    Inside(PathBuf),
    /// Another run is at work on the copy.
    Busy,
    /// Tor or the VPN is not ready.
    Held(String),
    /// The download failed.
    Download(String),
    /// A file or folder could not be read or written.
    Files(String),
}

impl Trouble {
    /// The word a window knows it by.
    fn code(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::NotACopy(_) => "not-a-copy",
            Self::Unsigned(_) => "unsigned",
            Self::Changed(_) => "changed",
            Self::Missing(_) => "missing",
            Self::Room(..) => "room",
            Self::NoFolder(_) => "no-folder",
            Self::Unproven(_) => "unproven",
            Self::NoList(_) => "no-list",
            Self::NoApp => "no-app",
            Self::Inside(_) => "inside",
            Self::Busy => "busy",
            Self::Held(_) => "held",
            Self::Download(why) if why.contains(n333_fetch::UNREACHED) => "offline",
            Self::Download(_) => "download",
            Self::Files(_) => "files",
        }
    }

    /// The line a window reads.
    pub(crate) fn line(&self) -> String {
        let about = match self {
            Self::None | Self::NoApp | Self::Busy => String::new(),
            Self::NotACopy(p) | Self::Unsigned(p) | Self::NoFolder(p) | Self::Inside(p) => p.display().to_string(),
            Self::Changed(s) | Self::Missing(s) | Self::Unproven(s) | Self::NoList(s) | Self::Held(s) | Self::Download(s) | Self::Files(s) => s.clone(),
            Self::Room(free, need) => format!("{free} {need}"),
        };
        format!("trouble {} {}", self.code(), about.replace('\n', " ")).trim_end().to_string()
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => write!(
                f,
                "There is no copy of 333 on this computer yet. Download one: 333-nano share get. Or take the one you were given: 333-nano share take FOLDER"
            ),
            Self::NotACopy(p) => write!(f, "{} is not a copy of 333.", p.display()),
            Self::Unsigned(p) => write!(
                f,
                "Do not use the copy at {}. Its list of files is not signed by 333's release keys. Do not open its installers. Ask for another copy, or download one: 333-nano share get",
                p.display()
            ),
            Self::Changed(p) => write!(f, "{p} is not the file 333 released. Do not open it. Ask for another copy, or download one: 333-nano share get"),
            Self::Missing(p) => write!(f, "This copy is not whole. {p} is missing. Ask for another copy, or download one: 333-nano share get"),
            Self::Unproven(p) => write!(
                f,
                "{p} could not be checked yet: this computer does not have the signed list that names it. Connect to the internet once and take it again."
            ),
            Self::NoList(p) => {
                write!(f, "{p} is of a 333 before 0.333.2, and that release has no list to check it with. Download the newest instead: 333-nano share get")
            }
            Self::NoApp => {
                write!(f, "The 333 this computer runs was not found whole, so it cannot be handed on. Another choice can: 333-nano share export windows FOLDER")
            }
            Self::Room(free, need) => write!(f, "Not enough room there: {} free, {} needed.", mb(*free), mb(*need)),
            Self::NoFolder(p) => write!(f, "{} is not a folder.", p.display()),
            Self::Inside(p) => write!(f, "{} is inside the node's own folder, which holds your name's keys. Choose another place.", p.display()),
            Self::Busy => write!(f, "Another run is working on the copy. Try again when it has ended."),
            Self::Held(why) => write!(f, "Nothing was downloaded: {why}."),
            Self::Download(why) if why.contains(n333_fetch::UNREACHED) => write!(
                f,
                "The internet could not be reached, so nothing was downloaded ({why}). The 333 this computer runs can be exported without it: 333-nano share export same FOLDER"
            ),
            Self::Download(why) => write!(f, "The download did not finish: {why}. Running it again goes on from where it stopped."),
            Self::Files(why) => write!(f, "{why}"),
        }
    }
}

/// An error of the file system at `path`.
pub(crate) fn at(path: &std::path::Path) -> impl Fn(std::io::Error) -> Trouble + '_ {
    move |e| Trouble::Files(format!("{}: {e}", path.display()))
}

/// Bytes as people read them.
pub(crate) fn mb(bytes: u64) -> String {
    if bytes >= 10_000_000_000 { format!("{} GB", bytes / 1_000_000_000) } else { format!("{} MB", bytes.div_ceil(1_000_000)) }
}

/// Where the words go.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Out {
    /// For a window: `key value` lines.
    pub(crate) lines: bool,
    /// Says nothing: beside a node its output is the link to the node.
    pub(crate) quiet: bool,
}

impl Out {
    /// Says `line` to a window or `text` to a person.
    pub(crate) fn say(self, line: &str, text: &str) {
        let said = if self.lines { line } else { text };
        if !self.quiet && !said.is_empty() {
            let _ = writeln!(std::io::stdout(), "{said}");
        }
    }

    /// How far a step has come: for a window, or for a person at a terminal. In a
    /// file or another program it would be a line of noise for every step.
    pub(crate) fn at(self, done: u64, total: u64) {
        let mut o = std::io::stdout();
        if self.quiet || !(self.lines || o.is_terminal()) {
            return;
        }
        let _ = if self.lines { writeln!(o, "at {done} {total}") } else { write!(o, "\r{} of {}   ", mb(done.min(total)), mb(total)) };
        if !self.lines && done >= total {
            let _ = writeln!(o);
        }
        let _ = o.flush();
    }
}
