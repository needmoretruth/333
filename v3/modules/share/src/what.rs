//! What a person hands on: 333 for one kind of computer, or all of it.

use n333_modkit::PROGRAM_PREFIX;

/// A choice of what goes into the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// The app this computer runs, as it is installed: made with no internet.
    Same,
    /// The Windows installer.
    Windows,
    /// Both disk images for a Mac.
    Mac,
    /// The packages for Ubuntu and Debian, Fedora, and Arch.
    Linux,
    /// The node for a server, with its modules.
    Nano,
    /// The plugins needmoretruth made, which the app installs by itself: no choice of a
    /// person who hands 333 on.
    Plugins,
    /// The whole copy.
    All,
}

impl What {
    /// Every choice, in the order shown.
    pub(crate) const ALL: [Self; 6] = [Self::Same, Self::Windows, Self::Mac, Self::Linux, Self::Nano, Self::All];
    /// Those that are some of the files of a release.
    pub(crate) const PARTS: [Self; 4] = [Self::Windows, Self::Mac, Self::Linux, Self::Nano];

    /// Its word in commands and file names.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Windows => "windows",
            Self::Mac => "mac",
            Self::Linux => "linux",
            Self::Nano => "nano",
            Self::Plugins => "plugins",
            Self::All => "all",
        }
    }

    pub(crate) fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.word() == word)
    }

    /// What it is, for a person at a terminal.
    pub(crate) const fn about(self) -> &'static str {
        match self {
            Self::Same => "the 333 this computer runs, for one of the same kind; needs no internet",
            Self::Windows => "333 Standard for Windows",
            Self::Mac => "333 Standard for a Mac, Apple silicon and Intel",
            Self::Linux => "333 Standard for Ubuntu, Debian, Fedora and Arch",
            Self::Nano => "333-nano and its modules for a Linux server, x86-64 and ARM",
            Self::Plugins => "the plugins needmoretruth made",
            Self::All => "everything: every installer, the source code and the writings",
        }
    }

    /// Whether the file `path` of a whole copy is part of it.
    pub(crate) fn holds(self, path: &str) -> bool {
        let ends = |of: &[&str]| path.starts_with("install/") && of.iter().any(|e| path.ends_with(e));
        match self {
            Self::Same => false,
            Self::Windows => ends(&["-setup.exe"]),
            Self::Mac => ends(&[".dmg"]),
            Self::Linux => ends(&[".deb", ".rpm", ".pkg.tar.zst"]),
            Self::Nano => {
                path == "THIRD-PARTY.md"
                    || path.strip_prefix("nano/").is_some_and(|n| {
                        n.starts_with("333-manifest") || ((n.starts_with("333-nano-") || n.starts_with(PROGRAM_PREFIX)) && n.ends_with("-linux"))
                    })
            }
            Self::Plugins => path.starts_with("plugins/"),
            Self::All => true,
        }
    }

    /// The choice an app for `target` answers.
    pub(crate) fn of_target(target: &str) -> Option<Self> {
        let os = target.rsplit('-').next()?;
        [("windows", Self::Windows), ("macos", Self::Mac), ("linux", Self::Linux)].into_iter().find(|(o, _)| *o == os).map(|(_, w)| w)
    }
}

/// Whether the file `path` of a whole copy is one people install or run.
pub(crate) fn is_program(path: &str) -> bool {
    path.starts_with("install/") || path.strip_prefix("nano/").is_some_and(|n| n.starts_with("333-nano-") || n.starts_with(PROGRAM_PREFIX))
}
