//! What the programs carry that is not a Rust package: the fonts, and the Tor bridge
//! programs 333 Standard puts beside the node. No dependency graph names them, so they
//! are listed here, each with the licence text kept in the repository, which the
//! generated file reproduces.

use anyhow::{Context, Result};
use std::path::Path;

/// One work carried as it is.
pub(crate) struct Extra {
    /// Its name.
    pub(crate) name: &'static str,
    /// The version or the release it was taken at.
    pub(crate) version: &'static str,
    /// Its SPDX licence.
    pub(crate) licence: &'static str,
    /// Which program carries it, and how.
    pub(crate) carried: &'static str,
    /// Its licence text, from the `v3` directory.
    pub(crate) text: &'static str,
}

/// Every work of [`Extra`], in the order the file lists them.
pub(crate) const EXTRAS: [Extra; 14] = [
    Extra {
        name: "Galmuri",
        version: "glyphs at 13 rows",
        licence: "OFL-1.1",
        carried: "nano zero's Korean pack: the glyphs of the letters the board's screen says",
        text: "crates/zero/fonts/Galmuri-OFL.txt",
    },
    Extra {
        name: "Chakra Petch",
        version: "regular; the shape of the Bold's 3",
        licence: "OFL-1.1",
        carried: "the look in `plugins/anon/look`, in no program: its Latin letters and its figure",
        text: "../plugins/anon/look/LICENSE-ChakraPetch.txt",
    },
    Extra {
        name: "IBM Plex Mono",
        version: "regular",
        licence: "OFL-1.1",
        carried: "the look in `plugins/anon/look`, in no program: node names and addresses",
        text: "../plugins/anon/look/LICENSE-IBMPlexMono.txt",
    },
    Extra {
        name: "IBM Plex Sans",
        version: "1.1.0 (github.com/IBM/plex); regular, medium, semibold",
        licence: "OFL-1.1",
        carried: "333 Standard: the window's Latin, Cyrillic and Greek text, the NMT ecosystem's face",
        text: "standard/fonts/LICENSE-IBMPlexSans.txt",
    },
    Extra {
        name: "IBM Plex Sans Arabic, Hebrew, Thai, Devanagari",
        version: "1.1.0 (github.com/IBM/plex); regular",
        licence: "OFL-1.1",
        carried: "333 Standard: letters and names believers write in these scripts",
        text: "standard/fonts/LICENSE-IBMPlexSans.txt",
    },
    Extra {
        name: "IBM Plex Sans JP",
        version: "3.0.0 (github.com/IBM/plex); regular whole, medium and semibold with the letters of the window",
        licence: "OFL-1.1",
        carried: "333 Standard: the window's Japanese, and what believers write in it",
        text: "standard/fonts/LICENSE-IBMPlexSansJP.txt",
    },
    Extra {
        name: "IBM Plex Sans KR",
        version: "regular, medium, semibold",
        licence: "OFL-1.1",
        carried: "333 Standard: the window's Hangul, the NMT ecosystem's face",
        text: "standard/fonts/LICENSE-IBMPlexSansKR.txt",
    },
    Extra {
        name: "IBM Plex Sans SC",
        version: "1.1.0 (github.com/IBM/plex); regular whole, medium and semibold with the letters of the window",
        licence: "OFL-1.1",
        carried: "333 Standard: the window's Simplified Chinese, and what believers write in it",
        text: "standard/fonts/LICENSE-IBMPlexSansSC.txt",
    },
    Extra {
        name: "IBM Plex Sans TC",
        version: "1.1.1 (github.com/IBM/plex); regular whole, medium and semibold with the letters of the window",
        licence: "OFL-1.1",
        carried: "333 Standard: the window's Traditional Chinese, and what believers write in it",
        text: "standard/fonts/LICENSE-IBMPlexSansTC.txt",
    },
    Extra {
        name: "Liberation Mono",
        version: "2.1.5, regular",
        licence: "OFL-1.1",
        carried: "333 Standard: node names and addresses",
        text: "standard/fonts/LICENSE-LiberationMono.txt",
    },
    Extra {
        name: "Noto Emoji",
        version: "3.002 (github.com/google/fonts, ofl/notoemoji); one weight",
        licence: "OFL-1.1",
        carried: "333 Standard: emoji in letters and names",
        text: "standard/fonts/LICENSE-NotoEmoji.txt",
    },
    Extra {
        name: "Orbit",
        version: "1.000, regular",
        licence: "OFL-1.1",
        carried: "the look in `plugins/anon/look`, in no program: its Hangul",
        text: "../plugins/anon/look/LICENSE-Orbit.txt",
    },
    Extra {
        name: "lyrebird",
        version: "0.10.0 (59ac7e400c38)",
        licence: "BSD-2-Clause AND BSD-3-Clause",
        carried: "333 Standard: Tor bridges (obfs4, webtunnel, meek), a program of its own beside the node",
        text: "standard/packaging/LICENSE-lyrebird.txt",
    },
    Extra {
        name: "snowflake-client",
        version: "v2.15.4 (1c644981fb56)",
        licence: "BSD-3-Clause",
        carried: "333 Standard: Tor's Snowflake bridge, a program of its own beside the node",
        text: "standard/packaging/LICENSE-snowflake.txt",
    },
];

/// Each work with its licence text, read from `root` (the `v3` directory).
///
/// # Errors
/// When a licence text is missing: then the file would carry a name without the
/// terms it was given under.
pub(crate) fn read(root: &Path) -> Result<Vec<(&'static Extra, String)>> {
    EXTRAS
        .iter()
        .map(|e| {
            let path = root.join(e.text);
            let body = std::fs::read_to_string(&path).with_context(|| format!("the licence text of {} is missing: {}", e.name, path.display()))?;
            Ok((e, body.replace("\r\n", "\n")))
        })
        .collect()
}
