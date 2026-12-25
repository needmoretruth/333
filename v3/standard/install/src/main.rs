//! `333-install`: brings an installed 333 Standard to a newer version, or puts
//! the version before back (`spec/modules.md`, section 8).
//!
//! It is the one part that may run with an administrator's rights, so it trusts
//! nothing it is given but 333's release keys, which are built into it. It reads
//! the installer once, checks those bytes against the signed list, writes them
//! where only it can write, and hands that file to the system. What lies in the
//! folder it was given may change at any moment after that; nothing goes back to
//! it. It opens no connection, asks nothing and does nothing else.
//!
//! ```text
//! Linux, as root (the window starts it through pkexec):
//!   333-install put NEW [OLD]      NEW, OLD: folders with an installer and its signed list
//!   333-install back
//!   333-install auto on|off        whether put may run without a password for this user
//!   333-install remove             has the system take the app away, and what it leaves
//!   333-install leave              as the package goes: its nodes stop (its own scripts run it)
//! macOS:
//!   333-install put NEW --app APP
//!   333-install back OLD --app APP
//! Windows (it goes on once its standard input closes, when the window is gone):
//!   333-install put NEW [OLD] --home HOME [--window EXE [--unseen]]
//!   333-install back OLD --home HOME [--window EXE [--unseen]]
//! ```
//!
//! The last line it writes to its standard error when it fails is `trouble CODE
//! ABOUT`, for the window to say in the user's language.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic))]
// Started by the window on Windows: no console opens beside it.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(target_os = "linux", test))]
mod store;
#[cfg(windows)]
mod windows;

use n333_modkit::keyset::{KeySet, OFFICIAL_KEYS};
use n333_modkit::update::Refused;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

/// The version of this program, which is the version of the app it came with.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long a new program may take to say its version.
const ANSWER: Duration = Duration::from_secs(30);

/// Why nothing was installed, or what became of it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Trouble {
    /// The files are not ones to install.
    Refused(Refused),
    /// The system's installer failed: its last words.
    Manager(String),
    /// The new version did not run here, so the version before is back.
    Unfit(String),
    /// Another run is installing.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Busy,
    /// It was not started as root.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    NotRoot,
    /// There is no version to go back to.
    NoPrevious,
}

impl Trouble {
    fn line(&self) -> String {
        let (code, about) = match self {
            Self::Refused(r) => r.code(),
            Self::Manager(why) => ("manager", why.clone()),
            Self::Unfit(v) => ("unfit", v.clone()),
            Self::Busy => ("busy", String::new()),
            Self::NotRoot => ("not-root", String::new()),
            Self::NoPrevious => ("no-previous", String::new()),
        };
        format!("trouble {code} {}", about.replace(['\n', '\r'], " ")).trim_end().to_string()
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(r) => write!(f, "Nothing was installed: {r}."),
            Self::Manager(why) => write!(f, "The system could not do it: {why}"),
            Self::Unfit(v) => write!(f, "{v} does not run on this computer, so the version before was put back."),
            Self::Busy => write!(f, "333 is being installed already."),
            Self::NotRoot => write!(f, "Only an administrator can do this: start it with sudo."),
            Self::NoPrevious => write!(f, "There is no version to go back to."),
        }
    }
}

impl From<Refused> for Trouble {
    fn from(r: Refused) -> Self {
        Self::Refused(r)
    }
}

/// An error of the file system at `path`.
fn at(path: &Path) -> impl Fn(std::io::Error) -> Trouble + '_ {
    move |e| Trouble::Refused(Refused::Files(format!("{}: {e}", path.display())))
}

/// The release keys built into this program.
fn keys() -> Result<KeySet, Trouble> {
    OFFICIAL_KEYS.and_then(KeySet::parse).ok_or(Trouble::Refused(Refused::Unsigned))
}

/// Whether `program ARG` says `version` within [`ANSWER`].
fn says(program: &Path, arg: &str, version: &str) -> bool {
    let mut cmd = Command::new(program);
    // Root runs it with nothing of who asked; on Windows it is the same user, and a
    // program there needs some of what is set.
    if cfg!(unix) {
        cmd.env_clear();
    }
    cmd.arg(arg).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let Ok(mut child) = n333_modkit::os::no_window(&mut cmd).spawn() else { return false };
    let until = Instant::now() + ANSWER;
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                let mut said = String::new();
                let read = child.stdout.take().is_some_and(|mut o| std::io::Read::read_to_string(&mut o, &mut said).is_ok());
                return s.success() && read && said.split_whitespace().any(|w| w == version);
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    if a.as_slice() == ["--version"] {
        n333_modkit::outln!("333-install {VERSION}");
        return ExitCode::SUCCESS;
    }
    #[cfg(target_os = "linux")]
    let done = linux::run(&a);
    #[cfg(target_os = "macos")]
    let done = mac::run(&a);
    #[cfg(windows)]
    let done = windows::run(&a);
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let done: Option<Result<String, Trouble>> = None;
    match done {
        Some(Ok(said)) => {
            n333_modkit::outln!("{said}");
            ExitCode::SUCCESS
        }
        Some(Err(e)) => {
            n333_modkit::errln!("{e}\n{}", e.line());
            ExitCode::FAILURE
        }
        None => {
            n333_modkit::errln!("usage: 333-install put NEW [OLD] | back | auto on|off | remove (333 Standard runs it: see spec/modules.md, section 8)");
            ExitCode::from(2)
        }
    }
}
