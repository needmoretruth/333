//! A page's body written as Markdown elsewhere and copied in as it is: the privacy policy,
//! the scripture and the definition of the absolute.
//!
//! The file is the one source, so it is never edited to suit the site. What the site
//! needs is done while it is turned into HTML instead:
//!
//! - a bare web address or e-mail address in the text becomes a link, as a reader of the
//!   original expects it to (CommonMark itself links only `<…>`);
//! - each line of a paragraph stays a line (`Version:` and `Effective:` are two);
//! - `**bold**` closed right before Korean, Japanese or Chinese is bold too. CommonMark
//!   will not close it after punctuation unless a space or punctuation follows
//!   (`**OVH Hosting Inc.**는`), so it was left as asterisks on the Korean page;
//! - any HTML in the file is shown as text, never put into the page as markup;
//! - a book is shaped further by [`super::book`].

use std::path::Path;

use pulldown_cmark::{CowStr, Event, LinkType, Parser, Tag, TagEnd, TextMergeStream, html};

use crate::site::{ENGLISH, Language, Text};

/// The body of a page in `language`, from its text in that language or else in English:
/// the language whose words it is, and the HTML. `None` if neither can be read.
pub(crate) fn read(
    site: &Path,
    text: Text,
    language: &'static Language,
) -> Option<(&'static Language, String)> {
    [language, &ENGLISH].into_iter().find_map(|from| {
        let markdown = std::fs::read_to_string(text.file(site, from)).ok()?;
        let html = if text.is_book() {
            book_html(&markdown)
        } else {
            to_html(&markdown)
        };
        Some((from, html))
    })
}

/// Markdown as HTML, the way [this module](self) says.
pub(crate) fn to_html(markdown: &str) -> String {
    write_html(
        super::book::without_language_link(events(markdown)),
        markdown.len(),
    )
}

/// A book as HTML: as [`to_html`], then shaped as [`super::book`] says.
pub(crate) fn book_html(markdown: &str) -> String {
    write_html(super::book::shaped(events(markdown)), markdown.len())
}

/// The events of `markdown`, changed the way [this module](self) says.
fn events(markdown: &str) -> Vec<Event<'_>> {
    let mut events = Vec::new();
    let mut in_link = false;
    for event in TextMergeStream::new(Parser::new(markdown)) {
        match event {
            Event::Start(Tag::Link { .. }) => {
                in_link = true;
                events.push(event);
            }
            Event::End(TagEnd::Link) => {
                in_link = false;
                events.push(event);
            }
            Event::Text(text) if !in_link => bolded(&text, &mut events),
            Event::SoftBreak => events.push(Event::HardBreak),
            Event::Html(raw) | Event::InlineHtml(raw) => events.push(Event::Text(raw)),
            other => events.push(other),
        }
    }
    events
}

/// The HTML of `events`, from Markdown `length` bytes long.
fn write_html(events: Vec<Event<'_>>, length: usize) -> String {
    let mut out = String::with_capacity(length * 3 / 2);
    html::push_html(&mut out, events.into_iter());
    out
}

/// Text, with each `**…**` pair CommonMark left unclosed made bold, and its addresses
/// made links.
fn bolded<'a>(text: &str, events: &mut Vec<Event<'a>>) {
    let mut rest = text;
    while let Some((before, inside, after)) = bold_in(rest) {
        linked(before, events);
        events.push(Event::Start(Tag::Strong));
        linked(inside, events);
        events.push(Event::End(TagEnd::Strong));
        rest = after;
    }
    linked(rest, events);
}

/// The first `**…**` pair whose inside neither begins nor ends with a space.
fn bold_in(text: &str) -> Option<(&str, &str, &str)> {
    let open = text.find("**")?;
    let from = open + 2;
    let close = from + text.get(from..)?.find("**")?;
    let inside = text.get(from..close)?;
    let tight = !inside.is_empty() && inside.trim() == inside;
    tight.then(|| Some((text.get(..open)?, inside, text.get(close + 2..)?)))?
}

/// Text, with each bare address in it made a link.
fn linked<'a>(text: &str, events: &mut Vec<Event<'a>>) {
    let mut plain = String::new();
    for run in runs(text) {
        let Some((before, address, after)) = address_in(run) else {
            plain.push_str(run);
            continue;
        };
        plain.push_str(before);
        if !plain.is_empty() {
            events.push(Event::Text(CowStr::from(std::mem::take(&mut plain))));
        }
        // The HTML writer puts `mailto:` in front of an e-mail link's address itself.
        let link_type = if address.contains("://") {
            LinkType::Autolink
        } else {
            LinkType::Email
        };
        events.push(Event::Start(Tag::Link {
            link_type,
            dest_url: CowStr::from(address.to_owned()),
            title: CowStr::from(""),
            id: CowStr::from(""),
        }));
        events.push(Event::Text(CowStr::from(address.to_owned())));
        events.push(Event::End(TagEnd::Link));
        plain.push_str(after);
    }
    if !plain.is_empty() {
        events.push(Event::Text(CowStr::from(plain)));
    }
}

/// The text cut where it turns from printable ASCII to anything else and back. An address
/// is printable ASCII, so it never spans two pieces; Korean right after one ends it.
fn runs(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut ascii = None;
    for (at, character) in text.char_indices() {
        let this = character.is_ascii_graphic();
        if ascii.is_some_and(|was| was != this) {
            pieces.push(text.get(start..at).unwrap_or_default());
            start = at;
        }
        ascii = Some(this);
    }
    pieces.push(text.get(start..).unwrap_or_default());
    pieces
}

/// The first web or e-mail address in a run of printable ASCII, with what is before and
/// after it.
fn address_in(run: &str) -> Option<(&str, &str, &str)> {
    let (start, end) = web_address(run).or_else(|| email_address(run))?;
    Some((run.get(..start)?, run.get(start..end)?, run.get(end..)?))
}

/// Where an `http://` or `https://` address begins and ends. Punctuation that ends a
/// sentence is not part of it, and neither is a closing parenthesis it did not open.
fn web_address(run: &str) -> Option<(usize, usize)> {
    let start = run.find("https://").or_else(|| run.find("http://"))?;
    let mut end = run.len();
    let rest = run.get(start..)?;
    if let Some(cut) = rest.find(['<', '>', '"']) {
        end = start + cut;
    }
    loop {
        let address = run.get(start..end)?;
        let last = address.chars().last()?;
        let unopened = last == ')' && address.matches(')').count() > address.matches('(').count();
        if !(".,;:!?'".contains(last) || unopened) {
            break;
        }
        end -= 1;
    }
    let scheme = run.get(start..end)?.find("://")? + 3;
    (end > start + scheme).then_some((start, end))
}

/// Where a `name@example.com` address begins and ends.
fn email_address(run: &str) -> Option<(usize, usize)> {
    let at = run.find('@')?;
    let local = |byte: u8| byte.is_ascii_alphanumeric() || b"._%+-".contains(&byte);
    let domain = |byte: u8| byte.is_ascii_alphanumeric() || b".-".contains(&byte);
    let before = run.get(..at)?.as_bytes();
    let start = at - before.iter().rev().take_while(|byte| local(**byte)).count();
    let after = run.get(at + 1..)?;
    let mut host = after.get(..after.bytes().take_while(|byte| domain(*byte)).count())?;
    host = host.trim_end_matches(['.', '-']);
    let found = start < at && host.contains('.') && !host.starts_with('.');
    found.then_some((start, at + 1 + host.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_lists_bold_and_bare_addresses_become_html() {
        let html = to_html(
            "# Title\n\nVersion: 1\nEffective: 2\n\n## One\n\n- a **bold** item\n\n\
             Write to me@example.com, in English.\n\n\
             Its policy (https://example.com/privacy/) applies.\n\n<script>x</script>\n",
        );
        assert!(html.contains("<h1>Title</h1>"), "{html}");
        assert!(
            html.contains("<p>Version: 1<br />\nEffective: 2</p>"),
            "{html}"
        );
        assert!(html.contains("<h2>One</h2>"));
        assert!(html.contains("<li>a <strong>bold</strong> item</li>"));
        assert!(
            html.contains(r#"Write to <a href="mailto:me@example.com">me@example.com</a>, in"#)
        );
        assert!(html.contains(
            r#"policy (<a href="https://example.com/privacy/">https://example.com/privacy/</a>) applies."#
        ));
        assert!(html.contains("&lt;script&gt;x&lt;/script&gt;") && !html.contains("<script>"));
        let korean = to_html(
            "**백업.** 사본은 **Cloudflare, Inc.**에 둡니다. 2 ** 3 ** 4
",
        );
        assert_eq!(
            korean,
            "<p><strong>백업.</strong> 사본은 <strong>Cloudflare, Inc.</strong>에 둡니다. 2 ** 3 ** 4</p>
"
        );
    }

    #[test]
    fn an_address_ends_where_korean_or_punctuation_begins() {
        let html = to_html(
            "방침(https://example.com/p/)이 적용됩니다. me@example.com로 연락. \
             a@b.ca. x@y.com(영어)\n",
        );
        assert!(
            html.contains(r#"방침(<a href="https://example.com/p/">https://example.com/p/</a>)이"#),
            "{html}"
        );
        assert!(html.contains(r#"<a href="mailto:me@example.com">me@example.com</a>로"#));
        assert!(html.contains(r#"<a href="mailto:a@b.ca">a@b.ca</a>."#));
        assert!(html.contains(r#"<a href="mailto:x@y.com">x@y.com</a>(영어)"#));
        assert_eq!(
            to_html("no @ here, nor https:// alone\n"),
            "<p>no @ here, nor https:// alone</p>\n"
        );
    }

    #[test]
    fn the_repository_policy_is_read_in_korean_and_falls_back_to_english() {
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
        let privacy = crate::site::page_of("privacy.html").unwrap().text.unwrap();
        let korean = crate::site::language_at("ko").unwrap();
        let german = crate::site::language_at("de").unwrap();
        let (from, html) = read(&site, privacy, korean).unwrap();
        assert_eq!(from.tag, "ko");
        assert!(html.starts_with("<h1>333 개인정보 처리방침</h1>"), "{html}");
        let (from, html) = read(&site, privacy, german).unwrap();
        assert_eq!(from.tag, "en");
        assert!(html.starts_with("<h1>333 Privacy Policy</h1>"));
        assert!(html.contains(r#"<a href="mailto:333@needmoretruth.com">"#));
        assert!(html.contains("<strong>OVH Hosting Inc.</strong>"));
        let (_, korean) = read(&site, privacy, korean).unwrap();
        let source = std::fs::read_to_string(site.join("words/ko/privacy.md")).unwrap();
        let bold = source.matches("**").count() / 2;
        assert!(bold > 0, "the Korean policy has no bold left to check");
        assert_eq!(korean.matches("<strong>").count(), bold, "{korean}");
        assert!(!korean.contains("**"));
        let missing = Text::Words {
            file: "no-such.md",
            note: "",
        };
        assert_eq!(read(&site, missing, german), None);
    }
}
