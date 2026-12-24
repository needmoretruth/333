//! A book's Markdown shaped for reading on the site: the scripture.
//!
//! The book is written for the repository, where it opens with a link to its other
//! language and numbers its verses as plain text. On the site:
//!
//! - a paragraph that is only a link to another Markdown file (the other language's) is
//!   left out: the list of languages at the foot of the page does that;
//! - each book after the contents gets an anchor (`book-1`), and each line of the
//!   contents links to its book;
//! - a paragraph that begins with a number is a verse: the number stands apart in its own
//!   box, so it reads as the verse's number and not as a word of it;
//! - the line under the title, and the same line wherever it comes again, is the
//!   invocation, shown as the law page shows its own.

use pulldown_cmark::{CowStr, Event, HeadingLevel, LinkType, Tag, TagEnd};

/// `events` of a book, shaped the way [this module](self) says.
pub(crate) fn shaped(events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let mut out = Vec::with_capacity(events.len() + events.len() / 4);
    let mut events = events.into_iter();
    let mut contents = Contents::Before;
    let mut books = 0;
    let mut after_title = false;
    let mut invocation: Option<String> = None;
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Paragraph) => {
                let body = paragraph(&mut events);
                let words = plain(&body);
                if after_title && invocation.is_none() {
                    invocation = Some(words.clone());
                }
                after_title = false;
                if is_language_link(&body) {
                    continue;
                }
                if invocation.as_ref() == Some(&words) {
                    out.push(Event::Html(r#"<p class="invocation">"#.into()));
                    out.extend(body);
                } else if let Some((number, rest)) = verse(&body) {
                    out.push(Event::Html(
                        format!(r#"<p class="verse"><span class="n">{number} </span>"#).into(),
                    ));
                    out.extend(rest);
                } else {
                    out.push(Event::Start(Tag::Paragraph));
                    out.extend(body);
                    out.push(Event::End(TagEnd::Paragraph));
                    continue;
                }
                out.push(Event::Html("</p>\n".into()));
            }
            Event::Start(Tag::Heading {
                level,
                id: _,
                classes,
                attrs,
            }) => {
                after_title = level == HeadingLevel::H1;
                let id = (level == HeadingLevel::H2 && contents == Contents::After).then(|| {
                    books += 1;
                    CowStr::from(format!("book-{books}"))
                });
                out.push(Event::Start(Tag::Heading {
                    level,
                    id,
                    classes,
                    attrs,
                }));
            }
            Event::Start(Tag::List(Some(_))) if contents == Contents::Before => {
                contents = Contents::In(0);
                out.push(event);
            }
            Event::Start(Tag::Item) => {
                out.push(event);
                if let Contents::In(item) = contents {
                    contents = Contents::In(item + 1);
                    out.push(Event::Start(Tag::Link {
                        link_type: LinkType::Inline,
                        dest_url: format!("#book-{}", item + 1).into(),
                        title: "".into(),
                        id: "".into(),
                    }));
                }
            }
            Event::End(TagEnd::Item) => {
                if matches!(contents, Contents::In(_)) {
                    out.push(Event::End(TagEnd::Link));
                }
                out.push(event);
            }
            Event::End(TagEnd::List(true)) if matches!(contents, Contents::In(_)) => {
                contents = Contents::After;
                out.push(event);
            }
            other => out.push(other),
        }
    }
    out
}

/// Where the book is in relation to its contents, the first numbered list.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Contents {
    /// Not reached yet.
    Before,
    /// Inside it, at its `n`th line.
    In(usize),
    /// Past it: every second-level heading from here on is a book.
    After,
}

/// What a paragraph holds, up to its end, which is taken and left out.
fn paragraph<'a>(events: &mut impl Iterator<Item = Event<'a>>) -> Vec<Event<'a>> {
    events
        .take_while(|event| !matches!(event, Event::End(TagEnd::Paragraph)))
        .collect()
}

/// The words of a paragraph without their marks.
fn plain(body: &[Event<'_>]) -> String {
    body.iter()
        .filter_map(|event| match event {
            Event::Text(text) | Event::Code(text) => Some(text.as_ref()),
            _ => None,
        })
        .collect()
}

/// `events` without a paragraph that only leads to the same text in another language: the
/// list of languages at the foot of the page does that.
pub(crate) fn without_language_link(events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let mut out = Vec::with_capacity(events.len());
    let mut events = events.into_iter();
    while let Some(event) = events.next() {
        if !matches!(event, Event::Start(Tag::Paragraph)) {
            out.push(event);
            continue;
        }
        let body = paragraph(&mut events);
        if !is_language_link(&body) {
            out.push(event);
            out.extend(body);
            out.push(Event::End(TagEnd::Paragraph));
        }
    }
    out
}

/// Is the paragraph only a link to a Markdown file beside the book?
fn is_language_link(body: &[Event<'_>]) -> bool {
    match body {
        [
            Event::Start(Tag::Link { dest_url, .. }),
            ..,
            Event::End(TagEnd::Link),
        ] => !dest_url.contains(':') && dest_url.ends_with(".md"),
        _ => false,
    }
}

/// A verse's number and its words, if the paragraph begins with a number and a space.
fn verse<'a>(body: &[Event<'a>]) -> Option<(u32, Vec<Event<'a>>)> {
    let (Event::Text(first), rest) = body.split_first()? else {
        return None;
    };
    let digits = first.bytes().take_while(u8::is_ascii_digit).count();
    let words = first.get(digits..)?.strip_prefix(' ')?;
    let number = first.get(..digits)?.parse().ok()?;
    let mut out = Vec::with_capacity(body.len());
    out.push(Event::Text(words.to_owned().into()));
    out.extend(rest.iter().cloned());
    Some((number, out))
}

#[cfg(test)]
mod tests {
    use super::super::prose::book_html;

    #[test]
    fn verses_contents_and_the_invocation_are_marked() {
        let html = book_html(
            "[한국어](BOOK.ko.md)\n\n# Book\n\nIn the name\n\n## The Books\n\n\
             1. First (one chapter)\n2. Second (one chapter)\n\n---\n\n## First\n\n\
             ### Chapter 1\n\n1 At the **first**.\n\n12 And then.\n\n(A song.)\n\n\
             ## Second\n\n### Chapter 1\n\n1 Again.\n\nIn the name\n",
        );
        assert!(!html.contains("BOOK.ko.md"), "{html}");
        assert!(html.contains(r#"<p class="invocation">In the name</p>"#));
        assert_eq!(
            html.matches(r#"<p class="invocation">"#).count(),
            2,
            "{html}"
        );
        assert!(html.contains(r##"<li><a href="#book-1">First (one chapter)</a></li>"##));
        assert!(html.contains(r#"<h2 id="book-2">Second</h2>"#), "{html}");
        assert!(html.contains("<h2>The Books</h2>"));
        assert!(html.contains(
            r#"<p class="verse"><span class="n">1 </span>At the <strong>first</strong>.</p>"#
        ));
        assert!(html.contains(r#"<span class="n">12 </span>And then."#));
        assert!(html.contains("<p>(A song.)</p>"));
    }

    #[test]
    fn the_scripture_has_its_books_chapters_and_verses_in_both_languages() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for file in ["SCRIPTURE.md", "SCRIPTURE.ko.md"] {
            let html = book_html(&std::fs::read_to_string(root.join(file)).unwrap());
            assert!(
                !html.contains(".md\""),
                "{file} still links to the other file"
            );
            assert_eq!(html.matches("<h2 id=\"book-").count(), 13, "{file}");
            assert!(html.contains(r#"<h2 id="book-13">"#), "{file}");
            assert_eq!(html.matches("<a href=\"#book-").count(), 13, "{file}");
            assert_eq!(html.matches("<h3>").count(), 34, "{file}");
            assert_eq!(html.matches(r#"<p class="verse">"#).count(), 423, "{file}");
            assert_eq!(
                html.matches(r#"<p class="invocation">"#).count(),
                2,
                "{file}"
            );
        }
    }
}
