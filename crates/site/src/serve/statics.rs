//! The files under `--site`: which one a path means, and how it is sent.
//!
//! Clean URLs, as the static host before this did them: `/` is `index.html`, `/network`
//! is `network.html`, and `/map/` is `map/index.html` or else `map.html`. A path that would leave the site
//! directory is answered as missing: any `..` or `.` segment, a backslash, a NUL, a
//! hidden name other than `.well-known`, and — checked last, on the real path — a
//! symbolic link that points outside.

use std::path::{Path, PathBuf};

use super::respond::{A_DAY, IMMUTABLE, NO_CACHE};

/// The file a request path names, if there is one inside `root` (already canonical).
pub(crate) fn resolve(root: &Path, request_path: &str) -> Option<PathBuf> {
    let relative = request_path.strip_prefix('/')?;
    if !relative.split('/').all(allowed) {
        return None;
    }
    candidates(relative).into_iter().find_map(|candidate| {
        let real = root.join(candidate).canonicalize().ok()?;
        (real.starts_with(root) && real.is_file()).then_some(real)
    })
}

/// May a request path contain this segment?
fn allowed(segment: &str) -> bool {
    let hidden = segment.starts_with('.') && segment != ".well-known";
    !hidden && !segment.contains(['\\', '\0'])
}

/// The files a path could mean, in the order they are tried.
fn candidates(relative: &str) -> Vec<String> {
    if relative.is_empty() {
        return vec!["index.html".to_owned()];
    }
    // The old pages linked `/map/` and `/network/`; both forms of a page are the page.
    if let Some(trimmed) = relative.strip_suffix('/') {
        return vec![format!("{trimmed}/index.html"), format!("{trimmed}.html")];
    }
    vec![
        relative.to_owned(),
        format!("{relative}.html"),
        format!("{relative}/index.html"),
    ]
}

/// Is this a page to be templated?
pub(crate) fn is_html(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "html")
}

/// The content type a file is sent with.
///
/// The installers are text so a browser shows them: they are meant to be read before
/// anybody pipes them into a shell.
pub(crate) fn kind(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json" | "map") => "application/json; charset=utf-8",
        Some("txt" | "sh" | "ps1" | "md") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("wasm") => "application/wasm",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// How long a file may be kept when asked for by its bare name: for ever where the path
/// holds the version (`/assets/vendor/three-0.186.1/`), a day for anything else under
/// `/assets/` (the shared design's fonts, named by its stylesheets, and a module one of
/// its scripts imports), so a new copy reaches a reader the next day; everything else is
/// checked again every time. A page names its own assets by version (`?v=`, see
/// [`names_version`]), and those are kept for ever.
pub(crate) fn cache(request_path: &str) -> &'static str {
    if request_path.starts_with("/assets/vendor/") {
        IMMUTABLE
    } else if request_path.starts_with("/assets/") {
        A_DAY
    } else {
        NO_CACHE
    }
}

/// Whether a query names the version of what it asks for (`?v=`).
pub(crate) fn names_version(query: &str) -> bool {
    query.split('&').any(|pair| pair.starts_with("v="))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_asset_is_kept_for_ever_only_when_named_by_its_version() {
        assert_eq!(
            cache("/assets/vendor/three-0.186.1/three.module.js"),
            IMMUTABLE
        );
        assert_eq!(cache("/assets/ui/ahead.js"), A_DAY);
        assert_eq!(cache("/favicon.svg"), NO_CACHE);
        assert!(names_version("v=abc"));
        assert!(names_version("x=1&v=abc"));
        assert!(!names_version("x=1"));
    }

    #[test]
    fn a_path_that_climbs_out_of_the_site_is_not_found() {
        let base = std::env::temp_dir().join(format!("n333-site-statics-{}", std::process::id()));
        let root = base.join("site");
        std::fs::create_dir_all(root.join("map")).unwrap();
        std::fs::write(base.join("secret.html"), "no").unwrap();
        std::fs::write(root.join("network.html"), "yes").unwrap();
        std::fs::write(root.join("map/index.html"), "yes").unwrap();
        let root = root.canonicalize().unwrap();

        assert_eq!(resolve(&root, "/network"), Some(root.join("network.html")));
        assert_eq!(resolve(&root, "/map/"), Some(root.join("map/index.html")));
        assert_eq!(resolve(&root, "/network/"), Some(root.join("network.html")));
        for climbing in [
            "/../secret.html",
            "/../secret",
            "/map/../../secret",
            "/..%2fsecret",
            "/.\\..\\secret",
            "//etc/hostname",
        ] {
            assert_eq!(resolve(&root, climbing), None, "{climbing}");
        }
        std::fs::remove_dir_all(&base).unwrap();
    }
}
