//! What the user calls their computers ("Laptop in the living room"), and the node file
//! that waits to be used on one. The network does not say which computer a node runs on,
//! so the user does: each node seen elsewhere can be given the name of its computer, and
//! those with one name stand together. Kept in this home only, told to nobody.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file in the home.
pub const FILE: &str = "computers";

/// The most letters of a computer's name.
pub const LONGEST: usize = 40;

/// What is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Computers {
    /// This computer's name, when the user gave it one.
    pub here: Option<String>,
    /// The computer of a node, by the node's name.
    pub of: BTreeMap<String, String>,
    /// The node file made for another computer, until it is deleted or done with.
    pub file: Option<PathBuf>,
    /// The nodes there were elsewhere when that file was made: another one is the new one.
    pub before: Vec<String>,
}

/// A name as it is kept: one line, no longer than [`LONGEST`].
fn plain(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST).collect::<String>().trim_end().to_string()
}

impl Computers {
    /// Reads that of `home`; empty where there is none.
    #[must_use]
    pub fn read(home: &Path) -> Self {
        let mut c = Self::default();
        for line in std::fs::read_to_string(home.join(FILE)).unwrap_or_default().lines() {
            match line.split_once(' ') {
                Some(("here", name)) => c.here = Some(name.into()),
                Some(("file", path)) => c.file = Some(path.into()),
                Some(("before", id)) => c.before.push(id.into()),
                Some((id, name)) if id.starts_with("333") => drop(c.of.insert(id.into(), name.into())),
                _ => {}
            }
        }
        c
    }

    /// Writes it into `home`; nothing is kept where nothing is said.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn save(&self, home: &Path) -> std::io::Result<()> {
        let here = self.here.iter().map(|n| format!("here {n}\n"));
        let file = self.file.iter().map(|p| format!("file {}\n", p.display()));
        let before = self.before.iter().map(|id| format!("before {id}\n"));
        let of = self.of.iter().map(|(id, n)| format!("{id} {n}\n"));
        let text: String = here.chain(file).chain(before).chain(of).collect();
        let path = home.join(FILE);
        if text.is_empty() {
            return if path.exists() { std::fs::remove_file(path) } else { Ok(()) };
        }
        let next = path.with_extension("new");
        std::fs::write(&next, text)?;
        std::fs::rename(next, path)
    }

    /// Calls this computer `name`; an empty one takes the name away.
    pub fn call_here(&mut self, name: &str) {
        self.here = Some(plain(name)).filter(|n| !n.is_empty());
    }

    /// Calls the computer of each node of `ids` `name`; an empty one takes the name away.
    pub fn call(&mut self, ids: &[String], name: &str) {
        let name = plain(name);
        for id in ids {
            if name.is_empty() {
                self.of.remove(id);
            } else {
                self.of.insert(id.clone(), name.clone());
            }
        }
    }

    /// The names given so far, each once.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.of.values().cloned().collect();
        names.sort();
        names.dedup();
        names
    }

    /// The nodes `ids` by computer: first those with a name, in its order, then the rest
    /// under none.
    #[must_use]
    pub fn sorted(&self, ids: &[String]) -> Vec<(Option<String>, Vec<String>)> {
        let mut out: Vec<(Option<String>, Vec<String>)> = Vec::new();
        let mut by: Vec<(Option<&String>, &String)> = ids.iter().map(|id| (self.of.get(id), id)).collect();
        by.sort_by_key(|(name, id)| (name.is_none(), *name, *id));
        for (name, id) in by {
            match out.last_mut().filter(|(n, _)| n.as_ref() == name) {
                Some((_, few)) => few.push(id.clone()),
                None => out.push((name.cloned(), vec![id.clone()])),
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_keeps_its_name() {
        let home = std::env::temp_dir().join(format!("n333-computers-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let ids = ["333a", "333b", "333c", "333d"].map(String::from);
        let mut c = Computers::default();
        c.call_here("  Desk\n here ");
        c.call(&ids[..1], "거실 노트북");
        c.call(&ids[2..3], "거실 노트북");
        c.file = Some("/home/a b/x.333node".into());
        c.before = vec!["333a".into()];
        c.save(&home).unwrap();
        let read = Computers::read(&home);
        assert_eq!((read.here.as_deref(), &read), (Some("Desk here"), &c));
        assert_eq!(read.names(), ["거실 노트북"]);
        let of =
            |n: &str, i: &[usize]| (Some(n).filter(|n| !n.is_empty()).map(String::from), i.iter().filter_map(|i| ids.get(*i).cloned()).collect::<Vec<_>>());
        assert_eq!(read.sorted(&ids), [of("거실 노트북", &[0, 2]), of("", &[1, 3])]);
        // Nothing said leaves nothing behind.
        Computers::default().save(&home).unwrap();
        assert!(!home.join(FILE).exists());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
