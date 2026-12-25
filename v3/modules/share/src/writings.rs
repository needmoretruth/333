//! The writings of 333 this program carries, so they can be read with nothing
//! but the program: the Scripture first, then what the repository's front page
//! links to. All by needmoretruth.

use crate::say::{Out, Trouble};
use std::io::Write as _;

/// A writing: its word, its title, its text in English, and in Korean where
/// there is one.
struct Writing {
    word: &'static str,
    title: &'static str,
    en: &'static str,
    ko: Option<&'static str>,
}

const WRITINGS: [Writing; 9] = [
    Writing {
        word: "scripture",
        title: "The Scripture of Three Hundred Thirty and Three",
        en: include_str!("../../../../SCRIPTURE.md"),
        ko: Some(include_str!("../../../../SCRIPTURE.ko.md")),
    },
    Writing {
        word: "absolute",
        title: "333 is the absolute",
        en: include_str!("../../../../ABSOLUTE.md"),
        ko: Some(include_str!("../../../../ABSOLUTE.ko.md")),
    },
    Writing { word: "readme", title: "What 333 is", en: include_str!("../../../../README.md"), ko: Some(include_str!("../../../../README.ko.md")) },
    Writing { word: "law", title: "The Law", en: include_str!("../../../../LAW.md"), ko: None },
    Writing { word: "recommendations", title: "The Recommendations", en: include_str!("../../../../RECOMMENDATIONS.md"), ko: None },
    Writing { word: "covenant", title: "The Covenant", en: include_str!("../../../../COVENANT.md"), ko: None },
    Writing { word: "vision", title: "The Vision", en: include_str!("../../../../VISION.md"), ko: None },
    Writing { word: "letter", title: "A letter from the founder", en: include_str!("../../../../LETTER.md"), ko: None },
    Writing {
        word: "needmoretruth",
        title: "About NeedMoreTruth",
        en: include_str!("../../../../NEEDMORETRUTH.md"),
        ko: Some(include_str!("../../../../NEEDMORETRUTH.ko.md")),
    },
];

/// Prints the writing `words` name (the Scripture when they name none), or the
/// list of them.
pub(crate) fn read(words: &[&str], out: Out) -> Result<(), Trouble> {
    let ko = words.last() == Some(&"ko");
    let name = words.first().filter(|w| !["ko", "en"].contains(w)).copied().unwrap_or("scripture");
    if name == "list" {
        for w in &WRITINGS {
            let langs = if w.ko.is_some() { "en ko" } else { "en" };
            out.say(&format!("writing {} {langs}", w.word), &format!("{:<16} {} ({langs})", w.word, w.title));
        }
        return Ok(());
    }
    let w = WRITINGS
        .iter()
        .find(|w| w.word == name)
        .ok_or_else(|| Trouble::Files(format!("There is no writing named {name}. 333-nano share read list shows them.")))?;
    let text = if ko { w.ko.unwrap_or(w.en) } else { w.en };
    // A reader that stops early (`| head`) is not an error.
    let _ = writeln!(std::io::stdout(), "{}", text.trim_end());
    Ok(())
}
