//! The download: the one button for the visitor's computer, what to do once the file
//! is down, every other file, and the links that open a chat AI with the question.
//!
//! Every link goes straight to a file of the release [`version`] says, under its name
//! with the version in (the packaging workflow attaches them so), never to the
//! release's page.

use std::fmt::Write as _;

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use super::template::{Values, html_escaped};
use super::visitor::{Package, System, Visitor};
use crate::site::Language;
use crate::words::Speaker;

/// The release the page gives, written once that release is public.
pub(crate) fn version() -> &'static str {
    include_str!("../../../../site/released.txt").trim()
}

/// Where the files of that release are, each by its name.
pub(crate) fn release() -> String {
    format!(
        "https://github.com/needmoretruth/333/releases/download/v{}/",
        version()
    )
}

/// One file of 333 Standard: who it is for (a message key) and its name.
struct File {
    /// The message naming the computer it is for.
    computer: &'static str,
    /// The file's name in the release, `{v}` standing for the version.
    named: &'static str,
}

impl File {
    /// Its name in the release the page gives.
    fn name(&self) -> String {
        self.named.replace("{v}", version())
    }

    /// Where it is.
    fn link(&self) -> String {
        format!("{}{}", release(), self.name())
    }
}

const WINDOWS: File = File {
    computer: "start-row-windows",
    named: "333-Standard-{v}-windows-x86_64-setup.exe",
};
const MAC_SILICON: File = File {
    computer: "start-row-macos-aarch64",
    named: "333-Standard-{v}-macos-aarch64.dmg",
};
const MAC_INTEL: File = File {
    computer: "start-row-macos-x86_64",
    named: "333-Standard-{v}-macos-x86_64.dmg",
};
const DEB: File = File {
    computer: "start-row-ubuntu",
    named: "333-standard_{v}_amd64.deb",
};
const RPM: File = File {
    computer: "start-row-fedora",
    named: "333-standard-{v}-x86_64.rpm",
};
const ARCH: File = File {
    computer: "start-row-arch",
    named: "333-standard-{v}-x86_64.pkg.tar.zst",
};

/// Every file of 333 Standard, in the order the page lists them.
const FILES: [&File; 6] = [&WINDOWS, &MAC_SILICON, &MAC_INTEL, &DEB, &RPM, &ARCH];

/// The file and the button's words for one Linux package.
const fn package(package: Package) -> (&'static File, &'static str) {
    match package {
        Package::Deb => (&DEB, "get-linux-deb"),
        Package::Rpm => (&RPM, "get-linux-rpm"),
        Package::Arch => (&ARCH, "get-linux-arch"),
    }
}

/// The command that installs a package from the downloads folder, named as the desktop
/// names it in its own language (`~/Downloads` is `~/다운로드` on a Korean one).
fn install_command(package: Package) -> String {
    let (file, _) = self::package(package);
    let installer = match package {
        Package::Deb => "apt install",
        Package::Rpm => "dnf install",
        Package::Arch => "pacman -U",
    };
    format!(
        r#"sudo {installer} "$(xdg-user-dir DOWNLOAD)/{}""#,
        file.name()
    )
}

/// A command in the shared code box, with its copy button in the box's head (the page's
/// script copies it and says so in the page's language).
pub(crate) fn command(text: &str, words: &Speaker<'_>) -> String {
    named(&words.word("js-terminal"), text, words)
}

/// [`command`] with the box's head saying what the command is for.
fn named(name: &str, text: &str, words: &Speaker<'_>) -> String {
    format!(
        r#"<div class="nmt-code"><div class="nmt-code-head"><span>{}</span><button class="nmt-icon-btn" data-size="sm" type="button" data-copy aria-label="{copy}" title="{copy}"><svg aria-hidden="true" focusable="false"><use href="/assets/ui/icons.svg#copy"></use></svg></button></div><pre><code>{}</code></pre></div>"#,
        html_escaped(name),
        html_escaped(text),
        copy = html_escaped(&words.word("js-copy")),
    )
}

/// Offer what the page asks for: `{{html:get}}`, `{{html:next}}`, `{{html:files}}` and
/// the chat links `{{ask_chatgpt}}` and `{{ask_claude}}`.
pub(crate) fn fill(values: &mut Values, page: &str, visitor: &Visitor, words: &Speaker<'_>) {
    if page.contains("{{html:get}}") {
        values.html("get", get(visitor.system, words));
    }
    if page.contains("{{html:next}}") {
        values.html("next", next(visitor.system, words));
    }
    if page.contains("{{html:files}}") {
        values.html("files", files(words));
    }
    if page.contains("{{ask_") {
        let question = words.word("start-ai-question");
        let asked = utf8_percent_encode(&question, NON_ALPHANUMERIC).to_string();
        values.text("ask_chatgpt", format!("https://chatgpt.com/?q={asked}"));
        values.text("ask_claude", format!("https://claude.ai/new?q={asked}"));
    }
}

/// A message as text for an attribute.
fn plain(words: &Speaker<'_>, key: &str) -> String {
    html_escaped(&words.word(key))
}

/// The button for this computer, or what to do where there is none.
fn get(system: System, words: &Speaker<'_>) -> String {
    let mut out = String::from(r#"<div class="get">"#);
    let button = |out: &mut String, file: &File, label: &str| {
        let _ = write!(
            out,
            r#"<a class="nmt-btn" data-size="xl" href="{link}">{label}</a><p class="get-file">{name}</p>"#,
            link = file.link(),
            name = file.name(),
            label = plain(words, label),
        );
    };
    match system {
        System::Windows => button(&mut out, &WINDOWS, "get-windows"),
        System::Mac => {
            // Browsers say Intel on every Mac; the page's script swaps the two when the
            // browser can tell, and the other one is always one link away.
            let _ = write!(
                out,
                r#"<a class="nmt-btn" data-size="xl" href="{silicon}" data-mac-swap="{intel}">{label}</a><p class="get-file" data-mac-swap="{intel_note}">{silicon_note}</p><p class="get-alt"><a href="{intel}" data-mac-swap="{silicon}" data-mac-text="{silicon_link}">{intel_link}</a></p>"#,
                silicon = MAC_SILICON.link(),
                intel = MAC_INTEL.link(),
                label = plain(words, "get-mac"),
                intel_note = plain(words, "get-mac-intel-note"),
                silicon_note = plain(words, "get-mac-silicon-note"),
                silicon_link = plain(words, "get-mac-silicon-link"),
                intel_link = plain(words, "get-mac-intel-link"),
            );
        }
        System::Linux(Some(which)) => {
            let (file, label) = package(which);
            button(&mut out, file, label);
        }
        System::Linux(None) => {
            let _ = write!(
                out,
                r#"<p class="get-ask">{}</p><div class="get-choices">"#,
                words.word("get-linux-pick")
            );
            for which in [Package::Deb, Package::Rpm, Package::Arch] {
                let (file, _) = package(which);
                let _ = write!(
                    out,
                    r#"<a class="nmt-btn" data-variant="secondary" data-size="lg" href="{}" data-distro="{}">{}</a>"#,
                    file.link(),
                    distro(which),
                    plain(words, file.computer)
                );
            }
            out.push_str("</div>");
        }
        System::LinuxArm => {
            let _ = write!(
                out,
                r#"<p class="get-ask">{}</p>"#,
                words.word("get-linux-arm")
            );
        }
        System::Phone => {
            let _ = write!(out, r#"<p class="get-ask">{}</p>"#, words.word("get-phone"));
        }
        System::Unknown => {
            let _ = write!(
                out,
                r#"<p class="get-ask">{}</p>"#,
                words.word("get-unknown")
            );
        }
    }
    let _ = write!(
        out,
        r#"<p class="get-more">{}</p></div>"#,
        words.word("get-more")
    );
    out
}

/// The name a Linux's download button and its folded install row share.
const fn distro(which: Package) -> &'static str {
    match which {
        Package::Deb => "deb",
        Package::Rpm => "rpm",
        Package::Arch => "arch",
    }
}

/// What to do once the file is down, for this computer; nothing where there is no file.
fn next(system: System, words: &Speaker<'_>) -> String {
    let steps: Vec<String> = match system {
        System::Windows => vec![
            words.word("start-next-windows"),
            words.word("start-next-open"),
        ],
        System::Mac => vec![
            words.word("start-next-mac"),
            words.word("start-next-mac-open"),
            words.word("start-next-choose"),
        ],
        System::Linux(Some(which)) => {
            let says = if which == Package::Arch {
                "start-next-arch"
            } else {
                "start-next-linux"
            };
            let install = format!(
                "{}{}",
                words.word(says),
                command(&install_command(which), words)
            );
            vec![install, words.word("start-next-open")]
        }
        System::Linux(None) => {
            // One folded row for each Linux: the page cannot tell which one this is, and
            // three commands in a row read as three steps. The download button of a
            // Linux opens its row and folds the others (choose.js).
            let mut install = format!(
                r#"{}<div class="nmt-list distros">"#,
                words.word("start-next-linux")
            );
            for which in [Package::Deb, Package::Rpm, Package::Arch] {
                let (file, _) = package(which);
                let _ = write!(
                    install,
                    r#"<details class="nmt-details" data-distro="{}"><summary>{}</summary><div>{}</div></details>"#,
                    distro(which),
                    plain(words, file.computer),
                    command(&install_command(which), words)
                );
            }
            install.push_str("</div>");
            vec![install, words.word("start-next-open")]
        }
        System::Unknown => vec![words.word("start-next-any"), words.word("start-next-open")],
        System::LinuxArm | System::Phone => return String::new(),
    };
    let mut out = format!(
        r#"<div class="next nmt-prose"><h2>{}</h2><ol>"#,
        words.word("start-next-title")
    );
    for step in steps {
        let _ = write!(out, "<li>{step}</li>");
    }
    out.push_str("</ol>");
    if matches!(system, System::Windows | System::Mac) {
        let _ = write!(
            out,
            r#"<p class="fine">{}</p>"#,
            words.word("start-next-why")
        );
    }
    let _ = write!(
        out,
        r#"<p class="fine">{}</p><p class="fine">{}</p></div>"#,
        words.word("start-next-already"),
        words.word("start-next-stuck")
    );
    out
}

/// Every file, one link each, named by the computer it is for.
fn files(words: &Speaker<'_>) -> String {
    let mut out = String::from(r#"<ul class="files nmt-cols">"#);
    for file in FILES {
        let _ = write!(
            out,
            r#"<li><a class="nmt-card" data-pad="sm" href="{link}"><span class="nmt-card-title">{computer}</span><p>{name}</p></a></li>"#,
            link = file.link(),
            name = file.name(),
            computer = words.word(file.computer),
        );
    }
    out.push_str("</ul>");
    out
}

/// The line under the header offering the page in `offered`, at `path` in it; written
/// in the offered language, since that is the one the visitor reads.
pub(crate) fn offer(offered: &'static Language, path: &str, words: &Speaker<'_>) -> String {
    format!(
        r#"<div class="offer page-box" lang="{tag}"><div class="nmt-banner" data-tone="info"><svg aria-hidden="true" focusable="false"><use href="/assets/ui/icons.svg#languages"></use></svg><p><a href="{path}" hreflang="{tag}" data-lang="{tag}">{offer}</a></p><button class="nmt-icon-btn" data-size="sm" type="button" data-offer-close aria-label="{close}" hidden><svg aria-hidden="true" focusable="false"><use href="/assets/ui/icons.svg#x"></use></svg></button></div></div>"#,
        tag = offered.tag,
        path = html_escaped(path),
        offer = plain(words, "language-offer"),
        close = plain(words, "language-offer-close"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::ENGLISH;
    use crate::words::Words;

    fn hrefs(html: &str) -> Vec<&str> {
        html.split("href=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    }

    #[test]
    fn each_computer_gets_its_own_file_first_and_every_link_is_a_file() {
        let words = Words::repository();
        let english = words.speaker(&ENGLISH);
        let first = |system| {
            let html = get(system, &english);
            hrefs(&html).first().map(|href| (*href).to_owned())
        };
        let file = |file: &File| Some(file.link());
        assert_eq!(first(System::Windows), file(&WINDOWS));
        assert_eq!(first(System::Mac), file(&MAC_SILICON));
        assert_eq!(first(System::Linux(Some(Package::Rpm))), file(&RPM));
        assert_eq!(first(System::Linux(Some(Package::Deb))), file(&DEB));
        assert_eq!(first(System::Linux(Some(Package::Arch))), file(&ARCH));
        assert_eq!(first(System::Linux(None)), file(&DEB));
        for system in [
            System::Windows,
            System::Mac,
            System::Linux(None),
            System::Linux(Some(Package::Rpm)),
            System::LinuxArm,
            System::Phone,
            System::Unknown,
        ] {
            let html = format!(
                "{}{}{}",
                get(system, &english),
                next(system, &english),
                files(&english)
            );
            assert!(!html.contains("releases/latest\""), "{html}");
            for href in hrefs(&html) {
                assert!(
                    href.starts_with(&release())
                        || href.starts_with('#')
                        || href.starts_with("/start")
                        || href.starts_with("/assets/ui/icons.svg#"),
                    "{href}"
                );
            }
        }
    }
}
