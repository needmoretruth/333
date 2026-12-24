//! The page that tells an AI, or a person, how to make a plugin, and the sample
//! it comes with. What can be named is written from [`crate::names`] and
//! [`crate::limits`], so the page and the app cannot say different things.

use crate::names::{DOORS, FACTS, FEATURES, PLACES, SETTINGS, Values};
use crate::{ENDING, FORMAT, MANIFEST, limits};
use std::fmt::Write as _;
use std::io;
use std::path::Path;

/// The guide's file in the folder of the sample.
pub const FILE: &str = "GUIDE.md";
/// The file with every word of the app in English, for a plugin that says them
/// another way.
pub const WORDS: &str = "english.txt";

/// The files of the sample but the guide, by their place in it.
const SAMPLE: [(&str, &str); 4] = [
    (MANIFEST, include_str!("../sample/plugin.toml")),
    ("programs/counter.rhai", include_str!("../sample/programs/counter.rhai")),
    ("manual/en.md", include_str!("../sample/manual/en.md")),
    ("manual/ko.md", include_str!("../sample/manual/ko.md")),
];

/// The guide, whole.
#[must_use]
pub fn text() -> String {
    let mut settings = String::from("| Name | Values | Default | What it does |\n|---|---|---|---|\n");
    for s in SETTINGS {
        let values = match s.values {
            Values::Switch => "`on`, `off`".into(),
            Values::Words([]) => "a code".into(),
            Values::Words(w) => w.iter().map(|w| format!("`{w}`")).collect::<Vec<_>>().join(", "),
            Values::Number(a, b) => format!("{a} to {b}"),
        };
        let default = match (s.default, s.name) {
            ("", crate::names::MESSAGE) => "none".into(),
            ("", _) => "the desktop's".into(),
            (d, _) => format!("`{d}`"),
        };
        let _ = writeln!(settings, "| `{}` | {values} | {default} | {} |", s.name, s.about);
    }
    let rows = |head: &str, all: Vec<(&str, &str)>| {
        all.iter().fold(format!("| {head} | |\n|---|---|\n"), |mut out, (name, about)| {
            let _ = writeln!(out, "| `{name}` | {about} |");
            out
        })
    };
    let numbers = [
        ("{LOOK}", look()),
        ("{FORMAT}", FORMAT.to_string()),
        ("{FONT}", (limits::FONT >> 20).to_string()),
        ("{MODULES}", limits::MODULES.to_string()),
        ("{PARTS}", limits::PARTS.to_string()),
        ("{MEMORY}", limits::MEMORY.to_string()),
        ("{MEMORY_MOST}", limits::MEMORY_MOST.to_string()),
        ("{FOLDER}", limits::FOLDER.to_string()),
        ("{FOLDER_MOST}", limits::FOLDER_MOST.to_string()),
        ("{SIDE}", limits::PICTURE_SIDE.to_string()),
        ("{ANSWER}", (limits::ANSWER >> 20).to_string()),
        ("{DRAWN}", limits::DRAWN.to_string()),
        ("{ENDING}", ENDING.to_string()),
        ("{SETTINGS}", settings),
        ("{FEATURES}", rows("Feature", FEATURES.iter().map(|f| (f.name, f.about)).collect())),
        ("{PLACES}", rows("Place", PLACES.to_vec())),
        ("{DOORS}", DOORS.iter().map(|(d, about)| format!("`{d}` ({about})")).collect::<Vec<_>>().join(", ")),
        ("{FACTS}", rows("Fact", FACTS.to_vec())),
    ];
    numbers.iter().fold(include_str!("../sample/GUIDE.md").to_string(), |t, (mark, said)| t.replace(mark, said.trim_end()))
}

/// The part of `v3/spec/look.md` a plugin's look is written by, one level
/// further in and without the numbers of the document it is from.
fn look() -> String {
    let spec = include_str!("../../../spec/look.md");
    let part = spec.split_once("## 3. The file\n").map_or("", |(_, l)| l).split_once("## 5.").map_or("", |(l, _)| l);
    let lines = part.lines().map(|l| match l.strip_prefix("### ").or_else(|| l.strip_prefix("## ")) {
        Some(head) => format!("### {}", head.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ')),
        None => l.to_string(),
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Writes the sample plugin and the guide into the new folder `to`, with the
/// app's words as `words`.
///
/// # Errors
/// When a file cannot be written.
pub fn write(to: &Path, words: &str) -> io::Result<()> {
    let guide = text();
    for (file, said) in SAMPLE.into_iter().chain([(FILE, guide.as_str()), (WORDS, words)]) {
        let at = to.join(file);
        if let Some(d) = at.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(at, said)?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::manifest::{Kind, Manifest};

    /// The blocks of the guide written in `language`.
    fn blocks(language: &str) -> Vec<String> {
        text().split("\n```").filter_map(|b| b.strip_prefix(language)?.strip_prefix('\n').map(String::from)).collect()
    }

    #[test]
    fn the_sample_is_a_plugin_that_uses_what_it_shows() {
        let m = Manifest::parse(SAMPLE[0].1).unwrap();
        assert!(m.unknown().is_empty(), "{:?}", m.unknown());
        for f in m.files() {
            assert!(SAMPLE.iter().any(|(s, _)| *s == f), "{f} is not in the sample");
        }
    }

    #[test]
    fn every_example_of_the_guide_can_be_read() {
        let mut kinds = std::collections::BTreeSet::new();
        // Those that begin with a table of its own are of a `look.toml`.
        for b in blocks("toml").into_iter().filter(|b| b.contains("[[module]]")) {
            // A module by itself stands in a plugin that has what it needs.
            let whole = if b.contains("format =") {
                b
            } else {
                format!("format = {FORMAT}\nid = \"x\"\nname = \"x\"\n{b}\n[[module]]\nid = \"needed\"\nkind = \"program\"\nfile = \"needed.rhai\"\n")
            };
            let m = Manifest::parse(&whole).map_err(|e| format!("{e}\n{whole}")).unwrap();
            assert!(m.unknown().is_empty(), "{:?}\n{whole}", m.unknown());
            kinds.extend(m.modules.iter().map(|m| m.what.word().to_string()));
        }
        for k in ["settings", "look", "remove", "manual", "words", "screen", "program", "plugin"] {
            assert!(kinds.contains(k), "no example of {k}");
        }
        assert!(!text().contains("{SETTINGS}") && !text().contains("{MODULES}"));
        for b in blocks("json") {
            for l in b.lines().filter(|l| !l.trim().is_empty()) {
                let said = crate::talk::read::<crate::talk::Say>(l).map(drop).or_else(|_| crate::talk::read::<crate::talk::Hear>(l).map(drop));
                assert!(said.is_ok(), "{l}: {said:?}");
            }
        }
        let _ = Kind::Unknown(String::new());
    }
}
