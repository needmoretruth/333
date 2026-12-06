//! How a new home enters the network from the window's first run: directly, or
//! through the Tor module the app carries. Through Tor the module is added
//! before the identity exists (`333-nano --with FILE enter`), so the node's
//! first address record names only its onion address and nothing the node does
//! leaves this machine except through Tor; bridge lines, when the user gave
//! some, are set right after, before the node first starts.

use crate::jobs::{Job, Step};
use std::path::Path;

/// The job kind of entering, so the first run finds its result.
pub const KIND: &str = "enter";

/// The Tor module the first run can enter through: the one built into the app,
/// which needs no other program on the machine.
pub const TOR: &str = "arti";

/// What the user chose on the first run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Through Tor (`false`: directly, the default).
    pub tor: bool,
    /// The invitation to join by, if the user pasted one; otherwise the node
    /// enters through the genesis the program carries.
    pub invite: Option<String>,
    /// Bridge lines for the Tor module (where Tor is blocked).
    pub bridges: Vec<String>,
}

/// The job that makes the identity: `enter`, or `join INVITE`, through Tor with
/// the carried module file `tor_file` added first. `None` when Tor was chosen
/// and the app carries no Tor module: fetching one by name would go out
/// directly, which is what the choice of Tor rules out.
#[must_use]
pub fn job(e: &Entry, tor_file: Option<&Path>) -> Option<Job> {
    let mut words: Vec<String> = Vec::new();
    if e.tor {
        words.extend(["--with".to_string(), tor_file?.display().to_string()]);
    }
    match &e.invite {
        Some(i) => words.extend(["join".to_string(), i.trim().to_string()]),
        None => words.push("enter".into()),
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
    Some(Job { kind: KIND.into(), steps: vec![Step::Nano(words)], after, env: Vec::new() })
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
    fn tor_without_a_carried_module_makes_no_job() {
        assert_eq!(job(&Entry { tor: true, ..Entry::default() }, None), None);
    }
}
