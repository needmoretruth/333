//! The modules and bridge programs every package carries, and the Windows and
//! macOS packages.

use crate::util::{Result, absolute, at, files, fresh, install, output, put, run, starting, work};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The official modules every package carries: update, archive, meet, arti
/// (Tor built in) and esp32 (a board on the USB cable). Standard installs all
/// but the update notifier switched off: a node with a Tor module on connects
/// only through it, so turning it on is the user's choice, made after the
/// warning where Tor is blocked. 333-mod-tor needs a tor program and stays for
/// those who install one.
const MODULES: [&str; 5] = ["update", "archive", "meet", "arti", "esp32"];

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
    }
    Ok(())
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
pub(crate) fn windows(bin: &Path, modules: &Path, transports: Option<&Path>, board: Option<&Path>, version: &str, out: &Path, iscc: &[&str]) -> Result {
    let w = work("windows")?;
    let source = w.join("source");
    for p in ["333-standard", "333-nano"] {
        install(&bin.join(format!("{p}.exe")), &source.join(format!("{p}.exe")), 0o755)?;
    }
    board_images(board, &source.join("esp32"))?;
    for m in starting(modules, "333-")? {
        if let Some(name) = m.file_name() {
            install(&m, &source.join("modules").join(name), 0o644)?;
        }
    }
    if let Some(t) = transports {
        for p in ["lyrebird.exe", "snowflake-client.exe"] {
            install(&t.join(p), &source.join(p), 0o755)?;
        }
        for l in starting(t, "LICENSE.")? {
            if let Some(name) = l.file_name() {
                install(&l, &source.join("licenses").join(name), 0o644)?;
            }
        }
    }
    let (icon, iss) = (w.join("333-standard.ico"), w.join("333-standard.iss"));
    put(&icon, files::ICO, 0o644)?;
    put(&iss, files::ISS.as_bytes(), 0o644)?;
    std::fs::create_dir_all(out).map_err(at(out))?;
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
pub(crate) fn macos(bin: &Path, modules: &Path, transports: Option<&Path>, board: Option<&Path>, version: &str, out: &Path) -> Result {
    std::fs::create_dir_all(out).map_err(at(out))?;
    let app = fresh(&out.join("333 Standard.app"))?;
    let (programs, resources) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
    for p in ["333-standard", "333-nano"] {
        install(&bin.join(p), &programs.join(p), 0o755)?;
    }
    board_images(board, &resources.join("esp32"))?;
    for m in starting(modules, "333-")? {
        if let Some(name) = m.file_name() {
            install(&m, &resources.join("modules").join(name), 0o644)?;
        }
    }
    if let Some(t) = transports {
        for p in ["lyrebird", "snowflake-client"] {
            install(&t.join(p), &resources.join(p), 0o755)?;
        }
        for l in starting(t, "LICENSE.")? {
            if let Some(name) = l.file_name() {
                install(&l, &resources.join(name), 0o644)?;
            }
        }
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
    run(Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(&app))
}
