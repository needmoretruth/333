//! Files and programs: the few steps every package is made of.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a step says when it cannot go on.
pub(crate) type Result<T = ()> = std::result::Result<T, String>;

/// The format files and pictures the packages are made from, carried in this
/// program so it runs the same from any folder, container or computer.
pub(crate) mod files {
    pub(crate) const DESKTOP: &str = include_str!("../../packaging/333-standard.desktop");
    pub(crate) const UPDATE_SH: &str = include_str!("../../packaging/update.sh");
    pub(crate) const REMOVE_SH: &str = include_str!("../../packaging/remove.sh");
    pub(crate) const POLICY: &str = include_str!("../../packaging/dev.the333.standard.policy");
    pub(crate) const ARCH_INSTALL: &str = include_str!("../../packaging/333-standard.install");
    pub(crate) const INSTALL_SH: &str = include_str!("../../packaging/install.sh");
    pub(crate) const SPEC: &str = include_str!("../../packaging/333-standard.spec");
    pub(crate) const PKGBUILD: &str = include_str!("../../packaging/PKGBUILD");
    pub(crate) const ISS: &str = include_str!("../../packaging/333-standard.iss");
    /// The installer's languages the compiler does not carry (`packaging/languages/README`).
    pub(crate) const ISL: [(&str, &str); 3] = [
        ("ChineseSimplified.isl", include_str!("../../packaging/languages/ChineseSimplified.isl")),
        ("ChineseTraditional.isl", include_str!("../../packaging/languages/ChineseTraditional.isl")),
        ("Esperanto.isl", include_str!("../../packaging/languages/Esperanto.isl")),
    ];
    /// Why the Mac app asks for the local network, per language: `code = words`.
    pub(crate) const MAC_WORDS: &str = include_str!("../../packaging/mac-words.txt");
    pub(crate) const INFO_PLIST: &str = include_str!("../../packaging/Info.plist");
    pub(crate) const BOARD_RULES: &str = include_str!("../../packaging/70-333-boards.rules");
    pub(crate) const DEB_LOADED: &str = include_str!("../../packaging/deb-loaded.txt");
    pub(crate) const LICENSE: &str = include_str!("../../../../LICENSE");
    /// The notices of what the programs carry (`n333-notices`), in every package.
    pub(crate) const THIRD_PARTY: &str = include_str!("../../../THIRD-PARTY.md");
    pub(crate) const ICO: &[u8] = include_bytes!("../../packaging/icons/333-standard.ico");
    pub(crate) const ICONS: [(u32, &[u8]); 4] = [
        (48, include_bytes!("../../packaging/icons/333-standard-48.png")),
        (128, include_bytes!("../../packaging/icons/333-standard-128.png")),
        (256, include_bytes!("../../packaging/icons/333-standard-256.png")),
        (512, include_bytes!("../../packaging/icons/333-standard-512.png")),
    ];
}

/// Runs a program to its end; an error names it when it fails.
pub(crate) fn run(cmd: &mut Command) -> Result {
    let name = cmd.get_program().to_string_lossy().into_owned();
    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{name} failed ({s})")),
        Err(e) => Err(format!("{name}: {e}")),
    }
}

/// Runs a program and returns what it printed.
pub(crate) fn output(cmd: &mut Command) -> Result<String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd.output().map_err(|e| format!("{name}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{name} failed ({}): {}", out.status, String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The error of an I/O step on `path`.
pub(crate) fn at(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// An empty folder at `path`, whatever was there before.
pub(crate) fn fresh(path: &Path) -> Result<PathBuf> {
    if path.exists() {
        std::fs::remove_dir_all(path).map_err(at(path))?;
    }
    std::fs::create_dir_all(path).map_err(at(path))?;
    absolute(path)
}

/// `path` from the root, so a program run in another folder finds it.
pub(crate) fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).map_err(at(path))
}

/// A folder of this run's own for work that is thrown away.
pub(crate) fn work(name: &str) -> Result<PathBuf> {
    fresh(&std::env::temp_dir().join(format!("n333-pack-{name}-{}", std::process::id())))
}

/// Writes `bytes` to `to` with `mode` (on systems with modes), making its folders.
pub(crate) fn put(to: &Path, bytes: &[u8], mode: u32) -> Result {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(at(dir))?;
    }
    std::fs::write(to, bytes).map_err(at(to))?;
    set_mode(to, mode)
}

/// Copies `from` to `to` with `mode`, making the folders.
pub(crate) fn install(from: &Path, to: &Path, mode: u32) -> Result {
    put(to, &std::fs::read(from).map_err(at(from))?, mode)
}

/// Copies every file of the folder `from` into `to`, keeping their modes.
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result {
    std::fs::create_dir_all(to).map_err(at(to))?;
    for e in std::fs::read_dir(from).map_err(at(from))? {
        let e = e.map_err(at(from))?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).map_err(at(&src))?;
        }
    }
    Ok(())
}

/// The files of `dir` whose names start with `prefix`, in name order.
pub(crate) fn starting(dir: &Path, prefix: &str) -> Result<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(at(dir))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix)))
        .collect();
    found.sort();
    Ok(found)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(at(path))
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "the same signature as on systems with modes")]
const fn set_mode(_: &Path, _: u32) -> Result {
    Ok(())
}

/// Sets `mode` on every folder under `root` and the root itself.
pub(crate) fn dirs_mode(root: &Path, mode: u32) -> Result {
    set_mode(root, mode)?;
    for e in std::fs::read_dir(root).map_err(at(root))?.flatten() {
        if e.path().is_dir() {
            dirs_mode(&e.path(), mode)?;
        }
    }
    Ok(())
}
