//! `n333-pack`: builds what 333 Standard ships. The signed official modules, the
//! Tor bridge programs from source, the packages of every system, and the fonts
//! the window carries. Each step is a command of its own, so a build that stops
//! goes on from the step that failed. The packaging formats are the files in
//! `packaging/` (the .spec, PKGBUILD, .iss, .desktop, Info.plist, udev rule),
//! read by each format's own builder: dpkg-deb, rpmbuild, makepkg, Inno Setup's
//! compiler, and Apple's tools on a Mac.

#![forbid(unsafe_code)]

mod app;
mod fonts;
mod linux;
mod other;
mod util;
mod whole;

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: n333-pack COMMAND ARGUMENTS
  modules BIN TARGET VERSION SEED SIGN OUT
      the official modules from the folder BIN, for TARGET (x86_64-linux,
      x86_64-windows, aarch64-macos), with a manifest signed by the program SIGN
      (n333-sign) with the source key's seed SEED
  modules RELEASE TARGET VERSION OUT
      the same from the folder RELEASE of a signed release (its program files,
      both manifests and their signatures), for a release build: no seed
  transports GOOS GOARCH OUT
      lyrebird and snowflake-client from source at pinned release tags (git, go)
  tree BIN MODULES TRANSPORTS BOARD PLUGINS OUT
      the files every Linux package installs (TRANSPORTS: a folder, or - for
      none; BOARD: the folder of the board firmware images zero-*.bin, or -;
      PLUGINS: the folder of the signed plugins and 333-plugins.txt, or -)
  deb TREE VERSION FILE        the Ubuntu and Debian package (dpkg-deb)
  rpm TREE VERSION OUT         the Fedora package (rpmbuild)
  arch TREE VERSION OUT        the Arch package (makepkg, on Arch)
  windows BIN MODULES TRANSPORTS BOARD PLUGINS VERSION OUT ISCC...
      the Windows installer; ISCC is the compiler's command (iscc, or wine ISCC.exe)
  macos BIN MODULES TRANSPORTS BOARD PLUGINS VERSION OUT
      the macOS app (sips, iconutil and codesign, on a Mac)
  app DIR TARGET VERSION OUT
      the list of the app's files as people have them installed (a tree's folder,
      or the macOS app), for n333-sign app, as OUT/333-app-TARGET.txt; the
      Windows installer's is made with it
  copy RELEASE REPO REV VERSION OUT
      the whole of 333 as one folder to hand on: every file attached to the
      release in the folder RELEASE, the source and writings of the checkout REPO
      at REV, and the list n333-sign copy signs
  fonts WHOLE OUT
      the window's fonts, the NMT ecosystem's, cut from the whole ones in the
      folder WHOLE: IBM Plex Sans and its KR, JP, SC and TC in three weights,
      and IBM Plex Mono
  cut-font FONT LETTERS OUT
      a font for the folder of a look (spec/look.md): the letters of FONT the window
      shows, LETTERS being latin or hangul, as OUT";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let p = Path::new;
    let some = |t: &str| (t != "-").then(|| Path::new(t).to_path_buf());
    let carried = |bin: &str, modules: &str, transports: &str, board: &str, plugins: &str| other::Carried {
        bin: bin.into(),
        modules: modules.into(),
        transports: some(transports),
        board: some(board),
        plugins: some(plugins),
    };
    let done = match a.as_slice() {
        ["modules", bin, target, version, seed, sign, out] => other::modules(p(bin), target, version, p(seed), p(sign), p(out)),
        ["modules", release, target, version, out] => other::signed_modules(p(release), target, version, p(out)),
        ["transports", goos, goarch, out] => other::transports(goos, goarch, p(out)),
        ["tree", bin, modules, transports, board, plugins, out] => linux::tree(&carried(bin, modules, transports, board, plugins), p(out)),
        ["deb", tree, version, file] => linux::deb(p(tree), version, p(file)),
        ["rpm", tree, version, out] => linux::rpm(p(tree), version, p(out)),
        ["arch", tree, version, out] => linux::arch(p(tree), version, p(out)),
        ["windows", bin, modules, transports, board, plugins, version, out, iscc @ ..] if !iscc.is_empty() => {
            other::windows(&carried(bin, modules, transports, board, plugins), version, p(out), iscc)
        }
        ["macos", bin, modules, transports, board, plugins, version, out] => other::macos(&carried(bin, modules, transports, board, plugins), version, p(out)),
        ["app", dir, target, version, out] => app::list(p(dir), target, version, p(out)),
        ["copy", release, repo, rev, version, out] => {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            whole::whole(p(release), p(repo), rev, version, now, p(out))
        }
        ["cut-font", font, letters @ ("latin" | "hangul"), out] => fonts::cut_one(p(font), letters == &"latin", p(out)),
        ["fonts", whole, out] => fonts::make(p(whole), p(out)),
        _ => Err(USAGE.to_string()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("n333-pack: {e}");
            ExitCode::FAILURE
        }
    }
}
