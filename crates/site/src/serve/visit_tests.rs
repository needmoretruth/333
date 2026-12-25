//! The site as visitors meet it: every page in every language, asked by each kind of
//! computer, links only to files of the release, never to its page of 48 files; `/`
//! follows the browser's language until the visitor picks one; every other page offers it.

use std::path::Path;
use std::sync::Arc;

use http_body_util::{BodyExt as _, Full};
use hyper::body::Bytes;
use hyper::{Request, StatusCode};

use super::get_view::release;
use super::routes::handle;
use super::state::State;
use crate::site::LANGUAGES;

const WINDOWS: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const AGENTS: [&str; 7] = [
    WINDOWS,
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15",
    "Mozilla/5.0 (X11; Fedora; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
    "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
    "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
    "curl/8.11.1",
];
const PAGES: [&str; 10] = [
    "/",
    "/network",
    "/status",
    "/law",
    "/scripture",
    "/absolute",
    "/about",
    "/start",
    "/privacy",
    "/333",
];

fn site(name: &str) -> Arc<State> {
    let dir = std::env::temp_dir().join(format!("n333-site-visit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
    let state = State::open(
        &site,
        &dir.join("state"),
        dir.join("network.json"),
        "t".to_owned(),
    );
    Arc::new(state.unwrap())
}

async fn visit(
    state: &Arc<State>,
    path: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, Option<String>, String) {
    let mut request = Request::get(path).header("accept", "text/html");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let reply = handle(
        Arc::clone(state),
        request.body(Full::new(Bytes::new())).unwrap(),
    )
    .await;
    let status = reply.status();
    let location = reply
        .headers()
        .get(hyper::header::LOCATION)
        .map(|value| value.to_str().unwrap().to_owned());
    let body = reply.into_body().collect().await.unwrap().to_bytes();
    (status, location, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn every_release_link_on_every_page_is_a_file() {
    let state = site("links");
    let mut checked = 0;
    for language in &LANGUAGES {
        for page in PAGES {
            let path = format!("{}{page}", language.base()).replace("//", "/");
            for agent in AGENTS {
                let (status, _, html) = visit(&state, &path, &[("user-agent", agent)]).await;
                assert_eq!(status, StatusCode::OK, "{path}");
                for link in html
                    .split("href=\"")
                    .skip(1)
                    .filter_map(|rest| rest.split('"').next())
                {
                    if link.contains("github.com/needmoretruth/333/releases") {
                        // `SHA256SUMS` is asked for by its name alone.
                        let latest =
                            "https://github.com/needmoretruth/333/releases/latest/download/";
                        let name = link
                            .strip_prefix(&release())
                            .or_else(|| link.strip_prefix(latest))
                            .unwrap_or_else(|| panic!("{path}: {link}"));
                        assert!(!name.is_empty() && !name.contains('/'), "{path}: {link}");
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 500, "{checked}");
}

#[tokio::test]
async fn the_front_door_follows_the_browser_until_the_visitor_picks() {
    let state = site("door");
    let (status, to, _) = visit(
        &state,
        "/",
        &[("accept-language", "ko-KR,ko;q=0.9,en;q=0.8")],
    )
    .await;
    assert_eq!((status, to.as_deref()), (StatusCode::FOUND, Some("/ko/")));
    let (status, to, _) = visit(&state, "/", &[("accept-language", "zh-TW,zh;q=0.9")]).await;
    assert_eq!(
        (status, to.as_deref()),
        (StatusCode::FOUND, Some("/zh-hant/"))
    );
    let (status, _, _) = visit(
        &state,
        "/",
        &[("accept-language", "en-US,en;q=0.9,ko;q=0.8")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let picked = [
        ("accept-language", "ko-KR"),
        ("cookie", "theme=dark; lang=en"),
    ];
    let (status, _, home) = visit(&state, "/", &picked).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!home.contains(r#"class="offer "#), "English was picked");

    // Elsewhere the address stays and the page offers the wanted language.
    let (status, _, start) = visit(
        &state,
        "/start",
        &[("accept-language", "ko"), ("user-agent", WINDOWS)],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        start.contains(
            r#"<div class="offer page-box" lang="ko"><div class="nmt-banner" data-tone="info">"#
        ) && start.contains(r#"<a href="/ko/start" hreflang="ko""#),
        "{start}"
    );
    let (_, _, korean) = visit(&state, "/ko/start", &[("accept-language", "ko")]).await;
    assert!(!korean.contains(r#"class="offer "#));
    let (_, _, english) = visit(&state, "/ko/start", &[("cookie", "lang=en")]).await;
    assert!(english.contains(r#"<a href="/start" hreflang="en""#));
}
