//! The Linux packages. One folder of files (`tree`) is what deb, rpm and Arch
//! each package, so the three cannot differ:
//!
//! - `usr/bin/333-standard`, `333-nano`: the window and the node, side by side
//!   (the window drives the nano beside it);
//! - `usr/lib/333/modules/`: the signed official modules, the ESP32 board
//!   module among them (`333-nano esp32 ...` once the window installed it);
//! - `usr/lib/333/esp32/`: the board firmware images that module writes;
//! - `usr/lib/333/plugins/`: the signed plugins 333 made, which the window puts into a
//!   home switched off;
//! - `usr/lib/333/lyrebird`, `snowflake-client`: the Tor bridge programs;
//! - `usr/lib/333/install.sh`: puts the app among a person's apps where it was
//!   handed over as files, with no package (`n333_modkit::app`);
//! - `usr/lib/333/333-install`, `update` and `remove`, with their polkit actions:
//!   bring an installed app to a newer version, or take it away, from its own window
//!   (`n333-install`). Each package says its kind for it in `usr/lib/333/package`;
//! - `usr/lib/333/333-plugin`: opens plugins and runs what they bring, apart from
//!   the window;
//! - `usr/lib/udev/rules.d/70-333-boards.rules`: lets the person at the
//!   computer reach a board;
//! - `usr/share/applications/`, `icons/`: the desktop menu entry and its icon.

use crate::util::{Result, absolute, at, copy_tree, dirs_mode, files, fresh, install, put, run, starting, work};
use std::path::Path;
use std::process::Command;

/// The Debian and Ubuntu package's description.
const ABOUT: &str = "333 Standard, a 333 node with its window
 Runs a 333 node and its official modules (update, archive, meet, Tor, ESP32
 boards), shows whether it is in touch, and starts it again after every restart.";

/// Run by dpkg: what 333-install keeps goes with the package; a node's home stays.
const POSTRM: &str = "#!/bin/sh\nset -e\nif [ \"$1\" = remove ] || [ \"$1\" = purge ]; then\n  rm -rf /var/lib/333-standard\n  rm -f /etc/polkit-1/rules.d/49-333-standard-*.rules /etc/polkit-1/localauthority/50-local.d/49-333-standard-*.pkla\nfi\n";

/// Run by dpkg before the files go: its nodes stop, and no longer start with the computer.
const PRERM: &str = "#!/bin/sh\nset -e\nif [ \"$1\" = remove ]; then\n  /usr/lib/333/333-install leave >/dev/null 2>&1 || :\nfi\n";

/// Lays out the files every Linux package installs under `out/usr`.
///
/// # Errors
/// When a program, module or bridge program is missing.
pub(crate) fn tree(of: &crate::other::Carried, out: &Path) -> Result {
    let bin = &of.bin;
    let out = fresh(out)?;
    let usr = out.join("usr");
    for p in ["333-standard", "333-nano"] {
        install(&bin.join(p), &usr.join("bin").join(p), 0o755)?;
    }
    for p in [n333_modkit::update::PROGRAM, n333_modkit::update::PLUGIN] {
        install(&bin.join(p), &usr.join("lib/333").join(p), 0o755)?;
    }
    put(&usr.join("lib/333/update"), files::UPDATE_SH.as_bytes(), 0o755)?;
    put(&usr.join("lib/333/remove"), files::REMOVE_SH.as_bytes(), 0o755)?;
    put(&usr.join("share/polkit-1/actions/dev.the333.standard.policy"), files::POLICY.as_bytes(), 0o644)?;
    crate::other::board_images(of.board.as_deref(), &usr.join("lib/333/esp32"))?;
    crate::other::plugins(of.plugins.as_deref(), &usr.join("lib/333/plugins"))?;
    put(&usr.join("lib/udev/rules.d/70-333-boards.rules"), files::BOARD_RULES.as_bytes(), 0o644)?;
    // Run as `sh install.sh`: rpmbuild rewrites the first line of a program.
    put(&usr.join("lib/333/install.sh"), files::INSTALL_SH.as_bytes(), 0o644)?;
    for m in starting(&of.modules, "333-")? {
        if let Some(name) = m.file_name() {
            install(&m, &usr.join("lib/333/modules").join(name), 0o644)?;
        }
    }
    let doc = usr.join("share/doc/333-standard");
    if let Some(t) = &of.transports {
        for p in ["lyrebird", "snowflake-client"] {
            install(&t.join(p), &usr.join("lib/333").join(p), 0o755)?;
        }
        for l in starting(t, "LICENSE.")?.into_iter().chain(starting(t, "NOTICES.")?) {
            if let Some(name) = l.file_name() {
                install(&l, &doc.join(name), 0o644)?;
            }
        }
    }
    put(&usr.join("share/applications/333-standard.desktop"), files::DESKTOP.as_bytes(), 0o644)?;
    for (size, png) in files::ICONS {
        put(&usr.join(format!("share/icons/hicolor/{size}x{size}/apps/333-standard.png")), png, 0o644)?;
    }
    put(&doc.join("copyright"), files::LICENSE.as_bytes(), 0o644)?;
    put(&doc.join("THIRD-PARTY.md"), files::THIRD_PARTY.as_bytes(), 0o644)?;
    dirs_mode(&out, 0o755)
}

/// The newest C library version the programs ask for, read from their symbol
/// versions, so the package's dependency cannot drift from them.
fn glibc(programs: &[&Path]) -> Result<String> {
    let mut newest = (0, 0);
    for p in programs {
        let bytes = std::fs::read(p).map_err(at(p))?;
        for w in bytes.windows(8).enumerate().filter(|(_, w)| *w == b"GLIBC_2.") {
            let digits: String = bytes.iter().skip(w.0 + 8).take_while(|b| b.is_ascii_digit()).map(|b| char::from(*b)).collect();
            newest = newest.max((2, digits.parse().unwrap_or(0)));
        }
    }
    Ok(format!("{}.{}", newest.0, newest.1))
}

/// Bytes of the files under `dir`.
fn size(dir: &Path) -> u64 {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()
}

/// The Ubuntu and Debian package. Depends on the C library the programs ask
/// for and on the libraries the window opens while running, which no linker
/// records (`deb-loaded.txt`).
///
/// # Errors
/// When the tree is incomplete or dpkg-deb fails.
pub(crate) fn deb(tree: &Path, version: &str, file: &Path) -> Result {
    let w = work("deb")?;
    let package = w.join("package");
    copy_tree(tree, &package)?;
    put(&package.join("usr/lib/333").join(n333_modkit::update::PACKAGE), b"deb\n", 0o644)?;
    put(&package.join("DEBIAN/prerm"), PRERM.as_bytes(), 0o755)?;
    put(&package.join("DEBIAN/postrm"), POSTRM.as_bytes(), 0o755)?;
    let usr_bin = package.join("usr/bin");
    let glibc = glibc(&[&usr_bin.join("333-standard"), &usr_bin.join("333-nano")])?;
    let loaded: Vec<&str> = files::DEB_LOADED.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let control = format!(
        "Package: 333-standard\nVersion: {version}\nArchitecture: amd64\nMaintainer: 333 <333@needmoretruth.com>\nInstalled-Size: {}\nDepends: libc6 (>= {glibc}), libgcc-s1, {}\nRecommends: pkexec | policykit-1\nSection: net\nPriority: optional\nHomepage: https://github.com/needmoretruth/333\nDescription: {ABOUT}\n",
        size(&package.join("usr")).div_ceil(1024),
        loaded.join(", ")
    );
    put(&package.join("DEBIAN/control"), control.as_bytes(), 0o644)?;
    dirs_mode(&package, 0o755)?;
    let file = absolute(file)?;
    let built = run(Command::new("dpkg-deb").args(["--root-owner-group", "-Zxz", "--build"]).arg(&package).arg(&file));
    let _ = std::fs::remove_dir_all(&w);
    built
}

/// The Fedora package, by rpmbuild from `333-standard.spec`.
///
/// # Errors
/// When rpmbuild fails.
pub(crate) fn rpm(tree: &Path, version: &str, out: &Path) -> Result {
    let w = work("rpm")?;
    let spec = w.join("333-standard.spec");
    put(&spec, files::SPEC.as_bytes(), 0o644)?;
    std::fs::create_dir_all(out).map_err(at(out))?;
    let define = |k: &str, v: &Path| format!("{k} {}", v.display());
    let built = run(Command::new("rpmbuild")
        .args(["-bb", "--quiet"])
        .args([
            "--define",
            &define("_topdir", &w),
            "--define",
            &define("_tree", &absolute(tree)?),
            "--define",
            &format!("_version {version}"),
            "--define",
            &define("_rpmdir", &absolute(out)?),
            "--define",
            "_build_name_fmt %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm",
        ])
        .arg(&spec));
    let _ = std::fs::remove_dir_all(&w);
    built
}

/// The Arch package, by makepkg from `PKGBUILD` (run as a user, on Arch). The
/// window's libraries are not needed to package built files (`--nodeps`); pacman
/// installs them with the package.
///
/// # Errors
/// When makepkg fails.
pub(crate) fn arch(tree: &Path, version: &str, out: &Path) -> Result {
    let w = work("arch")?;
    put(&w.join("PKGBUILD"), files::PKGBUILD.as_bytes(), 0o644)?;
    put(&w.join("333-standard.install"), files::ARCH_INSTALL.as_bytes(), 0o644)?;
    std::fs::create_dir_all(out).map_err(at(out))?;
    let built = run(Command::new("makepkg")
        .args(["-f", "--nodeps"])
        .current_dir(&w)
        .env("N333_TREE", absolute(tree)?)
        .env("N333_VERSION", version)
        .env("PKGDEST", absolute(out)?));
    let _ = std::fs::remove_dir_all(&w);
    built
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_glibc_is_read_from_the_program() {
        let w = work("glibc-test").unwrap_or_default();
        let p = w.join("prog");
        let _ = std::fs::write(&p, b"\0GLIBC_2.34\0GLIBC_2.4\0GLIBC_2.39\0");
        assert_eq!(glibc(&[&p]), Ok("2.39".to_string()));
        let _ = std::fs::remove_dir_all(&w);
    }
}
