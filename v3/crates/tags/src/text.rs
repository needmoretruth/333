//! The text forms of a tag: what a user types (`China3`, `CN 3`, `중국 3`, `7`,
//! `Earth`, `진실`), what a settings file keeps (codes: `CN-3`, `TRUTH`), and
//! what a screen shows in either language (`China 3`, `중국 3`).

use crate::list::List;
use alloc::format;
use alloc::string::{String, ToString};
use n333_msg::{MAX_NUMBER, Tag};

/// The language a name is shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English.
    En,
    /// Korean.
    Ko,
}

/// Why a text is not a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    /// No place of the list has that code or name.
    Place,
    /// No word of the list has that code or name.
    Word,
    /// The number is past 1,000,000,000.
    Number,
}

/// Whether `t` says "none" (also empty).
fn is_none(t: &str) -> bool {
    t.is_empty() || t.eq_ignore_ascii_case("none") || t == "없음"
}

/// The entry `t` names in `list`: a code or name, or `#id` for any id (one a
/// newer list has).
fn id_of(t: &str, list: &List) -> Option<u32> {
    match t.strip_prefix('#') {
        Some(n) => n.parse().ok().filter(|n| *n > 0),
        None => list.find(t).map(|e| e.id),
    }
}

/// Reads an affiliation: a place, a number, or a place followed by a number,
/// with a space, a dash or nothing between (`China3`, `CN-3`, `중국 3`); `none`
/// or nothing for none. Commas in the number are allowed (`1,000`).
///
/// # Errors
/// [`Bad::Place`] for a place not in the list, [`Bad::Number`] for a number
/// past [`MAX_NUMBER`].
pub fn parse_affiliation(text: &str, places: &List) -> Result<(u32, Option<u32>), Bad> {
    let t = text.trim();
    if is_none(t) {
        return Ok((0, None));
    }
    let head = t.trim_end_matches(|c: char| c.is_ascii_digit() || c == ',');
    let digits: String = t.get(head.len()..).unwrap_or("").chars().filter(char::is_ascii_digit).collect();
    let number = match digits.as_str() {
        "" => None,
        d => Some(d.parse::<u64>().ok().and_then(|n| u32::try_from(n).ok()).filter(|n| *n <= MAX_NUMBER).ok_or(Bad::Number)?),
    };
    let head = head.trim_end_matches([' ', '-']).trim();
    if head.is_empty() {
        return number.map(|n| (0, Some(n))).ok_or(Bad::Place);
    }
    Ok((id_of(head, places).ok_or(Bad::Place)?, number))
}

/// Reads a message: a word's code or name, `#id`, or `none`.
///
/// # Errors
/// [`Bad::Word`] for a word not in the list.
pub fn parse_word(text: &str, words: &List) -> Result<u32, Bad> {
    let t = text.trim();
    if is_none(t) { Ok(0) } else { id_of(t, words).ok_or(Bad::Word) }
}

/// The tag an affiliation text and a message text say.
///
/// # Errors
/// As [`parse_affiliation`] and [`parse_word`].
pub fn tag_of(affiliation: &str, message: &str, places: &List, words: &List) -> Result<Tag, Bad> {
    let (place, number) = parse_affiliation(affiliation, places)?;
    Ok(Tag { place, number, word: parse_word(message, words)? })
}

/// An id's code, or `#id` when the list lacks it.
fn code(id: u32, list: &List) -> String {
    list.get(id).map_or_else(|| format!("#{id}"), |e| e.code.to_string())
}

/// An id's name in `lang`, or `#id` when the list lacks it.
fn name(id: u32, list: &List, lang: Lang) -> String {
    list.get(id).map_or_else(|| format!("#{id}"), |e| (if lang == Lang::Ko { e.ko } else { e.en }).to_string())
}

/// An affiliation as a settings file keeps it: `CN-3`, `CN`, `3`, or empty for
/// none. It reads back with [`parse_affiliation`].
#[must_use]
pub fn affiliation_code(place: u32, number: Option<u32>, places: &List) -> String {
    match (place, number) {
        (0, None) => String::new(),
        (0, Some(n)) => n.to_string(),
        (p, None) => code(p, places),
        (p, Some(n)) => format!("{}-{n}", code(p, places)),
    }
}

/// An affiliation as a screen shows it: `China 3`, `중국 3`, `7`, or empty.
#[must_use]
pub fn affiliation_name(place: u32, number: Option<u32>, places: &List, lang: Lang) -> String {
    match (place, number) {
        (0, None) => String::new(),
        (0, Some(n)) => n.to_string(),
        (p, None) => name(p, places, lang),
        (p, Some(n)) => format!("{} {n}", name(p, places, lang)),
    }
}

/// A message as a settings file keeps it: its code, or empty for none.
#[must_use]
pub fn word_code(word: u32, words: &List) -> String {
    if word == 0 { String::new() } else { code(word, words) }
}

/// A message as a screen shows it, or empty for none.
#[must_use]
pub fn word_name(word: u32, words: &List, lang: Lang) -> String {
    if word == 0 { String::new() } else { name(word, words, lang) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::{places, words};

    #[test]
    fn affiliations_read_as_a_user_types_them() {
        let p = places();
        let cn = p.find("CN").unwrap().id;
        for t in ["China3", "CN 3", "cn-3", "중국3", " 중국 3 ", "China 3"] {
            assert_eq!(parse_affiliation(t, &p), Ok((cn, Some(3))), "{t}");
        }
        assert_eq!(parse_affiliation("7", &p), Ok((0, Some(7))));
        assert_eq!(parse_affiliation("1,000,000,000", &p), Ok((0, Some(MAX_NUMBER))));
        assert_eq!(parse_affiliation("0", &p), Ok((0, Some(0))));
        assert_eq!(parse_affiliation("Earth", &p).map(|a| a.1), Ok(None));
        assert_eq!(parse_affiliation("none", &p), Ok((0, None)));
        assert_eq!(parse_affiliation("", &p), Ok((0, None)));
        assert_eq!(parse_affiliation("#999 2", &p), Ok((999, Some(2))), "an id of a newer list");
        assert_eq!(parse_affiliation("1000000001", &p), Err(Bad::Number));
        assert_eq!(parse_affiliation("99999999999999999999", &p), Err(Bad::Number));
        assert_eq!(parse_affiliation("Atlantis 3", &p), Err(Bad::Place));
        assert_eq!(parse_affiliation("-", &p), Err(Bad::Place));
    }

    #[test]
    fn a_tag_reads_back_from_what_is_kept_and_shows_in_both_languages() {
        let (p, w) = (places(), words());
        let tag = tag_of("China3", "진실", &p, &w).unwrap();
        let (a, m) = (affiliation_code(tag.place, tag.number, &p), word_code(tag.word, &w));
        assert_eq!((a.as_str(), m.as_str()), ("CN-3", "TRUTH"));
        assert_eq!(tag_of(&a, &m, &p, &w), Ok(tag));
        assert_eq!(affiliation_name(tag.place, tag.number, &p, Lang::En), "China 3");
        assert_eq!(affiliation_name(tag.place, tag.number, &p, Lang::Ko), "중국 3");
        assert_eq!(word_name(tag.word, &w, Lang::Ko), "진실");
        assert_eq!(affiliation_name(999, Some(2), &p, Lang::En), "#999 2", "an id this list lacks");
        assert_eq!(tag_of("", "", &p, &w), Ok(Tag::NONE));
        assert_eq!((affiliation_code(0, None, &p), word_code(0, &w)), (String::new(), String::new()));
        assert_eq!(parse_word("Atlantis", &w), Err(Bad::Word));
        assert_eq!(parse_word("a", &w).ok().and_then(|id| w.get(id)).map(|e| e.code), Some("A"));
        assert_eq!(parse_word("3", &w).ok().and_then(|id| w.get(id)).map(|e| e.code), Some("3"));
    }
}
