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
use crate::words::{Arg, Speaker, Words};

/// Where `ui build` writes the shared fragments, under the site directory.
const FRAGMENTS: &str = "assets/ui/chrome";

/// The pages the header and the footer name, in their order, with the message of each.
const NAV: [(&str, &str); 7] = [
    ("network", "nav-network"),
    ("status", "nav-status"),
    ("law", "nav-law"),
    ("scripture", "nav-scripture"),
    ("absolute", "nav-absolute"),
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

/// The words of the feedback sheet, each with the message that says it. The shared design
/// writes the sheet in English and Korean only, so the button hands it these in the
/// language being read (`data-words`).
const OPINION_WORDS: [(&str, &str); 54] = [
    ("open", "opinion-open"),
    ("title", "opinion-title"),
    ("label", "opinion-label"),
    ("placeholder", "opinion-placeholder"),
    ("attached", "opinion-attached"),
    ("shotAlt", "opinion-shot-alt"),
    ("marks", "opinion-marks"),
    ("circle", "opinion-circle"),
    ("arrow", "opinion-arrow"),
    ("paint", "opinion-paint"),
    ("text", "opinion-text"),
    ("textPlaceholder", "opinion-text-placeholder"),
    ("undo", "opinion-undo"),
    ("zoomIn", "opinion-zoom-in"),
    ("zoomOut", "opinion-zoom-out"),
    ("remove", "opinion-remove"),
    ("restore", "opinion-restore"),
    ("taking", "opinion-taking"),
    ("covered", "opinion-covered"),
    ("shotFailed", "opinion-shot-failed"),
    ("send", "opinion-send"),
    ("sending", "opinion-sending"),
    ("done", "opinion-done"),
    ("number", "opinion-number"),
    ("doneBody", "opinion-done-body"),
    ("follow", "opinion-follow"),
    ("empty", "opinion-empty"),
    ("tooLong", "opinion-too-long"),
    ("failed", "opinion-failed"),
    ("offline", "opinion-offline"),
    ("close", "opinion-close"),
    ("copyLink", "opinion-copy-link"),
    ("copiedLink", "opinion-copied-link"),
    ("doneAccount", "opinion-done-account"),
    ("doneLink", "opinion-done-link"),
    ("askTitle", "opinion-ask-title"),
    ("askLabel", "opinion-ask-label"),
    ("askPlaceholder", "opinion-ask-placeholder"),
    ("mail", "opinion-mail"),
    ("sent", "opinion-sent"),
    ("back", "opinion-back"),
    ("write", "opinion-write"),
    ("operator", "opinion-operator"),
    ("me", "opinion-me"),
    ("answered", "opinion-answered"),
    ("hasAnswer", "opinion-has-answer"),
    ("replyPlaceholder", "opinion-reply-placeholder"),
    ("attach", "opinion-attach"),
    ("withShot", "opinion-with-shot"),
    ("received", "opinion-received"),
    ("read", "opinion-read"),
    ("fixed", "opinion-fixed"),
    ("loading", "opinion-loading"),
    ("threadFailed", "opinion-thread-failed"),
];

/// What the shared feedback button says in English, and where its attributes for the sheet
/// begin. The test below fails when the shared design changes one.
const OPINION_TITLE: &str = "Send feedback";
const OPINION_OPEN: &str = ">Feedback<";
const OPINION_START: &str = r#"data-nmt-opinion="" "#;
/// Where the button leads in a browser that runs no scripts (the shared design's `noscript`).
const OPINION_PLAIN: &str = "/_nmt/fb/write?lang=en";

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
    version: &str,
    words: &Words,
    here: &Speaker<'_>,
    page: Option<&Page>,
) {
    // The feedback says which version of the site it was written on.
    let versioned = format!(
        r#"{OPINION_START}data-version="{}" "#,
        html_escaped(version)
    );
    filled.html(
        "top",
        top(site, words, here, page).replacen(OPINION_START, &versioned, 1),
    );
    filled.html("foot", foot(site, here, page));
}

/// The header: the shared start (lockup, 333's logo and name), the pages, the language
/// menu and the theme switch, with the feedback button before them.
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
    out.push_str(&opinion(site, here));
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

/// The feedback button, as the shared design draws it, with its name and its sheet's words
/// in the language being read. `assets/ui/opinion-start.js` opens the sheet.
fn opinion(site: &Path, here: &Speaker<'_>) -> String {
    let button = fragment(site, &ENGLISH, "opinion.html");
    let words: serde_json::Map<String, serde_json::Value> = OPINION_WORDS
        .iter()
        .filter_map(|(name, key)| {
            // The sheet writes the message's number itself, where `{n}` stands.
            let said = here.say(key, &[("n", Arg::Text("{n}".to_owned()))])?;
            Some(((*name).to_owned(), said.into()))
        })
        .collect();
    let title = html_escaped(&here.word("opinion-title"));
    // The page that takes feedback without scripts is written in English and Korean.
    let plain = match here.language.tag {
        "ko" => "/_nmt/fb/write?lang=ko",
        _ => OPINION_PLAIN,
    };
    button
        .trim()
        .replace(OPINION_TITLE, &title)
        .replace(
            OPINION_OPEN,
            &format!(">{}<", html_escaped(&here.word("opinion-open"))),
        )
        .replace(OPINION_PLAIN, plain)
        .replacen(
            OPINION_START,
            &format!(
                r#"{OPINION_START}data-words="{}" "#,
                html_escaped(&serde_json::Value::Object(words).to_string())
            ),
            1,
        )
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

    /// Every language's button is the shared one with its own name, and hands the sheet
    /// its words.
    #[test]
    fn the_feedback_button_speaks_every_language() {
        let words = Words::repository();
        for language in words.published() {
            let here = words.speaker(language);
            let button = opinion(&site(), &here);
            let title = html_escaped(&here.word("opinion-title"));
            for part in [
                format!(r#"aria-label="{title}" title="{title}""#),
                format!("<span>{}</span>", html_escaped(&here.word("opinion-open"))),
                r#"data-product="three""#.to_owned(),
                format!("&quot;title&quot;:&quot;{title}&quot;"),
                "{n}".to_owned(),
            ] {
                assert!(button.contains(&part), "{}: no {part}", language.tag);
            }
            // Without scripts the button is a link, as much in the page's language.
            let (_, plain) = button
                .split_once("<noscript>")
                .expect("a link without scripts");
            let lang = if language.tag == "ko" { "ko" } else { "en" };
            assert!(plain.contains(&format!("href=\"/_nmt/fb/write?lang={lang}\"")));
            assert!(plain.contains(&format!(">{}<", html_escaped(&here.word("opinion-open")))));
            assert!(plain.contains(&format!("title=\"{title}\"")));
        }
    }

    /// The sheet's own words are the ones handed over: none it says is missing here, and
    /// English and Korean say what the shared design says.
    #[test]
    fn the_feedback_sheet_is_handed_every_word_it_says() {
        let sheet = std::fs::read_to_string(site().join("assets/ui/opinion.js"))
            .expect("ui build wrote the sheet");
        let (_, json) = sheet
            .split_once("const WORDS = ")
            .expect("the sheet carries its words");
        let shared: serde_json::Value = serde_json::Deserializer::from_str(json)
            .into_iter()
            .next()
            .expect("its words")
            .expect("as JSON");
        let words = Words::repository();
        for language in words
            .published()
            .iter()
            .filter(|l| ["en", "ko"].contains(&l.tag))
        {
            let here = words.speaker(language);
            let mut said = shared[language.tag]["opinion"].clone();
            said["close"] = shared[language.tag]["action"]["close"].clone();
            for (name, word) in said.as_object().expect("words by name") {
                // Said only by a game, which tells the sheet where its player is.
                if name == "attachedPlay" {
                    continue;
                }
                let (_, key) = OPINION_WORDS
                    .iter()
                    .find(|(known, _)| known == name)
                    .unwrap_or_else(|| panic!("the sheet says {name}, which no message says"));
                if name != "attached" {
                    let ours = here.say(key, &[("n", Arg::Text("{n}".to_owned()))]);
                    assert_eq!(ours.as_deref(), word.as_str(), "{} {key}", language.tag);
                }
            }
        }
    }
}
