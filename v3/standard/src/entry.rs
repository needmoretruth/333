//! How a new home enters the network from the window's first run: directly, or
//! through the Tor module the app carries. Through Tor the module is added
//! before the identity exists (`333-nano --with FILE enter`), so the node's
//! first address record names only its onion address and nothing the node does
//! leaves this machine except through Tor; bridge lines, when the user gave
//! some, are set right after, before the node first starts.

use crate::jobs::{Job, Secret, Step};
use std::path::Path;

/// The job kind of entering, so the first run finds its result.
pub const KIND: &str = "enter";

/// The job kind of restoring an identity from its backup (`333-nano restore`).
pub const RESTORE: &str = "restore";

/// The Tor module the first run can enter through: the one built into the app,
/// which needs no other program on the machine.
pub const TOR: &str = "arti";

/// The file in the home that keeps the first run's choice while its name search
/// runs. The search runs only while the window is open (its input is the
/// window's, `N333_WINDOW_INPUT`): closed, the window leaves this file, and on
/// opening it starts the same search again. A search has no memory (each name
/// tried is as likely as the last), so starting again leaves the time it still
/// takes on average as it was, and no backup waits in the home meanwhile.
pub const SEARCH: &str = "standard-naming";

/// What the user chose on the first run.
///
/// Kept in [`SEARCH`] as lines `threes N`, `tor`, `invite TEXT` and `bridge
/// LINE` while its search runs; never with a backup, which takes no search.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Through Tor (`false`: directly, the default).
    pub tor: bool,
    /// The invitation to join by, if the user pasted one; otherwise the node
    /// enters through the genesis the program carries.
    pub invite: Option<String>,
    /// Bridge lines for the Tor module (where Tor is blocked).
    pub bridges: Vec<String>,
    /// The backup the user typed to run an identity whose node folder was
    /// lost again (`333-nano restore`), instead of making a new one.
    pub backup: Option<Secret>,
    /// How many 3s the name's hash is to start with: more than three takes a
    /// search (`--threes N`, spec/stable.md 4.4); 0 or 3 takes none.
    pub threes: u8,
}

/// The job that makes the identity: `enter`, or `join INVITE` (`restore` or
/// `restore INVITE` with a backup, which goes to the nano's input), through Tor with
/// the carried module file `tor_file` added first. `None` when Tor was chosen
/// and the app carries no Tor module: fetching one by name would go out
/// directly, which is what the choice of Tor rules out.
#[must_use]
pub fn job(e: &Entry, tor_file: Option<&Path>) -> Option<Job> {
    let mut words: Vec<String> = Vec::new();
    if e.tor {
        words.extend(["--with".to_string(), tor_file?.display().to_string()]);
    }
    let restore = e.backup.is_some();
    if e.threes > 3 && !restore {
        words.extend(["--threes".to_string(), e.threes.to_string()]);
    }
    match &e.invite {
        Some(i) => words.extend([if restore { "restore" } else { "join" }.to_string(), i.trim().to_string()]),
        None => words.push(if restore { "restore" } else { "enter" }.into()),
    }
    // After whatever happened: the backup is in what `enter` said, and a module
    // that is not there refuses the setting without harm.
    let after = if e.tor && !e.bridges.is_empty() {
        let mut set: Vec<String> = ["module", "set", TOR, "bridge"].map(String::from).to_vec();
        set.extend(e.bridges.iter().cloned());
        vec![Step::Nano(set)]
    } else {
        Vec::new()
    };
    let kind = if restore { RESTORE } else { KIND };
    let held = e.searches();
    let env = if held { vec![("N333_WINDOW_INPUT".to_string(), "1".to_string())] } else { Vec::new() };
    Some(Job { kind: kind.into(), steps: vec![Step::Nano(words)], after, env, input: e.backup.clone(), held })
}

impl Entry {
    /// Whether making the name takes a search: more than three 3s, and no backup.
    #[must_use]
    pub const fn searches(&self) -> bool {
        self.threes > 3 && self.backup.is_none()
    }

    /// The choice as [`SEARCH`] keeps it; `None` with a backup, kept nowhere.
    #[must_use]
    pub fn kept(&self) -> Option<String> {
        if self.backup.is_some() {
            return None;
        }
        let mut out = format!("threes {}\n", self.threes);
        if self.tor {
            out.push_str("tor\n");
        }
        if let Some(i) = &self.invite {
            out.push_str(&format!("invite {}\n", i.trim()));
        }
        for b in &self.bridges {
            out.push_str(&format!("bridge {}\n", b.trim()));
        }
        Some(out)
    }

    /// The choice [`SEARCH`] kept, if it holds one that searches.
    #[must_use]
    pub fn from_kept(text: &str) -> Option<Self> {
        let mut e = Self::default();
        for line in text.lines() {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            match key {
                "threes" => e.threes = rest.trim().parse().ok()?,
                "tor" => e.tor = true,
                "invite" => e.invite = Some(rest.trim().to_string()).filter(|i| !i.is_empty()),
                "bridge" => e.bridges.push(rest.trim().to_string()),
                _ => {}
            }
        }
        e.searches().then_some(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(j: &Job) -> Vec<Vec<String>> {
        j.steps.iter().chain(&j.after).filter_map(|s| if let Step::Nano(w) = s { Some(w.clone()) } else { None }).collect()
    }

    #[test]
    fn direct_enters_or_joins_with_nothing_added() {
        let enter = job(&Entry::default(), None).map(|j| words(&j));
        assert_eq!(enter, Some(vec![vec!["enter".to_string()]]));
        let join = job(&Entry { invite: Some(" 3331ab@1.2.3.4:3333 ".into()), ..Entry::default() }, Some(Path::new("/m/333-mod-arti")));
        assert_eq!(join.map(|j| words(&j)), Some(vec![vec!["join".to_string(), "3331ab@1.2.3.4:3333".to_string()]]));
    }

    #[test]
    fn tor_adds_the_carried_module_first_and_its_bridges_after() {
        let e = Entry { tor: true, bridges: vec!["obfs4 1.2.3.4:443 AB cert=x".into()], ..Entry::default() };
        let j = job(&e, Some(Path::new("/m/333-mod-arti"))).map(|j| words(&j));
        assert_eq!(
            j,
            Some(vec![
                vec!["--with".to_string(), "/m/333-mod-arti".to_string(), "enter".to_string()],
                ["module", "set", "arti", "bridge", "obfs4 1.2.3.4:443 AB cert=x"].map(String::from).to_vec(),
            ])
        );
    }

    #[test]
    fn a_backup_restores_with_the_backup_as_input_only() {
        let backup = Secret("333backup1 aaaa bbbb".into());
        let e = Entry { backup: Some(backup.clone()), invite: Some("3331ab@1.2.3.4:3333".into()), ..Entry::default() };
        let j = job(&e, None);
        assert_eq!(j.as_ref().map(words), Some(vec![vec!["restore".to_string(), "3331ab@1.2.3.4:3333".to_string()]]));
        assert_eq!(j.as_ref().map(|j| (j.kind.as_str(), j.input.clone())), Some((RESTORE, Some(backup))));
        assert!(!format!("{j:?}").contains("aaaa"), "the backup never shows in what is printed");
        let alone = job(&Entry { backup: Some(Secret("x".into())), ..Entry::default() }, None);
        assert_eq!(alone.map(|j| words(&j)), Some(vec![vec!["restore".to_string()]]));
    }

    #[test]
    fn a_name_with_more_threes_is_asked_for_by_its_count() {
        let j = job(&Entry { threes: 6, ..Entry::default() }, None).map(|j| words(&j));
        assert_eq!(j, Some(vec![["--threes", "6", "enter"].map(String::from).to_vec()]));
        let plain = job(&Entry { threes: 3, ..Entry::default() }, None).map(|j| words(&j));
        assert_eq!(plain, Some(vec![vec!["enter".to_string()]]));
    }

    #[test]
    fn a_search_runs_only_while_the_window_holds_its_input() {
        let search = job(&Entry { threes: 9, ..Entry::default() }, None);
        assert_eq!(search.as_ref().map(|j| (j.held, j.env.clone())), Some((true, vec![("N333_WINDOW_INPUT".to_string(), "1".to_string())])));
        let plain = job(&Entry::default(), None);
        assert_eq!(plain.map(|j| (j.held, j.env.is_empty())), Some((false, true)), "no search, nothing held");
    }

    #[test]
    fn the_choice_of_a_search_is_kept_and_read_back_without_a_backup() {
        let e = Entry { tor: true, invite: Some("3331ab@1.2.3.4:3333".into()), bridges: vec!["obfs4 1.2.3.4:443 AB cert=x".into()], threes: 9, backup: None };
        assert_eq!(e.kept().as_deref().and_then(Entry::from_kept), Some(e.clone()));
        assert_eq!(Entry { backup: Some(Secret("333backup1 aaaa".into())), ..e }.kept(), None, "a backup is never kept");
        assert_eq!(Entry::from_kept("threes 3\n"), None, "three 3s take no search");
        assert_eq!(Entry::from_kept("threes x\n"), None);
    }

    #[test]
    fn tor_without_a_carried_module_makes_no_job() {
        assert_eq!(job(&Entry { tor: true, ..Entry::default() }, None), None);
    }
}
