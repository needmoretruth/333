//! A file someone sent, put on this computer under a name that is safe here.

use std::path::{Path, PathBuf};

/// The longest name a saved file keeps, before its ending.
const LONG: usize = 80;

/// The names Windows keeps for devices.
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];

/// `name` as the name of a file on any system: no folder, nothing hidden, not a
/// device's, not too long; its ending kept.
pub(super) fn safe(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let kept: String = last.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let kept = kept.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let (stem, end) = kept.rsplit_once('.').filter(|(s, e)| !s.is_empty() && e.chars().count() <= 12).unwrap_or((kept, ""));
    let mut stem: String = stem.chars().take(LONG).collect();
    let low = stem.to_lowercase();
    if DEVICES.iter().any(|d| low.strip_prefix(d).is_some_and(|r| r.is_empty() || r.len() == 1 && r.bytes().all(|b| b.is_ascii_digit()))) {
        stem.push('_');
    }
    match (stem.is_empty(), end) {
        (true, _) => "file".into(),
        (false, "") => stem,
        (false, end) => format!("{stem}.{end}"),
    }
}

/// Where a file called `name` goes in `folder`: beside one that is there already.
pub(in crate::screen) fn free(folder: &Path, name: &str) -> PathBuf {
    let name = safe(name);
    let (stem, end) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(s, e)| (s, format!(".{e}")));
    let numbered = (2..1000).map(|i| format!("{stem} ({i}){end}"));
    std::iter::once(name.clone()).chain(numbered).map(|n| folder.join(n)).find(|p| std::fs::symlink_metadata(p).is_err()).unwrap_or_else(|| folder.join(&name))
}

/// The folder files are put in.
pub(in crate::screen) fn folder() -> Option<PathBuf> {
    n333_modkit::os::user_folder("XDG_DOWNLOAD_DIR", "Downloads").or_else(n333_modkit::os::user_home)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_someone_chose_stays_in_its_folder() {
        for (given, kept) in [
            ("photo.png", "photo.png"),
            ("../../.bashrc", "bashrc"),
            ("C:\\Windows\\a?.exe", "a_.exe"),
            ("CON.txt", "CON_.txt"),
            ("com1", "com1_"),
            ("company.txt", "company.txt"),
            ("..", "file"),
            ("", "file"),
            ("사진 1.jpeg", "사진 1.jpeg"),
        ] {
            assert_eq!(safe(given), kept, "{given}");
        }
        assert!(safe(&format!("{}.png", "a".repeat(300))).len() < 90);
    }
}
