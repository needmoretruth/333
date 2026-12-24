//! The page that leads whoever is handed a part of 333: what to check, how to
//! install or start it. The whole copy carries a page of its own; a part takes the
//! same words from it for the computers it is for.

use crate::what::What;

/// The whole copy's pages, their frame and their look.
const WHOLE: [&str; 2] = [include_str!("../../../standard/pack/copy/start.html"), include_str!("../../../standard/pack/copy/start.ko.html")];
const FRAME: &str = include_str!("../../../standard/pack/copy/page.html");
const STYLE: &str = include_str!("../../../standard/pack/copy/page.css");
const MARK: [&str; 3] =
    [include_str!("../../../standard/assets/n.svg"), include_str!("../../../standard/assets/three.svg"), include_str!("../../../standard/assets/name.svg")];
/// What only a part says: an app handed on as it was installed.
const OWN: [&str; 2] = [include_str!("../guide/en.html"), include_str!("../guide/ko.html")];

/// The names of the pages, English and Korean.
pub(crate) const NAMES: [&str; 2] = ["START-HERE.html", "START-HERE.ko.html"];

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

/// The pages of `page` in 333 `version`: their names and texts.
#[allow(clippy::too_many_lines, reason = "the words of every page, side by side")]
pub(crate) fn pages(version: &str, page: Page<'_>) -> [(&'static str, String); 2] {
    let one = |i: usize| {
        let (whole, own) = (WHOLE.get(i).copied().unwrap_or_default(), OWN.get(i).copied().unwrap_or_default());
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
        let (Page::App(target) | Page::Node(target)) = page else {
            return (head(own, kind), check, steps, "", "");
        };
        (head(own, kind), check, steps, arch(target), target)
    };
    [0, 1].map(|i| {
        let ko = i == 1;
        let (head, check, steps, arch, target) = one(i);
        let name = NAMES.get(i).copied().unwrap_or_default();
        let other = if ko {
            "<p class=\"lang\"><a href=\"START-HERE.html\" lang=\"en\">Read in English</a></p>"
        } else {
            "<p class=\"lang\"><a href=\"START-HERE.ko.html\" lang=\"ko\">한국어로 보기</a></p>"
        };
        let whole = WHOLE.get(i).copied().unwrap_or_default();
        // What to do next, from the end of the whole copy's steps to the end of
        // their column.
        let next = whole.rfind("</details>").and_then(|a| whole.get(a + "</details>".len()..)).and_then(|t| t.split("</section>").next()).unwrap_or_default();
        let body = format!("{head}\n{other}\n<section>\n{check}\n{steps}\n{next}</section>")
            .replace("{hash}", numbers(page))
            .replace("{arch}", arch)
            .replace("{target}", target);
        // Without the page's own font, which is larger than all its words.
        let style = STYLE.lines().filter(|l| !l.starts_with("@font-face")).collect::<Vec<_>>().join("\n");
        let [a, b, c] = MARK.map(str::trim);
        let text = FRAME
            .replace("{lang}", if ko { "ko" } else { "en" })
            .replace("{title}", if ko { "여기서 시작하세요" } else { "Start here" })
            .replace("{style}", &style)
            .replace("{mark}", &format!("{a}<i></i>{b}{c}"))
            .replace("{back}", "")
            .replace("{up}", "")
            .replace("{start}", name)
            .replace("{body}", &body)
            .replace("{version}", version);
        (name, text)
    })
}

/// The heading of the pages of `kind` and the line under it.
fn head<'a>(own: &'a str, kind: &str) -> &'a str {
    cut(own, &format!("<h1 data-t=\"{kind}\">"), "</p>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_whole_in_both_languages() {
        let apps = ["x86_64-linux", "x86_64-windows", "aarch64-macos"];
        let all = What::PARTS.map(Page::Part).into_iter().chain(apps.map(Page::App)).chain([Page::Node("x86_64-linux")]);
        for page in all {
            for (name, text) in pages("0.333.2", page) {
                assert!(text.contains("<h1") && text.contains("class=\"check\"") && text.contains("<details") && text.contains("<h2>"), "{page:?} {name}");
                for left in ["{version}", "{hash}", "{arch}", "{target}", "{body}", "{style}", "{mark}"] {
                    assert!(!text.contains(left), "{page:?} {name}: {left}");
                }
                // It names no folder this file does not have.
                assert!(!text.contains("href=\"read/") && !text.contains("href=\"source/"), "{page:?} {name}");
            }
        }
    }
}
