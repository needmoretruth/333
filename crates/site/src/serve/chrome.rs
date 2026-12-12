//! The header and the footer every page shares with the other NMT products.
//!
//! The NeedMoreTruth lockup, 333's name and the footer's links come from the shared design
//! (`~/nmt/ui`, `ui build` writes them under `site/assets/ui/chrome/`), in English and
//! Korean; a page in another language takes the English ones with its own words for the
//! footer. 333 is not one of NeedMoreTruth's products, so its footer leads to 333's own
//! privacy page, security policy and source code, not to NeedMoreTruth's terms (the shared
//! design's `foot` for 333). The pages, in the header and in the footer's band above the
//! shared row, the language menu and the theme switch are drawn here with the shared
//! classes (`nmt-nav`, `nmt-foot-pages`, `nmt-lang`, `nmt-menu`, `theme-toggle`), so every
//! template asks for `{{html:top}}` and `{{html:foot}}` and draws neither itself.
use std::fmt::Write as _;
use std::path::Path;

use super::template::{Values, html_escaped};
use crate::site::{ENGLISH, Language, ORIGIN, PAGES, Page};
use crate::words::{Speaker, Words};

/// Where `ui build` writes the shared fragments, under the site directory.
const FRAGMENTS: &str = "assets/ui/chrome";

/// The pages the header and the footer name, in their order, with the message of each.
const NAV: [(&str, &str); 6] = [
    ("network", "nav-network"),
    ("status", "nav-status"),
    ("law", "nav-law"),
    ("scripture", "nav-scripture"),
    ("about", "nav-about"),
    ("start", "nav-start"),
];

/// The shared footer's words in English, each with the message that says it in a language
/// the shared design does not write. A footer that lacks one of these English words is a
/// footer the shared design changed: the test below fails before a page shows it half
/// translated.
const FOOT_WORDS: [(&str, &str); 4] = [
    (">Privacy<", "foot-privacy"),
    (">Security<", "foot-security"),
    (">Source code<", "foot-source"),
    (">Recording settings<", "foot-consent"),
];

/// Where the shared footer's own band goes: above its row of links.
const FOOT_LEAD: &str = "<!--nmt:foot-lead-->";

/// The short name on the language button: the language's code, or for Chinese the
/// script, which is what tells its two forms apart.
fn short(language: &Language) -> &'static str {
    match language.tag {
        "zh-Hans" => "简",
        "zh-Hant" => "繁",
        "ko" => "KO",
        "ja" => "JA",
        "de" => "DE",
        "fr" => "FR",
        "es" => "ES",
        "eo" => "EO",
        _ => "EN",
    }
}

/// The shared fragments are written in these two; any other language reads the English.
fn shared_tag(language: &Language) -> &'static str {
    if language.tag == "ko" { "ko" } else { "en" }
}

fn fragment(site: &Path, language: &Language, name: &str) -> String {
    let path = site.join(FRAGMENTS).join(shared_tag(language)).join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| {
        tracing::warn!("{} cannot be read: {error}", path.display());
        String::new()
    })
}

/// Fills `top` and `foot` for a page made from `template`.
pub(crate) fn fill(
    filled: &mut Values,
    site: &Path,
    words: &Words,
    here: &Speaker<'_>,
    page: Option<&Page>,
) {
    filled.html("top", top(site, words, here, page));
    filled.html("foot", foot(site, here, page));
}

/// The header: the shared start (lockup, 333's logo and name), the pages, the language
/// menu and the theme switch.
fn top(site: &Path, words: &Words, here: &Speaker<'_>, page: Option<&Page>) -> String {
    let language = here.language;
    let home = PAGES.first().unwrap_or(&crate::site::NOT_FOUND);
    // The name links home in the language being read, not only in English or Korean,
    // on the origin the page came from (as the pages' own links do).
    let shared_home = if shared_tag(language) == "ko" {
        format!("{ORIGIN}/ko/")
    } else {
        format!("{ORIGIN}/")
    };
    let start = fragment(site, language, "start.html").replacen(
        &format!(r#"class="nmt-product" href="{shared_home}""#),
        &format!(r#"class="nmt-product" href="{}""#, language.path(home)),
        1,
    );
    let mut out = format!(
        r#"<header class="nmt-top"><div class="page-box nmt-top-row">{start}<nav class="nmt-nav" aria-label="{}">"#,
        html_escaped(&here.word("nav-label"))
    );
    for (route, key) in NAV {
        let Some(target) = PAGES.iter().find(|p| p.route == route) else {
            continue;
        };
        let current = if page.is_some_and(|p| p.route == route) {
            r#" aria-current="page""#
        } else {
            ""
        };
        let _ = write!(
            out,
            r#"<a class="nmt-nav-link" href="{}"{current}>{}</a>"#,
            language.path(target),
            html_escaped(&here.word(key))
        );
    }
    out.push_str(r#"</nav><div class="nmt-tools">"#);
    out.push_str(&languages(words, here, page));
    let _ = write!(
        out,
        r#"<button type="button" class="theme-toggle" data-theme-switch aria-label="{label}" title="{label}">{}</button></div></div></header>"#,
        std::fs::read_to_string(site.join("assets/ui/theme-icon.svg"))
            .unwrap_or_default()
            .trim(),
        label = html_escaped(&here.word("theme-switch")),
    );
    out
}

/// The header and the footer for a page this site does not serve (a 333 worker's own page
/// at its own address): the lockup with 333's name, and the footer, every link and file
/// on this site's origin since the page's origin has none of them.
pub(crate) fn elsewhere(site: &Path, here: &Speaker<'_>) -> (String, String) {
    let home = PAGES.first().unwrap_or(&crate::site::NOT_FOUND);
    // The shared start links 333's name to the English or Korean home; here it goes to
    // the home in the language being read.
    let start = fragment(site, here.language, "start.html");
    let start = ["/ko/", "/"].iter().fold(start, |html, path| {
        html.replacen(
            &format!(r#"class="nmt-product" href="{ORIGIN}{path}""#),
            &format!(r#"class="nmt-product" href="{}""#, here.language.url(home)),
            1,
        )
    });
    let absolute = |html: String| {
        html.replace(r#"href="/"#, &format!(r#"href="{ORIGIN}/"#))
            .replace(r#"src="/"#, &format!(r#"src="{ORIGIN}/"#))
    };
    let top = format!(
        r#"<header class="nmt-top"><div class="page-box nmt-top-row">{start}</div></header>"#
    );
    (absolute(top), absolute(foot(site, here, None)))
}

/// The language switch: a cell naming the language being read that opens a menu of every
/// published language, each linking to the same page in it (home for a page that is not
/// one of [`PAGES`]). The links are in the page as it is sent, so a reader without
/// scripts and a crawler still find every language. Nothing while there is only one.
pub(crate) fn languages(words: &Words, here: &Speaker<'_>, page: Option<&Page>) -> String {
    let published = words.published();
    if published.len() < 2 {
        return String::new();
    }
    let Some(target) = page.or_else(|| PAGES.first()) else {
        return String::new();
    };
    let label = html_escaped(&here.word("languages"));
    let mut out = format!(
        r#"<div class="nmt-lang"><button type="button" class="nmt-cell lang-open" data-nmt-menu="nmt-langs" aria-haspopup="menu" aria-label="{label}" title="{label}">{}<svg class="lang-chev" aria-hidden="true" focusable="false"><use href="/assets/ui/icons.svg#chevron-down"></use></svg></button><div class="nmt-menu" id="nmt-langs" popover role="menu" aria-label="{label}">"#,
        short(here.language)
    );
    for language in published {
        let name = words.speaker(language).word("language-name");
        let checked = *language == here.language;
        let _ = write!(
            out,
            r#"<a class="nmt-menu-item" role="menuitemradio" aria-checked="{checked}" href="{}" hreflang="{tag}" lang="{tag}" data-lang="{tag}">{}</a>"#,
            language.path(target),
            html_escaped(&name),
            tag = language.tag,
        );
    }
    out.push_str("</div></div>");
    out
}

/// The shared footer. English and Korean take it as the shared design wrote it; another
/// language takes the English one in its own words, its privacy page in that language.
/// The footer: 333's pages in the band above the shared row, then the shared row with its
/// words in the language being read and the privacy page of that language on this host.
fn foot(site: &Path, here: &Speaker<'_>, page: Option<&Page>) -> String {
    let language = here.language;
    let mut out = fragment(site, language, "foot.html");
    if shared_tag(language) == "en" && *language != ENGLISH {
        for (english, key) in FOOT_WORDS {
            out = out.replace(english, &format!(">{}<", html_escaped(&here.word(key))));
        }
    }
    if let Some(privacy) = PAGES.iter().find(|p| p.route == "privacy") {
        let shared = if shared_tag(language) == "ko" {
            language
        } else {
            &ENGLISH
        };
        out = out.replace(
            &format!(r#"href="{}""#, shared.url(privacy)),
            &format!(r#"href="{}""#, language.path(privacy)),
        );
    }
    let mut pages = String::from(r#"<ul class="page-box nmt-foot-pages">"#);
    for (route, key) in NAV {
        let Some(target) = PAGES.iter().find(|p| p.route == route) else {
            continue;
        };
        let current = if page.is_some_and(|p| p.route == route) {
            r#" aria-current="page""#
        } else {
            ""
        };
        let _ = write!(
            pages,
            r#"<li><a href="{}"{current}>{}</a></li>"#,
            language.path(target),
            html_escaped(&here.word(key))
        );
    }
    pages.push_str("</ul>");
    out.replacen(FOOT_LEAD, &pages, 1).trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn site() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../site")
    }

    /// Every English word the footer is translated from is in the shared footer, and
    /// every message that says it is in the English catalog.
    #[test]
    fn the_shared_footer_still_says_what_other_languages_translate() {
        let english = fragment(&site(), &ENGLISH, "foot.html");
        for (word, _) in FOOT_WORDS {
            assert!(
                english.contains(word),
                "the shared footer no longer says {word}"
            );
        }
        let privacy = PAGES
            .iter()
            .find(|p| p.route == "privacy")
            .expect("a privacy page");
        assert!(
            english.contains(&ENGLISH.url(privacy)),
            "the footer leads to 333's own privacy page"
        );
        assert!(
            english.contains(FOOT_LEAD),
            "the shared footer has no place for 333's pages"
        );
        for other in [
            "needmoretruth.com/terms",
            "needmoretruth.com/security",
            "needmoretruth.com/brand",
        ] {
            assert!(
                !english.contains(other),
                "the footer leads to {other}, which does not cover 333"
            );
        }
    }

    /// The name in the header links home: the shared start says the English and Korean
    /// home, which the header turns into the home of the language being read.
    #[test]
    fn the_shared_start_names_333_home() {
        for (tag, home) in [
            ("en", "https://the333.dev/"),
            ("ko", "https://the333.dev/ko/"),
        ] {
            let start =
                std::fs::read_to_string(site().join(FRAGMENTS).join(tag).join("start.html"))
                    .expect("ui build wrote the start");
            assert!(
                start.contains(&format!(r#"class="nmt-product" href="{home}""#)),
                "{tag}: the shared start does not link 333's home"
            );
        }
    }
}
