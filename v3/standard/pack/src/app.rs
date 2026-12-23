//! The list of the files an installed 333 Standard is made of, on each system
//! (`spec/modules.md`, section 7). `n333-sign app` signs the lists of all systems
//! as one; with it a person's 333 tells an app handed over as it was installed
//! from a changed one.

use crate::util::{Result, at, put};
use n333_modkit::app::App;
use n333_modkit::copy::{File, List};
use std::path::Path;

/// Writes the list of the app in `dir` (the folder of a Linux tree, of the
/// Windows installer's files, or one holding the macOS app) to
/// `out/333-app-<target>.txt`.
///
/// # Errors
/// When the app is not whole.
pub(crate) fn list(dir: &Path, target: &str, version: &str, out: &Path) -> Result {
    let app = if target.ends_with("-linux") {
        App::of_tree(&dir.join("usr"))
    } else if target.ends_with("-macos") {
        App::of_folder(&dir.join(n333_modkit::app::MAC_FOLDER), target)
    } else {
        App::of_folder(dir, target)
    };
    let mut files = Vec::new();
    for p in app.pieces(target) {
        let bytes = std::fs::read(&p.from).map_err(at(&p.from))?;
        files.push(File::of(&format!("{target}/{}", p.path), &bytes));
    }
    for need in ["333-standard", "333-nano", "333-manifest-2.txt", "THIRD-PARTY.md"] {
        if !files.iter().any(|f| f.path.rsplit('/').next().unwrap_or_default().trim_end_matches(".exe") == need) {
            return Err(format!("{}: no {need} in the app", dir.display()));
        }
    }
    let issued = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let list = List { version: version.into(), issued, files };
    let text = list.app_text();
    if List::parse_app(&text).as_ref() != Some(&list) {
        return Err("the list of the app does not read back".into());
    }
    put(&out.join(format!("333-app-{target}.txt")), text.as_bytes(), 0o644)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_own_files_are_listed_and_all_of_them_must_be_there() {
        let dir = std::env::temp_dir().join(format!("n333-pack-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let lay = |p: &str| put(&dir.join("tree/usr").join(p), p.as_bytes(), 0o644).unwrap();
        for p in ["bin/333-standard", "bin/333-nano", "lib/333/modules/333-manifest-2.txt", "lib/333/modules/backup.txt"] {
            lay(p);
        }
        assert!(list(&dir.join("tree"), "x86_64-linux", "1.0.0", &dir).is_err(), "the notices are missing");
        lay("share/doc/333-standard/THIRD-PARTY.md");
        list(&dir.join("tree"), "x86_64-linux", "1.0.0", &dir).unwrap();
        let text = std::fs::read_to_string(dir.join("333-app-x86_64-linux.txt")).unwrap();
        let files = List::parse_app(&text).unwrap().files;
        assert_eq!(files.len(), 4, "{text}");
        assert!(files.iter().all(|f| f.path.starts_with("x86_64-linux/")) && !text.contains("backup"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
