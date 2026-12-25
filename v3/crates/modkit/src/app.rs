//! The files an installed 333 Standard is made of, on every system
//! (`spec/modules.md`, section 7), so the app can be handed on as it is
//! installed, with no installer and no internet.
//!
//! The installers lay the same files out in three ways. Handed on, they lie in
//! one folder, which runs as it is, and is handed on from there again:
//!
//! | here | installed on Linux | on Windows, or handed on | in the macOS app |
//! |---|---|---|---|
//! | programs | `usr/bin/`, `usr/lib/333/` | at the top | `Contents/MacOS/`, `Contents/Resources/` |
//! | `modules/`, `esp32/`, `plugins/` | `usr/lib/333/` | at the top | `Contents/Resources/` |
//! | notices | `usr/share/doc/333-standard/` | `licenses/` | `Contents/Resources/` |
//!
//! Only files whose place and name are the app's own are ever taken
//! ([`belongs`]). Whatever else lies in the folder the app runs from, a node's
//! home among it, is not looked at.

use std::path::{Path, PathBuf};

/// The folder of a macOS app.
pub const MAC_FOLDER: &str = "333 Standard.app";
/// The folder the app lies in when it is handed on, on Windows and Linux.
pub const FOLDER: &str = "app";

/// The folder an app for `target` is handed on in.
#[must_use]
pub fn folder(target: &str) -> &'static str {
    if target.ends_with("-macos") { MAC_FOLDER } else { FOLDER }
}

/// How an app's files lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Laid {
    /// As the Linux packages install them, under `usr`.
    Usr,
    /// In one folder.
    Flat,
    /// In a macOS app.
    Mac,
}

/// An installed 333 Standard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// The folder its files are found from: `usr`, the one folder, or the
    /// `.app`.
    pub root: PathBuf,
    laid: Laid,
}

/// One of its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Its path in the app as it is handed on.
    pub path: String,
    /// Where it lies here.
    pub from: PathBuf,
}

/// The programs of an app that lies in one folder. `install.sh` names them too, being a
/// script; a test holds the two together.
const FLAT: [&str; 5] = ["333-standard", "333-nano", crate::update::PLUGIN, "lyrebird", "snowflake-client"];

/// Whether the file `path` of an app handed on for `target` is the app's own, by
/// its place and name.
#[must_use]
pub fn belongs(path: &str, target: &str) -> bool {
    let exe = if target.ends_with("-windows") { ".exe" } else { "" };
    let program = |name: &str, of: &[&str]| name.strip_suffix(exe).is_some_and(|n| of.contains(&n));
    let notice = |name: &str| {
        name == "THIRD-PARTY.md"
            || name == "copyright"
            || ["LICENSE.", "NOTICES."].iter().any(|p| name.strip_prefix(p).is_some_and(|n| ["lyrebird", "snowflake"].contains(&n)))
    };
    let module = |name: &str| {
        let program = name
            .strip_prefix(crate::PROGRAM_PREFIX)
            .and_then(|n| n.strip_suffix(target)?.strip_suffix('-')?.split_once('-'))
            .is_some_and(|(n, v)| crate::valid_name(n) && crate::copy::List::versioned(v));
        program || ["333-manifest.txt", "333-manifest.sig", "333-manifest-2.txt", "333-manifest-2.sig"].contains(&name)
    };
    let image = |name: &str| ["zero-full.bin", "zero-app.bin", "zero-screen-full.bin", "zero-screen-app.bin"].contains(&name);
    let plugin = |name: &str| name == "333-plugins.txt" || name.strip_suffix(".333plugin").is_some_and(crate::valid_name);
    let parts: Vec<&str> = path.split('/').collect();
    if target.ends_with("-macos") {
        return match parts.as_slice() {
            ["Contents", "Info.plist"] | ["Contents", "_CodeSignature", "CodeResources"] => true,
            ["Contents", "MacOS", name] => program(name, &["333-standard", "333-nano", crate::update::PROGRAM, crate::update::PLUGIN]),
            ["Contents", "Resources", name] => *name == "333-standard.icns" || program(name, &["lyrebird", "snowflake-client"]) || notice(name),
            ["Contents", "Resources", "modules", name] => module(name),
            ["Contents", "Resources", "esp32", name] => image(name),
            ["Contents", "Resources", "plugins", name] => plugin(name),
            _ => false,
        };
    }
    match parts.as_slice() {
        [name] => {
            program(name, &FLAT)
                || (target.ends_with("-windows") && (*name == "333-standard.ico" || program(name, &[crate::update::PROGRAM])))
                || (target.ends_with("-linux") && ["install.sh", "333-standard.png"].contains(name))
        }
        ["modules", name] => module(name),
        ["esp32", name] => image(name),
        ["plugins", name] => plugin(name),
        ["licenses", name] => notice(name),
        _ => false,
    }
}

/// Whether a person may run the file `path` of an app handed on.
#[must_use]
pub fn runs(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    ["333-standard", "333-nano", "lyrebird", "snowflake-client", "install.sh", crate::update::PROGRAM, crate::update::PLUGIN]
        .contains(&name.strip_suffix(".exe").unwrap_or(name))
}

impl App {
    /// The app the program `nano` is part of; `None` when it is a node alone.
    #[must_use]
    pub fn of(nano: &Path) -> Option<Self> {
        // As it was started and with its links resolved: a package may link
        // `/usr/bin` elsewhere, a person may link the program.
        [nano.to_path_buf(), crate::os::resolved(nano)].iter().filter_map(|n| n.parent()).find_map(|dir| {
            let holds = |modules: &str| dir.join(modules).join(crate::manifest::TEXT_NAME).is_file();
            if !dir.join(crate::os::program_name("333-standard")).is_file() {
                return None;
            }
            let up = |n: usize| dir.ancestors().nth(n).map(Path::to_path_buf);
            if holds("modules") {
                Some(Self { root: dir.to_path_buf(), laid: Laid::Flat })
            } else if holds("../lib/333/modules") {
                Some(Self { root: up(1)?, laid: Laid::Usr })
            } else if holds("../Resources/modules") {
                Some(Self { root: up(2)?, laid: Laid::Mac })
            } else {
                None
            }
        })
    }

    /// Whether it is a macOS app.
    pub(crate) fn is_mac(&self) -> bool {
        self.laid == Laid::Mac
    }

    /// Whether its files lie in one folder.
    pub(crate) fn is_flat(&self) -> bool {
        self.laid == Laid::Flat
    }

    /// The Linux app under the folder `usr` of a package not installed.
    #[must_use]
    pub fn of_tree(usr: &Path) -> Self {
        Self { root: usr.to_path_buf(), laid: Laid::Usr }
    }

    /// The app whose files lie in the one folder `root`, or in the macOS app
    /// `root`, for `target`.
    #[must_use]
    pub fn of_folder(root: &Path, target: &str) -> Self {
        Self { root: root.to_path_buf(), laid: if target.ends_with("-macos") { Laid::Mac } else { Laid::Flat } }
    }

    /// Its files for `target`, in path order: every plain file whose place and
    /// name are the app's own. A link is not followed.
    #[must_use]
    pub fn pieces(&self, target: &str) -> Vec<Piece> {
        // Where each folder of the app handed on lies here.
        let folders: &[(&str, &str)] = match self.laid {
            Laid::Usr => &[
                ("bin", ""),
                ("lib/333", ""),
                ("share/icons/hicolor/256x256/apps", ""),
                ("lib/333/modules", "modules/"),
                ("lib/333/esp32", "esp32/"),
                ("lib/333/plugins", "plugins/"),
                ("share/doc/333-standard", "licenses/"),
            ],
            Laid::Flat => &[("", ""), ("modules", "modules/"), ("esp32", "esp32/"), ("plugins", "plugins/"), ("licenses", "licenses/")],
            Laid::Mac => &[
                ("Contents", "Contents/"),
                ("Contents/_CodeSignature", "Contents/_CodeSignature/"),
                ("Contents/MacOS", "Contents/MacOS/"),
                ("Contents/Resources", "Contents/Resources/"),
                ("Contents/Resources/modules", "Contents/Resources/modules/"),
                ("Contents/Resources/esp32", "Contents/Resources/esp32/"),
                ("Contents/Resources/plugins", "Contents/Resources/plugins/"),
            ],
        };
        let mut out: Vec<Piece> = Vec::new();
        for (here, there) in folders {
            for e in std::fs::read_dir(self.root.join(here)).into_iter().flatten().flatten() {
                let path = format!("{there}{}", e.file_name().to_string_lossy());
                if belongs(&path, target) && e.file_type().is_ok_and(|t| t.is_file()) && !out.iter().any(|p| p.path == path) {
                    out.push(Piece { path, from: e.path() });
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn lay(root: &Path, files: &[&str]) {
        for f in files {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, f).unwrap();
        }
    }

    /// An app handed on is put among a person's apps whole.
    #[test]
    fn the_script_that_installs_a_copy_names_every_part() {
        let script = include_str!("../../../standard/packaging/install.sh");
        let lists: Vec<Vec<&str>> = script
            .lines()
            .filter_map(|l| l.trim().strip_prefix("for p in 333-standard 333-nano ")?.strip_suffix("; do"))
            .map(|l| l.split(' ').collect())
            .collect();
        let [_, copied, run] = lists.as_slice() else { panic!("{lists:?}") };
        for name in &FLAT[2..] {
            assert!(copied.contains(name) && run.contains(name), "{name}");
        }
        for name in ["install.sh", "333-standard.png", "modules", "esp32", "plugins", "licenses"] {
            assert!(copied.contains(&name), "{name}");
        }
    }

    fn paths(a: &App, target: &str) -> Vec<String> {
        a.pieces(target).into_iter().map(|p| p.path).collect()
    }

    #[test]
    #[allow(clippy::too_many_lines, reason = "a list of files for each system an app is laid out on")]
    fn an_app_is_its_own_files_wherever_it_lies_and_nothing_beside_them() {
        let dir = std::env::temp_dir().join(format!("n333-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let exe = |n: &str| crate::os::program_name(n);
        // What a person may have in the folder: a home, a backup, keys named like modules.
        let own = [
            "settings",
            "identity",
            "node/identities/me",
            "333-backups/a.txt",
            "modules/installed",
            "modules/333-mod-arti.key",
            "modules/arti/key",
            "plugins/list.json",
            "plugins/anon/plugin.toml",
        ];
        let flat = dir.join("flat");
        let (standard, nano) = (exe("333-standard"), exe("333-nano"));
        let target = crate::target_here();
        let module = format!("modules/333-mod-share-0.333.2-{target}");
        lay(
            &flat,
            &[
                &standard,
                &nano,
                "modules/333-manifest.txt",
                &module,
                "esp32/zero-app.bin",
                "plugins/333-plugins.txt",
                "plugins/anon.333plugin",
                "licenses/THIRD-PARTY.md",
            ],
        );
        lay(&flat, &own);
        let a = App::of(&flat.join(&nano)).unwrap();
        if !cfg!(target_os = "macos") {
            let mut want = vec![
                nano,
                standard,
                "esp32/zero-app.bin".into(),
                "licenses/THIRD-PARTY.md".into(),
                "modules/333-manifest.txt".into(),
                module,
                "plugins/333-plugins.txt".into(),
                "plugins/anon.333plugin".into(),
            ];
            want.sort();
            assert_eq!(paths(&a, &target), want);
        }
        let usr = dir.join("usr");
        lay(
            &usr,
            &[
                "bin/333-standard",
                "bin/333-nano",
                "bin/ls",
                "lib/333/lyrebird",
                "lib/333/333-plugin",
                "lib/333/modules/333-manifest.txt",
                "lib/333/plugins/333-plugins.txt",
                "share/doc/333-standard/copyright",
            ],
        );
        assert_eq!(
            paths(&App::of_tree(&usr), "x86_64-linux"),
            ["333-nano", "333-plugin", "333-standard", "licenses/copyright", "lyrebird", "modules/333-manifest.txt", "plugins/333-plugins.txt"]
        );
        let mac = dir.join(MAC_FOLDER);
        lay(
            &mac,
            &[
                "Contents/Info.plist",
                "Contents/MacOS/333-nano",
                "Contents/Resources/modules/333-manifest.txt",
                "Contents/Resources/plugins/light.333plugin",
                "Contents/MacOS/node/settings",
            ],
        );
        // What the Finder keeps an icon of one's own in; Windows takes no such name.
        #[cfg(unix)]
        lay(&mac, &["Icon\r"]);
        assert_eq!(
            paths(&App::of_folder(&mac, "aarch64-macos"), "aarch64-macos"),
            ["Contents/Info.plist", "Contents/MacOS/333-nano", "Contents/Resources/modules/333-manifest.txt", "Contents/Resources/plugins/light.333plugin"]
        );
        // A node alone is no app.
        lay(&dir.join("alone"), &[&exe("333-nano")]);
        assert_eq!(App::of(&dir.join("alone").join(exe("333-nano"))), None);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(flat.join("identity"), flat.join("lyrebird")).unwrap();
            assert!(!paths(&a, "x86_64-linux").contains(&"lyrebird".to_string()), "a link leads to what is not the app's");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_like_the_apps_is_not_the_apps() {
        for bad in [
            "modules/333-mod-arti-key-x86_64-linux",
            "modules/333-mod-x-1.0-aarch64-linux",
            "node/333-nano",
            "333-nano.key",
            "licenses/LICENSE.mine",
            "../333-nano",
            "plugins/key",
            "plugins/../a.333plugin",
        ] {
            assert!(!belongs(bad, "x86_64-linux"), "{bad}");
        }
        assert!(belongs("333-nano.exe", "x86_64-windows") && !belongs("333-nano", "x86_64-windows"));
    }
}
