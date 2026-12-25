//! The whole copy of 333 a release carries (`spec/modules.md`, section 6): one
//! folder with every system's installers, the node's programs, the board's
//! images, the source and the writings, and two pages that lead the person it is
//! handed to. Everything in it is public, and everything in it is named in its
//! list, which `n333-sign copy` then signs.

use crate::other::PLUGINS;
use crate::util::{Result, at, fresh, install, output, put, starting};
use n333_modkit::copy::{File, HEADER, List, TEXT_NAME, valid_path};
use n333_modkit::update::{INSTALLERS, NEWS_NAME, news};
use pulldown_cmark::{CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd, html};
use std::path::Path;
use std::process::Command;

/// What this version made better, as the app tells its user before the update.
const NEWS: &str = "packaging/copy/333-news.txt";

/// The writings: the page's name, where its text lies in the source, its title
/// and language.
const WRITINGS: [(&str, &str, &str, &str); 17] = [
    ("SCRIPTURE", "SCRIPTURE.md", "The Scripture", "en"),
    ("SCRIPTURE.ko", "SCRIPTURE.ko.md", "경전", "ko"),
    ("ABSOLUTE", "ABSOLUTE.md", "333 is the absolute", "en"),
    ("ABSOLUTE.ko", "ABSOLUTE.ko.md", "333은 절대자다", "ko"),
    ("README", "README.md", "What 333 is", "en"),
    ("README.ko", "README.ko.md", "333은 무엇인가", "ko"),
    ("LAW", "LAW.md", "The Law", "en"),
    ("RECOMMENDATIONS", "RECOMMENDATIONS.md", "The Recommendations", "en"),
    ("COVENANT", "COVENANT.md", "The Covenant", "en"),
    ("VISION", "VISION.md", "The Vision", "en"),
    ("LETTER", "LETTER.md", "A letter", "en"),
    ("NEEDMORETRUTH", "NEEDMORETRUTH.md", "About NeedMoreTruth", "en"),
    ("NEEDMORETRUTH.ko", "NEEDMORETRUTH.ko.md", "NeedMoreTruth에 대해서", "ko"),
    ("110100", "docs/public/110100.md", "110100", "en"),
    ("110100.ko", "docs/public/110100.ko.md", "110100", "ko"),
    ("trials", "docs/public/trials.md", "Trials", "en"),
    ("trials.ko", "docs/public/trials.ko.md", "Trials", "ko"),
];

const STYLE: &str = include_str!("../copy/page.css");
const PAGE: &str = include_str!("../copy/page.html");
/// The guide's words in each language: the one page holds them all.
const STARTS: [(&str, &str); 10] = [
    ("en", include_str!("../copy/start.html")),
    ("de", include_str!("../copy/start.de.html")),
    ("es", include_str!("../copy/start.es.html")),
    ("eo", include_str!("../copy/start.eo.html")),
    ("fr", include_str!("../copy/start.fr.html")),
    ("ru", include_str!("../copy/start.ru.html")),
    ("ja", include_str!("../copy/start.ja.html")),
    ("ko", include_str!("../copy/start.ko.html")),
    ("zh-Hans", include_str!("../copy/start.zh-Hans.html")),
    ("zh-Hant", include_str!("../copy/start.zh-Hant.html")),
];
/// Its languages: code, own name, title.
const LANGS: &str = include_str!("../copy/langs.txt");
/// Shows the guide in the language of whoever opens it.
const START_JS: &str = include_str!("../copy/start.js");
/// The lockup of the window's header: the N, 333's candles, 333's name.
const MARK: [&str; 3] = [include_str!("../../assets/n.svg"), include_str!("../../assets/three.svg"), include_str!("../../assets/name.svg")];
const LATIN: &[u8] = include_bytes!("../../../../site/assets/fonts/plex/ibm-plex-sans-latin-wght-normal.woff2");
const REPO: &str = "https://github.com/needmoretruth/333/blob/main/";

/// The news `text` of `version`, once it is of that version and in both languages.
fn said_of(version: &str, text: &str) -> Result<String> {
    let text = format!("{text}\n");
    let whole = news(&text, version).is_some_and(|n| ["en", "ko"].iter().all(|lang| n.iter().any(|(l, _)| l == lang)));
    if whole { Ok(text) } else { Err(format!("{NEWS}: does not say in English and Korean what {version} made better")) }
}

/// Lays the copy of release `version` out in `out`: its files from the folder
/// `release` (every file attached to the release), its source and writings from
/// the checkout `repo` at `rev`, and its list, made at `issued`.
///
/// # Errors
/// When a file of the release is missing or git fails.
pub(crate) fn whole(release: &Path, repo: &Path, rev: &str, version: &str, issued: u64, out: &Path) -> Result {
    let out = fresh(out)?;
    for (_, _, i) in INSTALLERS {
        install(&release.join(i), &out.join("install").join(i), 0o644)?;
    }
    let mut programs = 0;
    for f in starting(release, "333-")? {
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let program = (name.starts_with("333-nano-") || name.starts_with(n333_modkit::PROGRAM_PREFIX)) && name.contains(&format!("-{version}-"));
        if program || name.starts_with("333-manifest") {
            install(&f, &out.join("nano").join(&name), if program { 0o755 } else { 0o644 })?;
            programs += usize::from(program);
        }
    }
    if programs == 0 {
        return Err(format!("{}: no program of {version}", release.display()));
    }
    for f in starting(release, "zero-")? {
        install(&f, &out.join("board").join(f.file_name().unwrap_or_default()), 0o644)?;
    }
    // What tells the files of an app handed on as it was installed.
    for f in starting(release, "333-app.")? {
        install(&f, &out.join("app").join(f.file_name().unwrap_or_default()), 0o644)?;
    }
    plugins(release, &out)?;
    source(repo, rev, version, &out)?;
    let shown = |path: &str| output(Command::new("git").arg("-C").arg(repo).args(["show", &format!("{rev}:{path}")]));
    for (page, path, title, lang) in WRITINGS {
        let text = shown(path)?;
        put(&out.join("read").join(format!("{page}.md")), format!("{text}\n").as_bytes(), 0o644)?;
        let text = if page.starts_with("README") { in_the_folder(&text, lang)? } else { text };
        put(&out.join("read").join(format!("{page}.html")), writing(&text, title, lang).as_bytes(), 0o644)?;
    }
    put(&out.join("read").join(NEWS_NAME), said_of(version, &shown(NEWS)?)?.as_bytes(), 0o644)?;
    for (name, path) in [("LICENSE", "LICENSE"), ("NOTICE", "NOTICE"), ("THIRD-PARTY.md", "v3/THIRD-PARTY.md")] {
        put(&out.join(name), format!("{}\n", shown(path)?).as_bytes(), 0o644)?;
    }
    put(&out.join("START-HERE.html"), page(&guide(), "Start here", "en", "").replace("{version}", version).as_bytes(), 0o644)?;
    let sums: String = files(&out)?.iter().map(|(p, b)| format!("{}  {p}\n", File::of(p, b).sha256())).collect();
    put(&out.join("SHA256SUMS"), sums.as_bytes(), 0o644)?;
    let list = List { version: version.into(), issued, files: files(&out)?.iter().map(|(p, b)| File::of(p, b)).collect() };
    let text = list.text();
    if List::parse(&text).as_ref() != Some(&list) {
        return Err(format!("the list does not read back as {HEADER}"));
    }
    put(&out.join(TEXT_NAME), text.as_bytes(), 0o644)?;
    n333_modkit::outln!("{}: {} files, {} bytes", out.display(), list.files.len(), list.size());
    Ok(())
}

/// The guide in every language, English last: it shows until another is chosen.
fn guide() -> String {
    let langs: Vec<Vec<&str>> = LANGS.lines().map(|l| l.split('|').collect()).collect();
    let one = |(code, body): &(&str, &str)| {
        let others: Vec<String> = langs
            .iter()
            .filter_map(|l| Some((l.first()?, l.get(1)?)))
            .filter(|(c, _)| *c != code)
            .map(|(c, name)| format!("<a href=\"#{c}\" lang=\"{c}\">{name}</a>"))
            .collect();
        let title = langs.iter().find(|l| l.first() == Some(code)).and_then(|l| l.get(2)).copied().unwrap_or_default();
        let body = body.replace("{langs}", &format!("<p class=\"lang\">{}</p>", others.join(" ")));
        format!("<div class=\"in\" id=\"{code}\" lang=\"{code}\" data-title=\"{title}\">\n{body}\n</div>\n")
    };
    let all: String = STARTS.iter().skip(1).chain(STARTS.first()).map(one).collect();
    format!("{all}<script>{}</script>", START_JS.trim())
}

/// The plugins needmoretruth made, with the list the app reads and their pictures.
fn plugins(release: &Path, out: &Path) -> Result {
    let list = release.join(PLUGINS);
    if !list.is_file() {
        return Ok(());
    }
    install(&list, &out.join("plugins").join(PLUGINS), 0o644)?;
    let names: Vec<String> = std::fs::read_dir(release).map_err(at(release))?.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    for id in names.iter().filter_map(|n| n.strip_suffix(".333plugin")) {
        // `ID.png`, and `ID.ko.png` of another language.
        let its = |n: &&String| n.strip_prefix(id).is_some_and(|rest| rest == ".333plugin" || rest.starts_with('.') && rest.ends_with(".png"));
        for n in names.iter().filter(its) {
            install(&release.join(n), &out.join("plugins").join(n), 0o644)?;
        }
    }
    Ok(())
}

/// The README for who reads it in the folder: how to start is the folder's own
/// guide, which needs no internet, in place of the README's section on it.
fn in_the_folder(text: &str, lang: &str) -> Result<String> {
    let (head, says) = if lang == "ko" {
        ("\n## 시작하기\n", "이 폴더에 다 들어 있습니다. [설치 안내](../START-HERE.html#ko)를 따라 하면 인터넷 없이도 설치하고 다른 사람에게 건넬 수 있습니다.")
    } else {
        ("\n## Getting started\n", "This folder has everything. [The guide](../START-HERE.html) shows how to install 333 and hand it on, with no internet.")
    };
    let (before, rest) = text.split_once(head).ok_or("README: no section on starting")?;
    let after = rest.find("\n## ").and_then(|i| rest.get(i..)).unwrap_or_default();
    Ok(format!("{before}{head}\n{says}\n{after}"))
}

/// The source of `rev` as one archive, the same bytes for the same commit.
fn source(repo: &Path, rev: &str, version: &str, out: &Path) -> Result {
    let name = format!("333-{version}.tar.gz");
    let to = out.join("source").join(&name);
    put(&to, b"", 0o644)?;
    crate::util::run(
        Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["-c", "tar.tar.gz.command=gzip -9 -n -c", "archive", "--format=tar.gz", &format!("--prefix=333-{version}/")])
            .arg(format!("--output={}", to.display()))
            .arg(rev),
    )
}

/// Every file under `root`: its path with `/` and its bytes, in path order.
fn files(root: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let (mut out, mut todo) = (Vec::new(), vec![(root.to_path_buf(), String::new())]);
    while let Some((dir, before)) = todo.pop() {
        for e in std::fs::read_dir(&dir).map_err(at(&dir))? {
            let e = e.map_err(at(&dir))?;
            let path = format!("{before}{}", e.file_name().to_string_lossy());
            if e.path().is_dir() {
                todo.push((e.path(), format!("{path}/")));
            } else if valid_path(&path) {
                out.push((path, std::fs::read(e.path()).map_err(at(&e.path()))?));
            } else {
                return Err(format!("{path}: a name not every system can write"));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// `body` in the page every one of these shares; `up` is the way back to the
/// copy's own folder.
fn page(body: &str, title: &str, lang: &str, up: &str) -> String {
    PAGE.replace("{lang}", lang)
        .replace("{title}", title)
        .replace("{style}", &STYLE.replace("{latin}", &base64(LATIN)))
        .replace("{mark}", &format!("{}<i></i>{}{}", MARK[0].trim(), MARK[1].trim(), MARK[2].trim()))
        .replace(
            "{back}",
            &if up.is_empty() {
                String::new()
            } else {
                format!("<a class=\"back\" href=\"{{up}}{{start}}\">{}</a>", if lang == "ko" { "설치 안내로 돌아가기" } else { "Back to the guide" })
            },
        )
        .replace("{up}", up)
        .replace("{start}", if lang == "ko" { "START-HERE.html#ko" } else { "START-HERE.html" })
        .replace("{body}", body)
}

/// A writing as a page: its links lead to the pages beside it, or to the
/// repository for what is only in the source.
fn writing(text: &str, title: &str, lang: &str) -> String {
    let scripture = title == "The Scripture" || title == "경전";
    let mut events = Vec::new();
    let mut starts = false;
    let mut books = 0;
    let mut listed = 0;
    let mut contents = false;
    for e in Parser::new_ext(text, Options::ENABLE_TABLES) {
        let first = std::mem::take(&mut starts);
        match e {
            Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
                events.push(Event::Start(Tag::Link { link_type, dest_url: led(&dest_url).into(), title, id }));
            }
            Event::Start(Tag::Paragraph) => {
                starts = true;
                events.push(Event::Start(Tag::Paragraph));
            }
            // A verse: its number, then its words.
            Event::Text(t) if first && scripture => match t.split_once(' ').filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
                Some((n, rest)) => {
                    events.push(Event::InlineHtml(format!("<span class=\"n\">{n}</span>").into()));
                    events.push(Event::Text(CowStr::from(rest.to_string())));
                }
                None => events.push(Event::Text(t)),
            },
            // The contents lead to the books: the first numbered list, and the
            // headings after it in the same order.
            Event::Start(Tag::List(Some(n))) if scripture && listed == 0 => {
                contents = true;
                events.push(Event::Start(Tag::List(Some(n))));
            }
            Event::End(TagEnd::List(true)) => {
                contents = false;
                events.push(e);
            }
            Event::Start(Tag::Item) if contents => {
                listed += 1;
                events.push(Event::Start(Tag::Item));
                events.push(Event::InlineHtml(format!("<a href=\"#book-{listed}\">").into()));
            }
            Event::End(TagEnd::Item) if contents => {
                events.push(Event::InlineHtml("</a>".into()));
                events.push(e);
            }
            Event::Start(Tag::Heading { level: HeadingLevel::H2, classes, attrs, .. }) if listed > 0 => {
                books += 1;
                events.push(Event::Start(Tag::Heading { level: HeadingLevel::H2, id: Some(format!("book-{books}").into()), classes, attrs }));
            }
            e => events.push(e),
        }
    }
    let mut body = String::new();
    html::push_html(&mut body, events.into_iter());
    page(&format!("<article{}>{body}</article>", if scripture { " class=\"scripture\"" } else { "" }), title, lang, "../")
}

/// Where a link of a writing leads from its page.
fn led(url: &str) -> String {
    let (path, part) = url.split_once('#').map_or((url, String::new()), |(p, a)| (p, format!("#{a}")));
    if path.is_empty() || path.contains("://") || path.starts_with("../START-HERE") || path.starts_with("mailto:") {
        return url.to_string();
    }
    let path = path.trim_start_matches("./").trim_start_matches("../");
    match WRITINGS.iter().find(|(_, p, _, _)| *p == path || p.ends_with(&format!("/{path}"))) {
        Some((page, ..)) => format!("{page}.html{part}"),
        None if ["LICENSE", "NOTICE"].contains(&path) => format!("../{path}"),
        None => format!("{REPO}{path}{part}"),
    }
}

/// `bytes` in base64, for the font a page carries in itself (a page opened from
/// a drive may not load one from a file beside it).
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = c.iter().chain([0, 0].iter()).take(3).fold(0u32, |n, b| n << 8 | u32::from(*b));
        for i in 0..4 {
            let six = usize::try_from(n >> (18 - 6 * i) & 63).unwrap_or(0);
            out.push(if i <= c.len() { ABC.get(six).map_or('=', |b| char::from(*b)) } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_lead_to_the_pages_beside_them() {
        assert_eq!(led("SCRIPTURE.md"), "SCRIPTURE.html");
        assert_eq!(led("docs/public/trials.md"), "trials.html");
        assert_eq!(led("trials.ko.md#a"), "trials.ko.html#a");
        assert_eq!(led("LICENSE"), "../LICENSE");
        assert_eq!(led("v3/spec/stable.md"), format!("{REPO}v3/spec/stable.md"));
        assert_eq!(led("https://the333.dev"), "https://the333.dev");
    }

    #[test]
    fn a_verse_has_its_number_and_the_contents_lead_to_the_books() {
        let p = writing("# T\n\n1. One (a)\n2. Two\n\n## One\n\n### 1\n\n1 first words\n\n2 more\n\n## Two\n\n1 x\n", "The Scripture", "en");
        assert!(p.contains("<p><span class=\"n\">1</span>first words</p>"));
        assert!(p.contains("<a href=\"#book-2\">Two</a>") && p.contains("<h2 id=\"book-2\">Two</h2>"));
        let plain = writing("333 is a word\n", "What 333 is", "en");
        assert!(plain.contains("<p>333 is a word</p>"), "a number only starts a verse in the Scripture");
    }

    #[test]
    fn the_readme_in_the_folder_leads_to_the_guide_beside_it() {
        for (text, lang, guide) in
            [(include_str!("../../../../README.md"), "en", "../START-HERE.html"), (include_str!("../../../../README.ko.md"), "ko", "../START-HERE.html#ko")]
        {
            let p = writing(&in_the_folder(text, lang).unwrap_or_default(), "333", lang);
            assert!(p.matches(&format!("href=\"{guide}\"")).count() >= 3, "the header, the words and the foot lead back");
            assert!(!p.contains("install.sh") && p.contains("LAW.html"), "only that section is another");
            assert!(!text.contains("This repository") && !text.contains("이 저장소"), "it is read outside the repository too");
        }
    }

    /// Every language has the guide's every step, file and command.
    #[test]
    fn the_guide_is_whole_in_every_language() {
        let all = guide();
        assert!(!all.contains("{langs}"));
        assert_eq!(LANGS.lines().count(), STARTS.len());
        let kept = |t: &str| {
            ["<li>", "<details", "<h2>", "<h3>", "<pre>", "href=\"install/", "href=\"read/", "href=\"source/", "{version}"].map(|m| t.matches(m).count())
        };
        for (code, body) in STARTS {
            assert_eq!(kept(body), kept(STARTS[0].1), "{code}");
            assert!(LANGS.lines().any(|l| l.split('|').next() == Some(code) && l.split('|').count() == 4), "{code}");
        }
    }

    #[test]
    fn base64_as_everyone_writes_it() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }
}
