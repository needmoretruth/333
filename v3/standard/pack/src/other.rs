//! The modules and bridge programs every package carries, and the Windows and
//! macOS packages.

use crate::util::{Result, absolute, at, files, fresh, install, output, put, run, starting, work};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The official modules every package carries: update, archive, meet, arti
/// (Tor built in), esp32 (a board on the USB cable), share (a whole copy of 333
/// to hand on, and the Scripture) mail (the letters) and offline
/// (names whose keys are on a computer without the internet). Standard installs all
/// but the update notifier switched off: a node with a Tor module on connects
/// only through it, so turning it on is the user's choice, made after the
/// warning where Tor is blocked. 333-mod-tor needs a tor program and stays for
/// those who install one.
const MODULES: [&str; 8] = ["update", "archive", "meet", "arti", "esp32", "share", "mail", "offline"];

/// The board firmware images the ESP32 module writes: headless and with the
/// screen, each whole and as the app alone.
const BOARD_IMAGES: [&str; 4] = ["zero-full.bin", "zero-app.bin", "zero-screen-full.bin", "zero-screen-app.bin"];

/// Copies the board images from `board` (when given) into `dest`, the folder
/// `esp32` beside the modules folder, where Standard points the module at them.
///
/// # Errors
/// When an image is missing.
pub(crate) fn board_images(board: Option<&Path>, dest: &Path) -> Result {
    let Some(board) = board else { return Ok(()) };
    for i in BOARD_IMAGES {
        install(&board.join(i), &dest.join(i), 0o644)?;
    }
    Ok(())
}

/// What a package is made of: folders, some of them left out of a package for a test.
pub(crate) struct Carried {
    /// The programs.
    pub(crate) bin: PathBuf,
    /// The signed modules.
    pub(crate) modules: PathBuf,
    /// The Tor bridge programs.
    pub(crate) transports: Option<PathBuf>,
    /// The board images.
    pub(crate) board: Option<PathBuf>,
    /// The signed plugins.
    pub(crate) plugins: Option<PathBuf>,
}

/// Copies the plugins 333 made from `from` (when given), a release's folder or one `333-plugin
/// release` made, into `dest`, the folder `plugins` beside the modules folder: their list and
/// each plugin it names. Their pictures are inside them.
///
/// # Errors
/// When the list, or a plugin it names, is missing.
pub(crate) fn plugins(from: Option<&Path>, dest: &Path) -> Result {
    let Some(from) = from else { return Ok(()) };
    let list = from.join(PLUGINS);
    let text = std::fs::read_to_string(&list).map_err(at(&list))?;
    install(&list, &dest.join(PLUGINS), 0o644)?;
    for id in text.lines().filter_map(|l| l.split_once(' ')).map(|(id, _)| id) {
        let name = format!("{id}.{PLUGIN}");
        install(&from.join(&name), &dest.join(&name), 0o644)?;
    }
    Ok(())
}

/// The end of a plugin's file.
const PLUGIN: &str = "333plugin";
/// The list of the plugins needmoretruth made (`333-plugin release`).
pub(crate) const PLUGINS: &str = "333-plugins.txt";

/// The bridge programs, each at a release tag and the commit it must be.
const TRANSPORTS: [(&str, &str, &str); 2] = [("lyrebird", "0.10.0", "59ac7e400c38"), ("snowflake", "v2.15.4", "1c644981fb56")];
const TRANSPORT_HOME: &str = "https://gitlab.torproject.org/tpo/anti-censorship/pluggable-transports";

const fn exe(windows: bool) -> &'static str {
    if windows { ".exe" } else { "" }
}

/// Lays the modules out as a module source: each program named
/// `<program>-<version>-<arch>-<os>`, and a manifest signed with the source
/// key's seed. 333 Standard installs them with `333-nano module add`, which
/// checks each file against the manifest and the manifest against a key the
/// node trusts: at a release the official key, in a test a key the test home
/// trusts.
///
/// # Errors
/// When a module is missing or signing fails.
pub(crate) fn modules(bin: &Path, target: &str, version: &str, seed: &Path, sign: &Path, out: &Path) -> Result {
    let out = fresh(out)?;
    for m in MODULES {
        install(&bin.join(format!("333-mod-{m}{}", exe(target.ends_with("-windows")))), &out.join(format!("333-mod-{m}-{version}-{target}")), 0o644)?;
    }
    output(Command::new(sign).arg("manifest").arg(seed).arg(&out)).map(|_| ())
}

/// The same folder taken from a release that is already signed (`n333-sign
/// release` signed it where the key is; the workflow that packages never holds
/// it): this target's modules and the release's manifest and signature, which
/// list every system's files and so also these.
///
/// # Errors
/// When the release folder lacks a module or the manifest.
pub(crate) fn signed_modules(release: &Path, target: &str, version: &str, out: &Path) -> Result {
    let out = fresh(out)?;
    for m in MODULES {
        let name = format!("333-mod-{m}-{version}-{target}");
        install(&release.join(&name), &out.join(&name), 0o644)?;
    }
    // Both manifests: builds from 0.12.1 read the one the key set signed
    // (333-manifest-2), older builds the one of the single key.
    for name in ["333-manifest.txt", "333-manifest.sig", "333-manifest-2.txt", "333-manifest-2.sig"] {
        install(&release.join(name), &out.join(name), 0o644)?;
    }
    Ok(())
}

/// Builds lyrebird (obfs4, webtunnel, meek) and snowflake-client from source
/// at their pinned tags, checking each tag is the commit named here. Both are
/// BSD licensed; their licence texts go beside them into every package.
///
/// # Errors
/// When git or go fails, or a tag moved.
pub(crate) fn transports(goos: &str, goarch: &str, out: &Path) -> Result {
    std::fs::create_dir_all(out).map_err(at(out))?;
    let out = absolute(out)?;
    let w = work("transports")?;
    let built = build_transports(goos, goarch, &out, &w);
    let _ = std::fs::remove_dir_all(&w);
    built
}

fn build_transports(goos: &str, goarch: &str, out: &Path, w: &Path) -> Result {
    let suffix = exe(goos == "windows");
    for (name, tag, commit) in TRANSPORTS {
        let src = w.join(name);
        run(Command::new("git")
            .args(["-c", "advice.detachedHead=false", "clone", "-q", "--depth", "1", "--branch", tag])
            .arg(format!("{TRANSPORT_HOME}/{name}.git"))
            .arg(&src))?;
        let head = output(Command::new("git").arg("-C").arg(&src).args(["rev-parse", "HEAD"]))?;
        if !head.starts_with(commit) {
            return Err(format!("{name} {tag} is {head}, not {commit}"));
        }
        let (dir, program, flags) = match name {
            "lyrebird" => (src.clone(), "lyrebird", format!("-s -w -X main.lyrebirdVersion={tag}")),
            _ => (src.join("client"), "snowflake-client", "-s -w".to_string()),
        };
        let target = if name == "lyrebird" { "./cmd/lyrebird" } else { "." };
        run(Command::new("go")
            .args(["build", "-trimpath"])
            .arg(format!("-ldflags={flags}"))
            .arg("-o")
            .arg(out.join(format!("{program}{suffix}")))
            .arg(target)
            .current_dir(&dir)
            .env("CGO_ENABLED", "0")
            .env("GOOS", goos)
            .env("GOARCH", goarch))?;
        install(&src.join("LICENSE"), &out.join(format!("LICENSE.{name}")), 0o644)?;
        let notices = go_notices(&out.join(format!("{program}{suffix}")), &format!("{program} {tag}"))?;
        put(&out.join(format!("NOTICES.{name}")), notices.as_bytes(), 0o644)?;
    }
    Ok(())
}

/// The notices of what Go compiled into `binary`: the standard library and every
/// module, as `go version -m` lists them from the binary itself, each followed by
/// the licence files the module ships (from the module cache the build filled).
fn go_notices(binary: &Path, what: &str) -> Result<String> {
    let listed = output(Command::new("go").args(["version", "-m"]).arg(binary))?;
    let cache = PathBuf::from(output(Command::new("go").args(["env", "GOMODCACHE"]))?.trim());
    let root = PathBuf::from(output(Command::new("go").args(["env", "GOROOT"]))?.trim());
    let go = listed.lines().next().and_then(|l| l.rsplit(' ').next()).unwrap_or("go").to_string();
    let mut out = format!("{what} is built with {go} and the Go modules below. Each line names one, and the licence text it ships follows it.\n");
    out.push_str(&format!("\n== Go standard library {go} ==\n\n{}", licence_files(&root)));
    for (path, version) in go_modules(&listed) {
        let dir = cache.join(format!("{}@{version}", escape(&path)));
        out.push_str(&format!("\n== {path} {version} ==\n\n{}", licence_files(&dir)));
    }
    Ok(out)
}

/// The modules in `go version -m` output: each `dep` line, or the `=>` line that
/// replaces it.
fn go_modules(listed: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in listed.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["dep", path, version, ..] => out.push(((*path).to_string(), (*version).to_string())),
            ["=>", path, version, ..] => {
                if let Some(last) = out.last_mut() {
                    *last = ((*path).to_string(), (*version).to_string());
                }
            }
            _ => {}
        }
    }
    out
}

/// A module path as the module cache spells it: each capital letter as `!` and the
/// letter in lower case.
fn escape(path: &str) -> String {
    path.chars().map(|c| if c.is_ascii_uppercase() { format!("!{}", c.to_ascii_lowercase()) } else { c.to_string() }).collect()
}

/// The licence, notice and patent files at the top of `dir`, one after another.
fn licence_files(dir: &Path) -> String {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            ["license", "licence", "copying", "notice", "patents"].iter().any(|s| n.starts_with(s))
        })
        .collect();
    names.sort();
    if names.is_empty() {
        return "(this module ships no licence file)\n".to_string();
    }
    names.iter().filter_map(|p| std::fs::read_to_string(p).ok()).map(|t| t.replace("\r\n", "\n") + "\n").collect()
}

/// A path as Inno Setup's compiler reads it: as it is on Windows, through
/// winepath when the compiler runs under Wine.
fn for_compiler(path: &Path, wine: bool) -> Result<String> {
    if wine { output(Command::new("wine").args(["winepath", "-w"]).arg(path)) } else { Ok(path.display().to_string()) }
}

/// The Windows installer, by Inno Setup's compiler from `333-standard.iss`.
///
/// # Errors
/// When a program is missing or the compiler fails.
pub(crate) fn windows(of: &Carried, version: &str, out: &Path, iscc: &[&str]) -> Result {
    let w = work("windows")?;
    let source = w.join("source");
    for p in ["333-standard", "333-nano", n333_modkit::update::PROGRAM, n333_modkit::update::PLUGIN] {
        install(&of.bin.join(format!("{p}.exe")), &source.join(format!("{p}.exe")), 0o755)?;
    }
    board_images(of.board.as_deref(), &source.join("esp32"))?;
    plugins(of.plugins.as_deref(), &source.join("plugins"))?;
    for m in starting(&of.modules, "333-")? {
        if let Some(name) = m.file_name() {
            install(&m, &source.join("modules").join(name), 0o644)?;
        }
    }
    if let Some(t) = &of.transports {
        for p in ["lyrebird.exe", "snowflake-client.exe"] {
            install(&t.join(p), &source.join(p), 0o755)?;
        }
        for l in starting(t, "LICENSE.")?.into_iter().chain(starting(t, "NOTICES.")?) {
            if let Some(name) = l.file_name() {
                install(&l, &source.join("licenses").join(name), 0o644)?;
            }
        }
    }
    put(&source.join("licenses").join("THIRD-PARTY.md"), files::THIRD_PARTY.as_bytes(), 0o644)?;
    let (icon, iss) = (w.join("333-standard.ico"), w.join("333-standard.iss"));
    put(&icon, files::ICO, 0o644)?;
    put(&iss, files::ISS.as_bytes(), 0o644)?;
    for (name, words) in files::ISL {
        put(&w.join(name), words.as_bytes(), 0o644)?;
    }
    std::fs::create_dir_all(out).map_err(at(out))?;
    // The installer lays them out just so, the icon at the top.
    put(&source.join("333-standard.ico"), files::ICO, 0o644)?;
    crate::app::list(&source, "x86_64-windows", version, out)?;
    let wine = iscc.first() == Some(&"wine");
    let (program, words) = iscc.split_first().ok_or("no compiler")?;
    let built = run(Command::new(program)
        .args(words)
        .arg("/Q")
        .arg(for_compiler(&iss, wine)?)
        .env("N333_VERSION", version)
        .env("N333_SOURCE", for_compiler(&source, wine)?)
        .env("N333_ICON", for_compiler(&icon, wine)?)
        .env("N333_OUTPUT", for_compiler(&absolute(out)?, wine)?));
    let _ = std::fs::remove_dir_all(&w);
    built
}

/// The macOS app, on a Mac. The node starts at login from a launchd agent of
/// the user (`333-nano start`, which the window runs), which names the nano
/// inside the app: an app moved after its first start keeps an agent pointing
/// at the old place until the window is opened from the new one and starts
/// the node again.
///
/// # Errors
/// When a program is missing or Apple's tools fail.
pub(crate) fn macos(of: &Carried, version: &str, out: &Path) -> Result {
    std::fs::create_dir_all(out).map_err(at(out))?;
    let app = fresh(&out.join("333 Standard.app"))?;
    let (programs, resources) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
    for p in ["333-standard", "333-nano", n333_modkit::update::PROGRAM, n333_modkit::update::PLUGIN] {
        install(&of.bin.join(p), &programs.join(p), 0o755)?;
    }
    board_images(of.board.as_deref(), &resources.join("esp32"))?;
    plugins(of.plugins.as_deref(), &resources.join("plugins"))?;
    for m in starting(&of.modules, "333-")? {
        if let Some(name) = m.file_name() {
            install(&m, &resources.join("modules").join(name), 0o644)?;
        }
    }
    if let Some(t) = &of.transports {
        for p in ["lyrebird", "snowflake-client"] {
            install(&t.join(p), &resources.join(p), 0o755)?;
        }
        for l in starting(t, "LICENSE.")?.into_iter().chain(starting(t, "NOTICES.")?) {
            if let Some(name) = l.file_name() {
                install(&l, &resources.join(name), 0o644)?;
            }
        }
    }
    put(&resources.join("THIRD-PARTY.md"), files::THIRD_PARTY.as_bytes(), 0o644)?;
    // The Mac offers an app the languages it has folders for.
    for (lang, words) in files::MAC_WORDS.lines().filter_map(|l| l.split_once(" = ")) {
        put(&resources.join(format!("{lang}.lproj/InfoPlist.strings")), format!("\"NSLocalNetworkUsageDescription\" = \"{words}\";\n").as_bytes(), 0o644)?;
    }
    put(&app.join("Contents/Info.plist"), files::INFO_PLIST.replace("@VERSION@", version).as_bytes(), 0o644)?;
    let w = work("macos")?;
    let set: PathBuf = w.join("333-standard.iconset");
    let big = w.join("512.png");
    put(&big, files::ICONS[3].1, 0o644)?;
    std::fs::create_dir_all(&set).map_err(at(&set))?;
    for s in [16u32, 32, 128, 256, 512] {
        for (scale, name) in [(1, format!("icon_{s}x{s}.png")), (2, format!("icon_{s}x{s}@2x.png"))] {
            if s * scale <= 512 {
                let px = (s * scale).to_string();
                output(Command::new("sips").args(["-z", &px, &px]).arg(&big).arg("--out").arg(set.join(name)))?;
            }
        }
    }
    run(Command::new("iconutil").args(["-c", "icns"]).arg(&set).arg("-o").arg(resources.join("333-standard.icns")))?;
    let _ = std::fs::remove_dir_all(&w);
    run(Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(&app))?;
    applications_link(out)
}

/// A link to the Applications folder beside the app, so the disk image made of
/// `out` shows where to drag it, as Mac apps do.
fn applications_link(out: &Path) -> Result {
    let link = out.join("Applications");
    if link.symlink_metadata().is_ok() {
        std::fs::remove_file(&link).map_err(at(&link))?;
    }
    #[cfg(unix)]
    return std::os::unix::fs::symlink("/Applications", &link).map_err(at(&link));
    #[cfg(not(unix))]
    Err(format!("{}: the macOS app is made on a Mac", link.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0.333.4 shipped the Letters plugin and left out the module that carries letters.
    #[test]
    fn a_package_carries_every_module_a_plugin_can_switch() {
        for m in n333_plugin::names::modules() {
            assert!(MODULES.contains(&m), "{m} is in no package");
        }
    }

    /// The three are in every package, switched on without the internet.
    #[test]
    #[allow(clippy::unwrap_used, reason = "a test")]
    fn a_package_carries_every_plugin_its_list_names() {
        let dir = std::env::temp_dir().join(format!("n333-pack-plugins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (from, to) = (dir.join("release"), dir.join("app"));
        std::fs::create_dir_all(&from).unwrap();
        assert!(plugins(Some(&from), &to).is_err(), "no list");
        std::fs::write(from.join(PLUGINS), "anon {}\nlight {}\n").unwrap();
        for f in ["anon.333plugin", "anon.png"] {
            std::fs::write(from.join(f), f).unwrap();
        }
        assert!(plugins(Some(&from), &to).is_err(), "one is missing");
        std::fs::write(from.join("light.333plugin"), "l").unwrap();
        plugins(Some(&from), &to).unwrap();
        let mut names: Vec<_> = std::fs::read_dir(&to).unwrap().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        names.sort();
        assert_eq!(names, [PLUGINS, "anon.333plugin", "light.333plugin"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_modules_of_a_go_binary_are_read_with_their_replacements() {
        let listed = "/x/lyrebird: go1.25.1\n\tpath\tgitlab.torproject.org/lyrebird/cmd/lyrebird\n\tmod\tgitlab.torproject.org/lyrebird\t(devel)\t\n\tdep\tfilippo.io/edwards25519\tv1.1.0\th1:abc=\n\tdep\tgithub.com/Foo/bar\tv0.1.0\n\t=>\tgithub.com/Fork/bar\tv0.1.1\th1:def=\n\tbuild\t-trimpath=true\n";
        let m = go_modules(listed);
        assert_eq!(m, vec![("filippo.io/edwards25519".to_string(), "v1.1.0".to_string()), ("github.com/Fork/bar".to_string(), "v0.1.1".to_string())]);
        assert_eq!(escape("github.com/Fork/bar"), "github.com/!fork/bar");
    }

    #[cfg(unix)]
    #[test]
    #[allow(clippy::unwrap_used, reason = "a test")]
    fn the_disk_image_shows_where_to_drag_the_app() {
        let out = std::env::temp_dir().join(format!("n333-pack-dmg-{}", std::process::id()));
        std::fs::create_dir_all(&out).unwrap();
        applications_link(&out).unwrap();
        applications_link(&out).unwrap();
        assert_eq!(std::fs::read_link(out.join("Applications")).unwrap(), Path::new("/Applications"), "made again over the old one");
        let _ = std::fs::remove_dir_all(&out);
    }
}
