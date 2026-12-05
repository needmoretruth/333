//! The names of tag codes (`CN-3`, `TRUTH`) in the page's language, from the
//! lists the node itself is built with (spec/stable.md 11.2), read at build time.
//! A code the lists lack (`#id`, a number alone, a newer list's) shows as given.

/// The place list: `id`, code, English name, Korean name, separated by tabs.
const PLACES: &str = include_str!("../../../../../v2/spec/lists/places.txt");

/// The word list, in the same shape.
const WORDS: &str = include_str!("../../../../../v2/spec/lists/words.txt");

/// The name of `code` in `list`, in Korean when `korean`, else English.
fn name(list: &'static str, code: &str, korean: bool) -> Option<&'static str> {
    list.lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("version"))
        .find_map(|line| {
            let mut field = line.split('\t').skip(1);
            (field.next()? == code).then_some(())?;
            let (en, ko) = (field.next()?, field.next());
            Some(if korean { ko.unwrap_or(en) } else { en })
        })
}

/// What a ranking entry says, as a person reads it: a place and a number
/// (`China 3`, `중국 3`), a place, a number alone, or a word.
pub(super) fn named(ranking: &str, code: &str, korean: bool) -> String {
    if ranking == "message" {
        return name(WORDS, code, korean).map_or_else(|| code.to_owned(), str::to_owned);
    }
    let (place, number) = split(code);
    match (name(PLACES, place, korean), number) {
        (Some(place), Some(number)) => format!("{place} {number}"),
        (Some(place), None) => place.to_owned(),
        (None, _) => code.to_owned(),
    }
}

/// An affiliation's place and number (`CN-3` is `CN` and `3`), or the code alone.
pub(super) fn split(code: &str) -> (&str, Option<&str>) {
    match code.rsplit_once('-') {
        Some((place, number))
            if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) =>
        {
            (place, Some(number))
        }
        _ => (code, None),
    }
}

/// Whether `code` is on the place list: a country or region code a browser can name.
pub(super) fn is_place(code: &str) -> bool {
    name(PLACES, code, false).is_some()
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn codes_read_as_names_in_either_language() {
        assert_eq!(named("affiliation", "CN-3", false), "China 3");
        assert_eq!(named("affiliation", "KR", true), "대한민국");
        assert_eq!(named("place", "CN", true), "중국");
        assert_eq!(named("affiliation", "7", false), "7");
        assert_eq!(named("affiliation", "#9999", false), "#9999");
        assert_eq!(named("message", "TRUTH", false), "Truth");
        assert_eq!(named("message", "TRUTH", true), "진실");
        assert_eq!(named("message", "UNHEARD", false), "UNHEARD");
    }
}
