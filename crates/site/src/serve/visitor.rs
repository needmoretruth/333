//! What a page needs to know about who asked: the kind of computer the browser runs on,
//! so the download page offers its file first, and the language, so a visitor reads the
//! site in their own without looking for it.
//!
//! Read from the request's headers and forgotten with the answer. The one thing kept is
//! the `lang` cookie, which only the visitor sets, by picking a language on a page.

use fluent_langneg::parse_accepted_languages;
use hyper::HeaderMap;
use hyper::header::{ACCEPT_LANGUAGE, COOKIE, USER_AGENT};

use crate::site::{ENGLISH, LANGUAGES, Language};
use crate::words::Words;

/// The cookie a page's script sets when the visitor picks a language, holding its tag.
pub(crate) const LANGUAGE_COOKIE: &str = "lang";

/// The kind of computer a browser says it runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum System {
    /// Windows.
    Windows,
    /// A Mac. Browsers say Intel on every Mac, so the page's script may still swap the
    /// Apple silicon file for the Intel one.
    Mac,
    /// Linux on an x86_64 computer, with the package its distribution takes if the
    /// browser names the distribution.
    Linux(Option<Package>),
    /// Linux on an ARM computer, which 333 Standard is not built for.
    LinuxArm,
    /// A phone or a tablet.
    Phone,
    /// A browser that does not say, or a program.
    Unknown,
}

/// The three Linux packages of 333 Standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Package {
    /// `.deb`, for Ubuntu and Debian.
    Deb,
    /// `.rpm`, for Fedora.
    Rpm,
    /// `.pkg.tar.zst`, for Arch Linux.
    Arch,
}

/// Who asked, as far as a page needs it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Visitor {
    /// The computer the browser runs on.
    pub(crate) system: System,
    /// The published language the browser prefers, if it prefers one of them.
    pub(crate) preferred: Option<&'static Language>,
    /// The published language the visitor picked here, if they picked one.
    pub(crate) chosen: Option<&'static Language>,
}

impl Visitor {
    /// From a request's headers. Only published languages are ever preferred or chosen.
    pub(crate) fn of(headers: &HeaderMap, words: &Words) -> Self {
        let header = |name: &str| {
            headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
        };
        let published = |language: &'static Language| words.is_published(language);
        Self {
            system: system(header(USER_AGENT.as_str()), header("sec-ch-ua-platform")),
            preferred: preferred(header(ACCEPT_LANGUAGE.as_str()))
                .filter(|language| published(language)),
            chosen: chosen(header(COOKIE.as_str())).filter(|language| published(language)),
        }
    }

    /// Nobody in particular: what a page is drawn for when there is no request.
    #[cfg(test)]
    pub(crate) const NOBODY: Self = Self {
        system: System::Unknown,
        preferred: None,
        chosen: None,
    };

    /// The language the home page at `/` should be read in: the one picked here, or else
    /// the one the browser prefers.
    pub(crate) fn wanted(&self) -> Option<&'static Language> {
        self.chosen.or(self.preferred)
    }

    /// The language to offer on a page in `shown`: the wanted one, when the page is in
    /// another. Closing the offer picks the page's language, so it is not made again.
    pub(crate) fn offer(&self, shown: &Language) -> Option<&'static Language> {
        self.wanted().filter(|wanted| *wanted != shown)
    }
}

/// The computer, from `User-Agent` and, where Chromium sends it, `Sec-CH-UA-Platform`.
pub(crate) fn system(agent: &str, platform: &str) -> System {
    let platform = platform.trim_matches('"');
    let has = |word: &str| agent.contains(word);
    if platform == "Android"
        || platform == "iOS"
        || ["Android", "iPhone", "iPad", "iPod"]
            .iter()
            .any(|word| has(word))
    {
        return System::Phone;
    }
    if platform == "Windows" || has("Windows") {
        return System::Windows;
    }
    if platform == "macOS" || has("Macintosh") || has("Mac OS X") {
        return System::Mac;
    }
    let linux =
        platform == "Linux" || platform == "Chrome OS" || has("Linux") || has("X11") || has("CrOS");
    if !linux {
        return System::Unknown;
    }
    if has("aarch64") || has("armv") || has("arm64") {
        return System::LinuxArm;
    }
    let package = if ["Ubuntu", "Debian", "Mint", "Pop!_OS", "elementary"]
        .iter()
        .any(|word| has(word))
    {
        Some(Package::Deb)
    } else if ["Fedora", "Red Hat"].iter().any(|word| has(word)) {
        Some(Package::Rpm)
    } else if ["Arch Linux", "Manjaro", "EndeavourOS"]
        .iter()
        .any(|word| has(word))
    {
        Some(Package::Arch)
    } else {
        None
    };
    System::Linux(package)
}

/// The first of the site's languages in `Accept-Language`, in the order the browser
/// lists them. English listed before any other means English.
pub(crate) fn preferred(accept: &str) -> Option<&'static Language> {
    parse_accepted_languages(accept).iter().find_map(|asked| {
        site_language(
            asked.language.as_str(),
            asked.script.as_ref().map(|script| script.as_str()),
            asked.region.as_ref().map(|region| region.as_str()),
        )
    })
}

/// The site's language for a requested language, script and region, if it has one.
/// Chinese is Traditional when the script says so or the region writes it.
fn site_language(
    language: &str,
    script: Option<&str>,
    region: Option<&str>,
) -> Option<&'static Language> {
    let tag = match language {
        "zh" if script == Some("Hant") || matches!(region, Some("TW" | "HK" | "MO")) => "zh-Hant",
        "zh" => "zh-Hans",
        other => other,
    };
    if tag == ENGLISH.tag {
        return Some(&ENGLISH);
    }
    LANGUAGES.iter().find(|known| known.tag == tag)
}

/// The language named by the `lang` cookie.
fn chosen(cookies: &str) -> Option<&'static Language> {
    let value = cookies.split(';').find_map(|pair| {
        let (name, value) = pair.trim().split_once('=')?;
        (name == LANGUAGE_COOKIE).then_some(value.trim())
    })?;
    LANGUAGES
        .iter()
        .find(|known| known.tag.eq_ignore_ascii_case(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX_FEDORA: &str =
        "Mozilla/5.0 (X11; Fedora; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0";
    const FIREFOX_UBUNTU: &str =
        "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0";
    const CHROME_LINUX: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    const CHROME_WINDOWS: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    const SAFARI_MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15";
    const ANDROID: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
    const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";

    #[test]
    fn each_browser_names_its_computer() {
        assert_eq!(system(CHROME_WINDOWS, ""), System::Windows);
        assert_eq!(system(SAFARI_MAC, ""), System::Mac);
        assert_eq!(
            system(FIREFOX_FEDORA, ""),
            System::Linux(Some(Package::Rpm))
        );
        assert_eq!(
            system(FIREFOX_UBUNTU, ""),
            System::Linux(Some(Package::Deb))
        );
        assert_eq!(system(CHROME_LINUX, ""), System::Linux(None));
        assert_eq!(system(CHROME_LINUX, "\"Linux\""), System::Linux(None));
        assert_eq!(
            system(
                "Mozilla/5.0 (X11; Linux aarch64; rv:133.0) Firefox/133.0",
                ""
            ),
            System::LinuxArm
        );
        assert_eq!(system(ANDROID, "\"Android\""), System::Phone);
        assert_eq!(system(IPHONE, ""), System::Phone);
        assert_eq!(system("curl/8.9.1", ""), System::Unknown);
        assert_eq!(system("", ""), System::Unknown);
    }

    #[test]
    fn the_first_language_the_site_has_wins() {
        let tag = |accept: &str| preferred(accept).map(|language| language.tag);
        assert_eq!(tag("ko-KR,ko;q=0.9,en-US;q=0.8,en;q=0.7"), Some("ko"));
        assert_eq!(tag("ko"), Some("ko"));
        assert_eq!(tag("en-US,en;q=0.9,ko;q=0.8"), Some("en"));
        assert_eq!(tag("ru-RU,ru;q=0.9,de;q=0.8"), Some("de"));
        assert_eq!(tag("zh-TW,zh;q=0.9"), Some("zh-Hant"));
        assert_eq!(tag("zh-Hant-HK"), Some("zh-Hant"));
        assert_eq!(tag("zh-CN,zh;q=0.9"), Some("zh-Hans"));
        assert_eq!(tag("zh"), Some("zh-Hans"));
        assert_eq!(tag("pt-BR,ru"), None);
        assert_eq!(tag("*"), None);
        assert_eq!(tag(""), None);
    }

    #[test]
    fn a_picked_language_is_read_from_its_cookie_alone() {
        let tag = |cookies: &str| chosen(cookies).map(|language| language.tag);
        assert_eq!(tag("lang=ko"), Some("ko"));
        assert_eq!(tag("other=1; lang=zh-hant"), Some("zh-Hant"));
        assert_eq!(tag("lang=en"), Some("en"));
        assert_eq!(tag("slang=ko"), None);
        assert_eq!(tag("lang=xx"), None);
        assert_eq!(tag(""), None);
    }

    #[test]
    fn a_picked_language_is_never_second_guessed() {
        let korean = LANGUAGES.iter().find(|language| language.tag == "ko");
        let visitor = Visitor {
            system: System::Unknown,
            preferred: korean,
            chosen: Some(&ENGLISH),
        };
        assert_eq!(visitor.wanted(), Some(&ENGLISH));
        assert_eq!(visitor.offer(&ENGLISH), None);
        assert_eq!(
            korean.and_then(|shown| visitor.offer(shown)),
            Some(&ENGLISH)
        );
        let unpicked = Visitor {
            chosen: None,
            ..visitor
        };
        assert_eq!(unpicked.wanted(), korean);
        assert_eq!(unpicked.offer(&ENGLISH), korean);
        assert_eq!(korean.and_then(|shown| unpicked.offer(shown)), None);
    }
}
