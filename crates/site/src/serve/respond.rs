//! The shapes an answer takes, and the headers every answer carries.

use http_body_util::Full;
use hyper::body::Bytes;
use hyper::header::{self, HeaderName, HeaderValue};
use hyper::{Response, StatusCode};

/// Every answer this server gives.
pub(crate) type Reply = Response<Full<Bytes>>;

/// HTML is checked again on every visit: it holds live numbers.
pub(crate) const NO_CACHE: &str = "no-cache";

/// Answers about the board are never kept: a stale board is a wrong board.
pub(crate) const NO_STORE: &str = "no-store";

/// Files under `/assets/` are named by version (`?v=`), so a copy never goes stale.
pub(crate) const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// A file named by a bare name another file says: kept a day, then asked for again.
pub(crate) const A_DAY: &str = "public, max-age=86400";

/// What a browser may do with a page from here: load from here, frame nothing.
///
/// The one outside script is Cloudflare's visit counter, which the edge adds to every
/// page; it sets no cookie, and the site counted visits that way before it moved here.
/// `'wasm-unsafe-eval'` lets /tab compile the node it runs (WebAssembly from here).
const POLICY: &str = "default-src 'self'; img-src 'self' data:; style-src 'self'; \
script-src 'self' 'wasm-unsafe-eval' https://static.cloudflareinsights.com; \
connect-src 'self' https://cloudflareinsights.com; frame-ancestors 'none'; \
base-uri 'none'; form-action 'self'";

/// An answer with a body, a type and a caching rule.
pub(crate) fn with(
    status: StatusCode,
    kind: &'static str,
    cache: &'static str,
    body: impl Into<Bytes>,
) -> Reply {
    let mut reply = Response::new(Full::new(body.into()));
    *reply.status_mut() = status;
    let headers = reply.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    reply
}

/// A page that has moved for good to `to`, a path on this site.
pub(crate) fn moved(to: &str) -> Reply {
    let mut reply = with(
        StatusCode::MOVED_PERMANENTLY,
        "text/plain; charset=utf-8",
        NO_CACHE,
        format!("Moved to {to}\n"),
    );
    if let Ok(location) = HeaderValue::from_str(to) {
        reply.headers_mut().insert(header::LOCATION, location);
    }
    reply
}

/// The way to the page in the visitor's language, which another visitor at the same
/// address would not be sent to.
pub(crate) fn found(to: &str) -> Reply {
    let mut reply = with(
        StatusCode::FOUND,
        "text/plain; charset=utf-8",
        NO_CACHE,
        format!("Found at {to}\n"),
    );
    if let Ok(location) = HeaderValue::from_str(to) {
        reply.headers_mut().insert(header::LOCATION, location);
    }
    varies_by_visitor(&mut reply);
    reply
}

/// Mark an answer as depending on who asked: their languages, the language they picked
/// here, and the computer their browser runs on.
pub(crate) fn varies_by_visitor(reply: &mut Reply) {
    reply.headers_mut().insert(
        header::VARY,
        HeaderValue::from_static("Accept-Language, Cookie, User-Agent, Sec-CH-UA-Platform"),
    );
}

/// An answer in words, as the Worker gave them.
///
/// `retry_after` is for the answers that mean "not yet": the seconds until the rule that
/// said no would say yes.
pub(crate) fn plain(status: StatusCode, words: &str, retry_after: Option<u64>) -> Reply {
    let mut reply = with(
        status,
        "text/plain; charset=utf-8",
        NO_STORE,
        words.to_owned(),
    );
    if let Some(seconds) = retry_after {
        reply
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    }
    reply
}

/// JSON for a program, never cached.
pub(crate) fn json(body: String) -> Reply {
    json_bytes(body.into_bytes())
}

/// JSON that is already bytes, never cached.
pub(crate) fn json_bytes(body: Vec<u8>) -> Reply {
    with(
        StatusCode::OK,
        "application/json; charset=utf-8",
        NO_STORE,
        body,
    )
}

/// The headers every answer carries, whatever it is.
pub(crate) fn secure(reply: &mut Reply) {
    let headers = reply.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(POLICY),
    );
}
