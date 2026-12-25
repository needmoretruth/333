//! What the window does with the name of a home that has one: one more node of it
//! on this computer, or several at once (`333-nano node add`), one fewer (`node remove`), a file that
//! makes one on another computer (`node copy`), and going on under a new name
//! (`move`). Either of the two that make a name may look for one with more 3s,
//! which takes long: that search runs only while the window is open and is begun
//! again when it opens next, as the first run's is ([`crate::entry::SEARCH`]).

use crate::jobs::{Job, Secret, Step};
use std::path::Path;

/// The job kind of making one more node here.
pub const ADD: &str = "node-add";
/// The job kind of stopping one.
pub const REMOVE: &str = "node-remove";
/// The job kind of the file for another computer.
pub const COPY: &str = "node-copy";
/// The job kind of going on under a new name.
pub const MOVE: &str = "name-move";

/// The file in the home that keeps what a search is for while it runs.
pub const SEARCH: &str = "standard-searching";

/// The folder of the home where the nano keeps the file of a node that was removed.
pub const REMOVED: &str = "removed-nodes";

/// How far the nano is with the nodes it makes (`want N`, `made N`), and the file that has
/// it stop there (spec/stable.md 4.2).
const ADDING: &str = "adding";
const STOP: &str = "adding.stop";

/// The most nodes one order makes (the nano's own bound).
pub const MOST_NODES: u32 = 100;

/// The most 3s the window offers. A name comes from a 64-bit number, so trying
/// every one there is finds one name with sixteen on average, and none with more.
pub const MOST: u8 = 16;

/// What a new name is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// One more node here.
    Add,
    /// This name goes on under it.
    Move,
}

/// A new name asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    /// What it is for.
    pub what: What,
    /// How many 3s it is to start with; three take no search.
    pub threes: u8,
    /// How many nodes; one where the name moves.
    pub nodes: u32,
    /// The backup the user typed, which a move needs where this computer has none.
    pub backup: Option<Secret>,
}

impl Ask {
    /// The kind of its job.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self.what {
            What::Add => ADD,
            What::Move => MOVE,
        }
    }

    /// Whether it takes a search.
    #[must_use]
    pub const fn searches(&self) -> bool {
        self.threes > n333_wire::MARK_STEP
    }

    /// The job that does it.
    #[must_use]
    pub fn job(&self) -> Job {
        let mut words: Vec<String> = Vec::new();
        if self.searches() {
            words.extend(["--threes".to_string(), self.threes.to_string()]);
        }
        words.extend(match self.what {
            What::Add if self.nodes > 1 => vec!["node".to_string(), "add".to_string(), self.nodes.to_string()],
            What::Add => vec!["node".to_string(), "add".to_string()],
            What::Move => vec!["move".to_string()],
        });
        let held = self.searches();
        let env = if held { vec![("N333_WINDOW_INPUT".to_string(), "1".to_string())] } else { Vec::new() };
        Job { kind: self.kind().into(), steps: vec![Step::Nano(words)], after: Vec::new(), env, input: self.backup.clone(), held }
    }

    /// What [`SEARCH`] keeps of it in a home of the names `own`; `None` when it
    /// takes no search, or needs a backup only the user has.
    #[must_use]
    pub fn kept(&self, own: &[String]) -> Option<String> {
        if !self.searches() || self.backup.is_some() {
            return None;
        }
        let nodes = if self.nodes > 1 { format!("nodes {}\n", self.nodes) } else { String::new() };
        Some(format!("{} {}\nthrees {}\n{}\n{nodes}", self.kind(), own.len(), self.threes, own.first()?))
    }

    /// The search [`SEARCH`] kept, while the home still has the names it had: with
    /// one more, or the first another, what it was for is done.
    #[must_use]
    pub fn from_kept(text: &str, own: &[String]) -> Option<Self> {
        let what = |line: &str| {
            let (kind, _) = line.split_once(' ')?;
            [What::Add, What::Move].into_iter().find(|w| Self { what: *w, threes: 0, nodes: 1, backup: None }.kind() == kind)
        };
        let nodes = text.lines().nth(3).map_or(Some(1), |l| l.strip_prefix("nodes ")?.parse().ok())?;
        let threes = text.lines().nth(1)?.strip_prefix("threes ")?.parse().ok()?;
        let ask = Self { what: what(text.lines().next()?)?, threes, nodes, backup: None };
        (ask.threes <= MOST && ask.nodes <= MOST_NODES && ask.kept(own).as_deref() == Some(text)).then_some(ask)
    }
}

/// How many of the nodes asked for are made, of how many, while the nano makes them.
#[must_use]
pub fn made(home: &Path) -> Option<(u32, u32)> {
    let text = std::fs::read_to_string(home.join(ADDING)).ok()?;
    let n = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')?.trim().parse().ok());
    Some((n("made")?, n("want")?))
}

/// Has the nano stop with the nodes it made so far: one that is being made is finished,
/// one whose name is still looked for is not.
pub fn stop(home: &Path) {
    let _ = std::fs::write(home.join(STOP), "");
    if home.join("naming").exists() {
        let _ = std::fs::write(home.join("naming.stop"), "quit");
    }
}

/// Whether it was told to.
#[must_use]
pub fn stopping(home: &Path) -> bool {
    home.join(STOP).exists()
}

/// The job that stops running the node `name` here.
#[must_use]
pub fn remove(name: &str) -> Job {
    words(REMOVE, &["node", "remove", name])
}

/// The job that writes the file for another computer.
#[must_use]
pub fn copy(file: &str) -> Job {
    words(COPY, &["node", "copy", file])
}

fn words(kind: &str, words: &[&str]) -> Job {
    let step = Step::Nano(words.iter().map(|w| (*w).to_string()).collect());
    Job { kind: kind.into(), steps: vec![step], after: Vec::new(), env: Vec::new(), input: None, held: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_goes_on_only_in_the_home_it_was_for() {
        let own = |n: &[&str]| n.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
        for (what, nodes) in [(What::Add, 1), (What::Add, 5), (What::Move, 1)] {
            let ask = Ask { what, threes: 9, nodes, backup: None };
            let kept = ask.kept(&own(&["333aa", "333bb"])).unwrap_or_default();
            assert_eq!(Ask::from_kept(&kept, &own(&["333aa", "333bb"])), Some(ask.clone()));
            assert_eq!(Ask::from_kept(&kept, &own(&["333aa", "333bb", "333cc"])), None, "the node was made");
            assert_eq!(Ask::from_kept(&kept, &own(&["333dd", "333bb"])), None, "the name moved");
            assert_eq!(Ask::from_kept(&kept[..kept.len() - 1], &own(&["333aa", "333bb"])), None, "cut short");
            assert_eq!(Ask { threes: 3, ..ask.clone() }.kept(&own(&["333aa"])), None, "no search");
            assert_eq!(Ask { backup: Some(Secret("333backup1 aaaa".into())), ..ask }.kept(&own(&["333aa"])), None, "a backup is never kept");
        }
    }

    #[test]
    fn a_search_is_held_by_the_window_and_types_the_backup() {
        let backup = Secret("333backup1 aaaa".into());
        let job = Ask { what: What::Move, threes: 6, nodes: 1, backup: Some(backup.clone()) }.job();
        assert_eq!(job.steps, [Step::Nano(["--threes", "6", "move"].map(String::from).to_vec())]);
        assert_eq!((job.held, job.env.len(), job.input), (true, 1, Some(backup)));
        let five = Ask { what: What::Add, threes: 3, nodes: 5, backup: None }.job();
        assert_eq!(five.steps, [Step::Nano(["node", "add", "5"].map(String::from).to_vec())]);
        let plain = Ask { what: What::Add, threes: 3, nodes: 1, backup: None }.job();
        assert_eq!((plain.steps, plain.held), (vec![Step::Nano(["node", "add"].map(String::from).to_vec())], false));
    }
}
