//! How a new home enters the network from the window's first run: directly,
//! through the Tor module the app carries, or through a VPN alone. Through Tor the module is added
//! before the identity exists (`333-nano --with FILE enter`), so the node's
//! first address record names only its onion address and nothing the node does
//! leaves this machine except through Tor; bridge lines, when the user gave
//! some, are set right after, before the node first starts. The VPN is chosen
//! before the identity exists, for the same reason.

use crate::jobs::{Job, Secret, Step};
use std::path::Path;

/// The job kind of entering, so the first run finds its result.
pub const KIND: &str = "enter";

/// The kinds of the jobs whose words are of the name the home has: gone with it.
pub const OF_THE_NAME: [&str; 4] = [KIND, RESTORE, "backup", "backup-keep"];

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

/// The way to connect the user picked. None is the default: what was not picked,
/// or cannot be read, is asked again and never taken as direct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Directly: others see this computer's address.
    Direct,
    /// Through Tor, with these bridge lines where Tor is blocked (none: those the
    /// module has).
    Tor(Vec<String>),
    /// Through the VPN of this network interface alone.
    Vpn(String),
    /// Not at all: a home kept without the internet (spec/offline.md).
    Offline,
}

/// What the user chose on the first run.
///
/// Kept in [`SEARCH`] as lines `threes N`, `direct`, `offline`, `tor` or `vpn NAME`, `invite TEXT`, `node FILE` and
/// `bridge LINE` while its search runs; never with a backup, which takes no search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// How it connects.
    pub pick: Pick,
    /// The invitation to join by, if the user pasted one; otherwise the node
    /// enters through the genesis the program carries.
    pub invite: Option<String>,
    /// The backup the user typed to run an identity whose node folder was
    /// lost again (`333-nano restore`), instead of making a new one.
    pub backup: Option<Secret>,
    /// A file `333-nano node copy` wrote on another computer: this one runs one more
    /// node of that name (spec/stable.md 4.2) instead of making a name.
    pub node: Option<String>,
    /// How many 3s the name is to start with: more than three takes a
    /// search (`--threes N`, spec/stable.md 4.4); 0 or 3 takes none.
    pub threes: u8,
    /// Another network than the one the program was built to enter.
    pub network: Option<Network>,
}

/// A network of the user's own: one that runs already, by its first name, or one
/// that begins with this name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Network {
    /// The name that began it (`--genesis ID`).
    pub genesis: Option<String>,
    /// The path of `333.txt`, which begins a new one (`begin FILE`).
    pub begin: Option<String>,
    /// The address of a node of it to ask first (`--seed IP:PORT`).
    pub seed: Option<String>,
    /// How long its round is, in seconds, where that is not 333 minutes.
    pub seconds: Option<String>,
}

impl Network {
    /// Its parts by the word [`SEARCH`] keeps each under.
    const fn parts(&mut self) -> [(&'static str, &mut Option<String>); 4] {
        [("genesis", &mut self.genesis), ("begin", &mut self.begin), ("seed", &mut self.seed), ("seconds", &mut self.seconds)]
    }
}

/// The job that makes the identity: `enter`, or `join INVITE` (`restore` or
/// `restore INVITE` with a backup, which goes to the nano's input), through Tor with
/// the carried module file `tor_file` added first, or with the VPN chosen first. What
/// an earlier try that failed left chosen is undone by it. `None` when Tor was chosen
/// and the app carries no Tor module: fetching one by name would go out
/// directly, which is what the choice of Tor rules out.
#[must_use]
pub fn job(e: &Entry, tor_file: Option<&Path>) -> Option<Job> {
    let step = |w: &[&str]| Step::Nano(w.iter().map(|w| (*w).to_string()).collect());
    let (first, mut words) = match &e.pick {
        Pick::Direct => (None, vec!["--direct".to_string()]),
        Pick::Offline => (None, vec!["--offline".to_string()]),
        Pick::Tor(_) => (Some(step(&["direct", "yes"])), vec!["--with".to_string(), tor_file?.display().to_string()]),
        Pick::Vpn(name) => (Some(step(&["vpn", name, "yes"])), Vec::new()),
    };
    let restore = e.backup.is_some();
    if e.threes > 3 && !restore {
        words.extend(["--threes".to_string(), e.threes.to_string()]);
    }
    if let Some(file) = e.node.as_ref().filter(|_| !restore) {
        words.extend(["--node".to_string(), file.clone()]);
    }
    let network = e.network.clone().unwrap_or_default();
    for (option, value) in [("--epoch-seconds", network.seconds), ("--genesis", network.genesis), ("--seed", network.seed)] {
        words.extend(value.into_iter().flat_map(|v| [option.to_string(), v.trim().to_string()]));
    }
    match (&e.invite, network.begin.filter(|_| !restore)) {
        (_, Some(file)) => words.extend(["begin".to_string(), file.trim().to_string()]),
        (Some(i), None) => words.extend([if restore { "restore" } else { "join" }.to_string(), i.trim().to_string()]),
        (None, None) => words.push(if restore { "restore" } else { "enter" }.into()),
    }
    // After whatever happened: the backup is in what `enter` said, and a module
    // that is not there refuses the setting without harm.
    let after = match &e.pick {
        Pick::Tor(bridges) if !bridges.is_empty() => {
            let mut set: Vec<String> = ["module", "set", TOR, "bridge"].map(String::from).to_vec();
            set.extend(bridges.iter().cloned());
            vec![Step::Nano(set)]
        }
        _ => Vec::new(),
    };
    let kind = if restore { RESTORE } else { KIND };
    let held = e.searches();
    let env = if held { vec![("N333_WINDOW_INPUT".to_string(), "1".to_string())] } else { Vec::new() };
    Some(Job { kind: kind.into(), steps: first.into_iter().chain([Step::Nano(words)]).collect(), after, env, input: e.backup.clone(), held })
}

impl Entry {
    /// Entering the network connected as `pick`, with nothing else asked for.
    #[must_use]
    pub const fn by(pick: Pick) -> Self {
        Self { pick, invite: None, backup: None, node: None, threes: 0, network: None }
    }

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
        match &self.pick {
            Pick::Direct => out.push_str("direct\n"),
            Pick::Offline => out.push_str("offline\n"),
            Pick::Tor(_) => out.push_str("tor\n"),
            Pick::Vpn(name) => out.push_str(&format!("vpn {name}\n")),
        }
        if let Some(i) = &self.invite {
            out.push_str(&format!("invite {}\n", i.trim()));
        }
        if let Some(file) = &self.node {
            out.push_str(&format!("node {file}\n"));
        }
        if let Pick::Tor(bridges) = &self.pick {
            for b in bridges {
                out.push_str(&format!("bridge {}\n", b.trim()));
            }
        }
        for (key, value) in self.network.clone().unwrap_or_default().parts() {
            if let Some(v) = value {
                out.push_str(&format!("{key} {}\n", v.trim()));
            }
        }
        Some(out)
    }

    /// The choice [`SEARCH`] kept, if it holds one that searches and says how it
    /// connects: a file cut short, or one of a release that wrote no `direct`, does not.
    #[must_use]
    pub fn from_kept(text: &str) -> Option<Self> {
        let (mut pick, mut threes, mut invite, mut node) = (None, 0, None, None);
        let mut network = Network::default();
        for line in text.strip_suffix('\n')?.lines() {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            match key {
                "threes" => threes = rest.trim().parse().ok()?,
                "direct" => pick = Some(Pick::Direct),
                "offline" => pick = Some(Pick::Offline),
                "tor" => pick = Some(Pick::Tor(Vec::new())),
                "vpn" => pick = Some(Pick::Vpn(rest.to_string())),
                "invite" => invite = Some(rest.trim().to_string()).filter(|i| !i.is_empty()),
                "node" => node = Some(rest.to_string()),
                "bridge" => {
                    if let Some(Pick::Tor(b)) = &mut pick {
                        b.push(rest.trim().to_string());
                    }
                }
                _ => {
                    if let Some((_, part)) = network.parts().into_iter().find(|p| p.0 == key) {
                        *part = Some(rest.trim().to_string());
                    }
                }
            }
        }
        let network = Some(network).filter(|n| *n != Network::default());
        Some(Self { threes, invite, node, network, ..Self::by(pick?) }).filter(Self::searches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(j: &Job) -> Vec<Vec<String>> {
        j.steps.iter().chain(&j.after).map(|Step::Nano(w)| w.clone()).collect()
    }

    #[test]
    fn direct_enters_or_joins_with_nothing_added() {
        let enter = job(&Entry::by(Pick::Direct), None).map(|j| words(&j));
        assert_eq!(enter, Some(vec![vec!["--direct".to_string(), "enter".to_string()]]));
        let join = job(&Entry { invite: Some(" 333ab@1.2.3.4:3333 ".into()), ..Entry::by(Pick::Direct) }, Some(Path::new("/m/333-mod-arti")));
        assert_eq!(join.map(|j| words(&j)), Some(vec![["--direct", "join", "333ab@1.2.3.4:3333"].map(String::from).to_vec()]));
    }

    #[test]
    fn a_network_of_ones_own_is_entered_by_its_first_name_or_begun() {
        let by = |network| Entry { threes: 5, network: Some(network), ..Entry::by(Pick::Direct) };
        let there = by(Network { genesis: Some("333ab".into()), seed: Some("10.0.0.2:3333 ".into()), ..Network::default() });
        let said = job(&there, None).map(|j| words(&j).concat().join(" "));
        assert_eq!(said.as_deref(), Some("--direct --threes 5 --genesis 333ab --seed 10.0.0.2:3333 enter"));
        let new = by(Network { begin: Some("/a b/333.txt".into()), seconds: Some("60".into()), ..Network::default() });
        let said = job(&new, None).map(|j| words(&j).concat().join(" "));
        assert_eq!(said.as_deref(), Some("--direct --threes 5 --epoch-seconds 60 begin /a b/333.txt"));
        for e in [there, new] {
            let e = Entry { network: e.network.map(|n| Network { seed: n.seed.map(|s| s.trim().into()), ..n }), ..e };
            assert_eq!(e.kept().as_deref().and_then(Entry::from_kept), Some(e));
        }
    }

    #[test]
    fn a_vpn_is_chosen_before_the_name_is_made() {
        let e = Entry { threes: 9, ..Entry::by(Pick::Vpn("Proton VPN".into())) };
        let j = job(&e, None).map(|j| words(&j)).unwrap_or_default();
        assert_eq!(j, [["vpn", "Proton VPN", "yes"].map(String::from).to_vec(), ["--threes", "9", "enter"].map(String::from).to_vec()]);
        assert_eq!(e.kept().as_deref().and_then(Entry::from_kept), Some(e));
    }

    #[test]
    fn tor_adds_the_carried_module_first_and_its_bridges_after() {
        let e = Entry::by(Pick::Tor(vec!["obfs4 1.2.3.4:443 AB cert=x".into()]));
        let j = job(&e, Some(Path::new("/m/333-mod-arti"))).map(|j| words(&j));
        assert_eq!(
            j,
            Some(vec![
                ["direct", "yes"].map(String::from).to_vec(),
                vec!["--with".to_string(), "/m/333-mod-arti".to_string(), "enter".to_string()],
                ["module", "set", "arti", "bridge", "obfs4 1.2.3.4:443 AB cert=x"].map(String::from).to_vec(),
            ])
        );
    }

    #[test]
    fn a_backup_restores_with_the_backup_as_input_only() {
        let backup = Secret("333backup1 aaaa bbbb".into());
        let e = Entry { backup: Some(backup.clone()), invite: Some("333ab@1.2.3.4:3333".into()), ..Entry::by(Pick::Direct) };
        let j = job(&e, None);
        assert_eq!(j.as_ref().map(words), Some(vec![["--direct", "restore", "333ab@1.2.3.4:3333"].map(String::from).to_vec()]));
        assert_eq!(j.as_ref().map(|j| (j.kind.as_str(), j.input.clone())), Some((RESTORE, Some(backup))));
        assert!(!format!("{j:?}").contains("aaaa"), "the backup never shows in what is printed");
        let alone = job(&Entry { backup: Some(Secret("x".into())), ..Entry::by(Pick::Direct) }, None);
        assert_eq!(alone.map(|j| words(&j)), Some(vec![["--direct", "restore"].map(String::from).to_vec()]));
    }

    #[test]
    fn a_node_file_makes_one_more_node_of_its_name() {
        let e = Entry { node: Some("/a b/333.333node".into()), ..Entry::by(Pick::Direct) };
        let j = job(&e, None).map(|j| words(&j));
        assert_eq!(j, Some(vec![["--direct", "--node", "/a b/333.333node", "enter"].map(String::from).to_vec()]));
    }

    #[test]
    fn a_name_with_more_threes_is_asked_for_by_its_count() {
        let j = job(&Entry { threes: 6, ..Entry::by(Pick::Direct) }, None).map(|j| words(&j));
        assert_eq!(j, Some(vec![["--direct", "--threes", "6", "enter"].map(String::from).to_vec()]));
        let plain = job(&Entry { threes: 3, ..Entry::by(Pick::Direct) }, None).map(|j| words(&j));
        assert_eq!(plain, Some(vec![["--direct", "enter"].map(String::from).to_vec()]));
    }

    #[test]
    fn a_search_runs_only_while_the_window_holds_its_input() {
        let search = job(&Entry { threes: 9, ..Entry::by(Pick::Direct) }, None);
        assert_eq!(search.as_ref().map(|j| (j.held, j.env.clone())), Some((true, vec![("N333_WINDOW_INPUT".to_string(), "1".to_string())])));
        let plain = job(&Entry::by(Pick::Direct), None);
        assert_eq!(plain.map(|j| (j.held, j.env.is_empty())), Some((false, true)), "no search, nothing held");
    }

    #[test]
    fn the_choice_of_a_search_is_kept_and_read_back_without_a_backup() {
        let e = Entry {
            pick: Pick::Tor(vec!["obfs4 1.2.3.4:443 AB cert=x".into()]),
            invite: Some("333ab@1.2.3.4:3333".into()),
            threes: 9,
            backup: None,
            node: Some("/a b/333.333node".into()),
            network: None,
        };
        assert_eq!(e.kept().as_deref().and_then(Entry::from_kept), Some(e.clone()));
        assert_eq!(Entry { backup: Some(Secret("333backup1 aaaa".into())), ..e }.kept(), None, "a backup is never kept");
        assert_eq!(Entry::from_kept("threes 3\n"), None, "three 3s take no search");
        assert_eq!(Entry::from_kept("threes x\n"), None);
        let direct = Entry { threes: 9, ..Entry::by(Pick::Direct) };
        assert_eq!(direct.kept().as_deref().and_then(Entry::from_kept), Some(direct));
        for cut in ["threes 9\n", "threes 9\nto", "threes 9\ndirect", "threes 9\ninvite 333ab@1.2.3.4:3333\n"] {
            assert_eq!(Entry::from_kept(cut), None, "{cut:?} does not say how to connect");
        }
    }

    #[test]
    fn tor_without_a_carried_module_makes_no_job() {
        assert_eq!(job(&Entry::by(Pick::Tor(Vec::new())), None), None);
    }
}
