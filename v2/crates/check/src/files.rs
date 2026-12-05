//! Source files: size and `no_std`.
//!
//! A file holds one responsibility. Past 400 lines (counted up to its tests) it is
//! worth a second look for a second responsibility, so such a file is named as a
//! note; the length alone is not a broken rule, because a file that still does one
//! thing reads better whole than cut at a number. Pure crates declare `#![no_std]` so that the
//! protocol cannot reach the operating system by accident. (`unsafe` is forbidden
//! by the workspace lints, which `layers` checks every crate takes.)

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::layers::PURE;

/// The length, in lines before `#[cfg(test)]`, past which a file is named for a look.
const MAX_LINES: usize = 400;

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            rust_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

/// Lines before the tests begin: the first `#[cfg(test)]`, or `#[cfg(all(test, …))]`
/// for tests that run on some systems only.
fn counted_lines(text: &str) -> usize {
    text.lines().take_while(|l| l.trim() != "#[cfg(test)]" && !l.trim_start().starts_with("#[cfg(all(test,")).count()
}

/// Every broken file rule. Files past [`MAX_LINES`] are printed as notes.
pub(crate) fn check(root: &Path) -> io::Result<Vec<String>> {
    let mut problems = Vec::new();
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files)?;
    for path in &files {
        let text = fs::read_to_string(path)?;
        let shown = path.display();
        let n = counted_lines(&text);
        if n > MAX_LINES {
            println!("note: {shown}: {n} lines before its tests (past {MAX_LINES}: does it hold more than one thing?)");
        }
    }
    for c in PURE {
        let lib = root.join("crates").join(c).join("src/lib.rs");
        if !fs::read_to_string(&lib)?.contains("#![no_std]") {
            problems.push(format!("{}: a pure crate without #![no_std]", lib.display()));
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_up_to_the_tests() {
        assert_eq!(counted_lines("a\nb\n#[cfg(test)]\nmod tests {}\n"), 2);
        assert_eq!(counted_lines("a\n#[cfg(all(test, unix))]\nmod tests {}\n"), 1);
    }
}
