//! The places a person means when they hand a folder over: the drives plugged
//! in, then their own folders.

use std::path::{Path, PathBuf};

/// A place to put a copy, or to find one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    /// `drive`, `downloads`, `desktop`, `documents` or `home`.
    pub(crate) kind: &'static str,
    pub(crate) path: PathBuf,
}

/// The free bytes at `path`, when the system says.
pub(crate) fn free(path: &Path) -> Option<u64> {
    fs4::available_space(path).ok()
}

/// The mount points in `mounts` (`/proc/self/mounts`) where a desktop puts the
/// drives a person plugs in.
#[cfg(any(target_os = "linux", test))]
fn mounted(mounts: &str) -> Vec<PathBuf> {
    // The file writes a space, a tab, a newline and a backslash in octal.
    let plain = |s: &str| s.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\");
    mounts
        .lines()
        .filter_map(|l| l.split(' ').nth(1))
        .map(|p| PathBuf::from(plain(p)))
        .filter(|p| ["/run/media", "/media", "/mnt"].iter().any(|d| p.starts_with(d) && p != Path::new(d)))
        .collect()
}

#[cfg(target_os = "linux")]
fn drives() -> Vec<PathBuf> {
    mounted(&std::fs::read_to_string("/proc/self/mounts").unwrap_or_default())
}

#[cfg(target_os = "macos")]
fn drives() -> Vec<PathBuf> {
    // The start-up disk is in the folder too, as a link to `/`.
    std::fs::read_dir("/Volumes")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| !std::fs::metadata(p).is_ok_and(|m| m.permissions().readonly()))
        .collect()
}

#[cfg(windows)]
fn drives() -> Vec<PathBuf> {
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_ascii_uppercase();
    ('A'..='Z').map(|l| format!("{l}:")).filter(|d| *d != system).map(|d| PathBuf::from(format!("{d}\\"))).filter(|p| p.is_dir()).collect()
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn drives() -> Vec<PathBuf> {
    Vec::new()
}

/// The folder a Linux desktop keeps for `key` (`XDG_DOWNLOAD_DIR`), in the
/// words of its `user-dirs.dirs`: its name follows the person's language.
fn named(dirs: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let value = dirs.lines().find_map(|l| l.trim().strip_prefix(key)?.trim().strip_prefix('='))?.trim().trim_matches('"');
    Some(match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    })
}

/// Every place, the drives first.
pub(crate) fn all() -> Vec<Place> {
    let mut out: Vec<Place> = drives().into_iter().map(|path| Place { kind: "drive", path }).collect();
    let Some(home) = n333_modkit::os::user_home() else { return out };
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    for (kind, key, plain) in
        [("desktop", "XDG_DESKTOP_DIR", "Desktop"), ("downloads", "XDG_DOWNLOAD_DIR", "Downloads"), ("documents", "XDG_DOCUMENTS_DIR", "Documents")]
    {
        let path = named(&dirs, key, &home).unwrap_or_else(|| home.join(plain));
        // A folder the desktop does not keep is written there as the home itself.
        if path != home && path.is_dir() {
            out.push(Place { kind, path });
        }
    }
    if home.is_dir() {
        out.push(Place { kind: "home", path: home });
    }
    out
}

/// What in the place `p` may be a copy: the folders and zip files whose names
/// start with `333-`, newest name first, and the place itself.
pub(crate) fn candidates(p: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("333-") && (n.ends_with(".zip") || e.path().is_dir())
        })
        .map(|e| e.path())
        .collect();
    out.sort();
    out.reverse();
    if p.join(n333_modkit::copy::TEXT_NAME).is_file() {
        out.push(p.to_path_buf());
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn plugged_in_drives_are_read_from_the_mounts() {
        let m = "/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /run/media/u/MY\\040USB vfat rw 0 0\ntmpfs /run/user/1000 tmpfs rw 0 0\n/dev/sdc1 /media/u/K vfat rw 0 0\n";
        assert_eq!(mounted(m), [PathBuf::from("/run/media/u/MY USB"), PathBuf::from("/media/u/K")]);
    }

    #[test]
    fn a_desktop_folder_has_the_name_its_language_gives_it() {
        let d = "# c\nXDG_DOWNLOAD_DIR=\"$HOME/다운로드\"\nXDG_DESKTOP_DIR=\"/data/desk\"\n";
        let home = Path::new("/home/u");
        assert_eq!(named(d, "XDG_DOWNLOAD_DIR", home), Some(PathBuf::from("/home/u/다운로드")));
        assert_eq!(named(d, "XDG_DESKTOP_DIR", home), Some(PathBuf::from("/data/desk")));
        assert_eq!(named(d, "XDG_DOCUMENTS_DIR", home), None);
    }
}
