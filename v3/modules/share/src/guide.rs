//! The page that leads whoever is handed a part of 333: what to check, how to
//! install or start it. The whole copy carries a page of its own; a part takes the
//! same words from it for the computers it is for.

use crate::what::What;

/// The languages of the page: code, own name, title.
const LANGS: &str = include_str!("../../../standard/pack/copy/langs.txt");
/// The whole copy's words of each language, and what only a part says: an app handed on
/// as it was installed.
const WORDS: [(&str, &str, &str); 10] = [
    ("en", include_str!("../../../standard/pack/copy/start.html"), include_str!("../guide/en.html")),
    ("de", include_str!("../../../standard/pack/copy/start.de.html"), include_str!("../guide/de.html")),
    ("es", include_str!("../../../standard/pack/copy/start.es.html"), include_str!("../guide/es.html")),
    ("eo", include_str!("../../../standard/pack/copy/start.eo.html"), include_str!("../guide/eo.html")),
    ("fr", include_str!("../../../standard/pack/copy/start.fr.html"), include_str!("../guide/fr.html")),
    ("ru", include_str!("../../../standard/pack/copy/start.ru.html"), include_str!("../guide/ru.html")),
    ("ja", include_str!("../../../standard/pack/copy/start.ja.html"), include_str!("../guide/ja.html")),
    ("ko", include_str!("../../../standard/pack/copy/start.ko.html"), include_str!("../guide/ko.html")),
    ("zh-Hans", include_str!("../../../standard/pack/copy/start.zh-Hans.html"), include_str!("../guide/zh-Hans.html")),
    ("zh-Hant", include_str!("../../../standard/pack/copy/start.zh-Hant.html"), include_str!("../guide/zh-Hant.html")),
];
const FRAME: &str = include_str!("../../../standard/pack/copy/page.html");
const STYLE: &str = include_str!("../../../standard/pack/copy/page.css");
/// Shows the page in the language of whoever opens it.
const SCRIPT: &str = include_str!("../../../standard/pack/copy/start.js");
const MARK: [&str; 3] =
    [include_str!("../../../standard/assets/n.svg"), include_str!("../../../standard/assets/three.svg"), include_str!("../../../standard/assets/name.svg")];

/// The page, in every language at once.
pub(crate) const NAME: &str = "START-HERE.html";
/// Every page a version of 333 put beside an app: those before 0.333.7 had one of their
/// own in Korean.
pub(crate) const NAMES: [&str; 2] = [NAME, "START-HERE.ko.html"];

/// What a file handed on is, for its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page<'a> {
    /// Files of a release for one kind of computer.
    Part(What),
    /// The app as it was installed, for this target.
    App(&'a str),
    /// The node alone, for this target.
    Node(&'a str),
}

/// The text from `from` to the end of `to` after it.
fn cut<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    text.find(from).and_then(|a| text.get(a..)).and_then(|t| t.get(..t.find(to)? + to.len())).unwrap_or_default()
}

fn details<'a>(text: &'a str, os: &str) -> &'a str {
    cut(text, &format!("<details data-os=\"{os}\""), "</details>")
}

/// How a chip is written for people.
fn arch(target: &str) -> &'static str {
    match (target.starts_with("aarch64"), target.ends_with("-macos")) {
        (true, true) => "Apple silicon",
        (false, true) => "Intel",
        (true, false) => "ARM 64-bit",
        (false, false) => "x86 64-bit",
    }
}

/// The command that shows the numbers of the programs handed on for `target`.
fn numbers(page: Page<'_>) -> &'static str {
    match page {
        Page::App(t) if t.ends_with("-windows") => "Get-FileHash app\\333-standard.exe, app\\333-nano.exe | Format-List",
        Page::App(t) if t.ends_with("-macos") => "shasum -a 256 \"333 Standard.app/Contents/MacOS/333-standard\"",
        Page::App(_) => "sha256sum app/333-standard app/333-nano",
        _ => "sha256sum 333-nano 333-mod-share",
    }
}

/// The page of `page` in 333 `version`, every language in it.
pub(crate) fn text(version: &str, page: Page<'_>) -> String {
    let langs: Vec<Vec<&str>> = LANGS.lines().map(|l| l.split('|').collect()).collect();
    // English stands last and shows until another is chosen.
    let body: String = WORDS.iter().skip(1).chain(WORDS.first()).map(|(code, whole, own)| part(code, &langs, whole, own, page)).collect();
    // Without the page's own font, which is larger than all its words.
    let style = STYLE.lines().filter(|l| !l.starts_with("@font-face")).collect::<Vec<_>>().join("\n");
    let [a, b, c] = MARK.map(str::trim);
    FRAME
        .replace("{lang}", "en")
        .replace("{title}", "Start here")
        .replace("{style}", &style)
        .replace("{mark}", &format!("{a}<i></i>{b}{c}"))
        .replace("{back}", "")
        .replace("{up}", "")
        .replace("{start}", NAME)
        .replace("{body}", &format!("{body}<script>{}</script>", SCRIPT.trim()))
        .replace("{version}", version)
}

/// The words of `page` in the language `code`.
fn part(code: &str, langs: &[Vec<&str>], whole: &str, own: &str, page: Page<'_>) -> String {
    let (kind, check, steps) = match page {
        Page::Part(what) => {
            let os = match what {
                What::Windows => "win",
                What::Mac => "mac",
                What::Nano => "none",
                _ => "linux",
            };
            ("part", cut(whole, "<div class=\"check\">", "</div>"), details(whole, os).replacen("<details ", "<details open ", 1))
        }
        Page::App(t) => {
            let os = if t.ends_with("-windows") {
                "app-windows"
            } else if t.ends_with("-macos") {
                "app-mac"
            } else {
                "app-linux"
            };
            ("app", cut(own, "<div class=\"check\">", "</div>"), details(own, os).to_string())
        }
        // Its files are those of a release, whose numbers SHA256SUMS lists.
        Page::Node(_) => ("app", cut(whole, "<div class=\"check\">", "</div>"), details(own, "node").to_string()),
    };
    let target = if let Page::App(t) | Page::Node(t) = page { t } else { "" };
    let head = head(own, kind);
    // What to do next, from the end of the whole copy's steps to the end of their column.
    let next = whole.rfind("</details>").and_then(|a| whole.get(a + "</details>".len()..)).and_then(|t| t.split("</section>").next()).unwrap_or_default();
    let others: Vec<String> = langs
        .iter()
        .filter_map(|l| Some((l.first()?, l.get(1)?)))
        .filter(|(c, _)| **c != code)
        .map(|(c, name)| format!("<a href=\"#{c}\" lang=\"{c}\">{name}</a>"))
        .collect();
    let title = langs.iter().find(|l| l.first() == Some(&code)).and_then(|l| l.get(2)).copied().unwrap_or_default();
    format!("<div class=\"in\" id=\"{code}\" lang=\"{code}\" data-title=\"{title}\">\n{head}\n<p class=\"lang\">{}</p>\n<section>\n{check}\n{steps}\n{next}</section>\n</div>\n", others.join(" "))
        .replace("{hash}", numbers(page))
        .replace("{arch}", if target.is_empty() { "" } else { arch(target) })
        .replace("{target}", target)
}

/// The heading of the pages of `kind` and the line under it.
fn head<'a>(own: &'a str, kind: &str) -> &'a str {
    cut(own, &format!("<h1 data-t=\"{kind}\">"), "</p>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_whole_in_every_language() {
        assert!(LANGS.lines().map(|l| l.split('|').next().unwrap_or_default()).all(|c| WORDS.iter().any(|(w, ..)| *w == c)));
        assert_eq!(LANGS.lines().count(), WORDS.len());
        let apps = ["x86_64-linux", "x86_64-windows", "aarch64-macos"];
        let all = What::PARTS.map(Page::Part).into_iter().chain(apps.map(Page::App)).chain([Page::Node("x86_64-linux")]);
        for page in all {
            let text = text("0.333.2", page);
            for (code, ..) in WORDS {
                let own = cut(&text, &format!("<div class=\"in\" id=\"{code}\""), "</section>");
                assert!(own.contains("<h1") && own.contains("class=\"check\"") && own.contains("<details") && own.contains("<h2>"), "{page:?} {code}");
                assert!(own.contains("<li>") && own.matches("href=\"#").count() == 9, "{page:?} {code}");
            }
            for left in ["{version}", "{hash}", "{arch}", "{target}", "{body}", "{style}", "{mark}", "{langs}"] {
                assert!(!text.contains(left), "{page:?}: {left}");
            }
            // It names no folder this file does not have.
            assert!(!text.contains("href=\"read/") && !text.contains("href=\"source/"), "{page:?}");
        }
    }
}
