//! What a page says about itself to search engines and link previews.
//!
//! Only published languages are named anywhere: in `hreflang` alternates, in
//! `og:locale:alternate`, and in the header's language menu (`chrome`). While English is
//! the only one, the menu is not drawn at all and each page names only itself.

use std::fmt::Write as _;
use std::path::Path;

use crate::site::{ENGLISH, Language, ORIGIN, Page};
use crate::words::Words;

/// The links and Open Graph lines of one page's head, for `{{html:head}}`.
///
/// A page shown in English inside another language's frame names English as itself and
/// is not named as an alternate: its words are English's.
pub(crate) fn links(words: &Words, language: &Language, page: &Page, site: &Path) -> String {
    let mut out = String::new();
    let shown = if page.written_in(site, language) {
        language
    } else {
        &ENGLISH
    };
    let own = shown.url(page);
    let written: Vec<&Language> = words
        .published()
        .iter()
        .copied()
        .filter(|other| page.written_in(site, other))
        .collect();
    let _ = writeln!(out, r#"<link rel="canonical" href="{own}">"#);
    for other in &written {
        let _ = writeln!(
            out,
            r#"<link rel="alternate" hreflang="{}" href="{}">"#,
            other.tag,
            other.url(page)
        );
    }
    let _ = writeln!(
        out,
        r#"<link rel="alternate" hreflang="x-default" href="{}">"#,
        ENGLISH.url(page)
    );
    let _ = writeln!(out, r#"<meta property="og:url" content="{own}">"#);
    let _ = writeln!(out, r#"<meta property="og:site_name" content="333">"#);
    // The picture a link shows where it is shared: the app's own 333 of believers' lights.
    let _ = writeln!(
        out,
        r#"<meta property="og:image" content="{ORIGIN}/assets/og.png">
<meta property="og:image:type" content="image/png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="333">
<meta name="twitter:card" content="summary_large_image">"#
    );
    let _ = writeln!(
        out,
        r#"<meta property="og:locale" content="{}">"#,
        shown.og_locale
    );
    for other in written.iter().filter(|other| other.tag != shown.tag) {
        let _ = writeln!(
            out,
            r#"<meta property="og:locale:alternate" content="{}">"#,
            other.og_locale
        );
    }
    out.trim_end().to_owned()
}
