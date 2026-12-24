//! What the node beside this module says of the network: who is a believer, which
//! names are one identity's, and which nodes carry.

use crate::core::{App, Event};
use n333_run_std::Home;
use n333_run_std::beside::moved;
use n333_run_std::control::request;
use n333_wire::Identity;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

/// One name the node watches.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    believes: bool,
    /// The start of the key it signs with: names with one are one identity's.
    owner: String,
    local: bool,
}

/// The names the node watches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct View {
    names: HashMap<Identity, Seen>,
    /// Nodes whose records say they carry.
    pub carriers: BTreeSet<Identity>,
    /// Nodes that say an address, carrying or not.
    pub reachable: BTreeSet<Identity>,
}

/// The address record of `id`: the node's own, or as another node told it.
pub(crate) async fn record(app: &App, id: &Identity) -> Option<Vec<u8>> {
    let said = request(&Home::new(app.node.clone()).control(), &format!("record {}", id.text())).await.unwrap_or_default();
    let own = said.lines().find_map(|l| n333_wire::hex::decode(l.strip_prefix("record ")?)).filter(|r| !r.is_empty());
    own.or_else(|| app.core().peers.record(id))
}

/// Whether the node could dial `id` by `record`: it is signed by `id`, and says an
/// address this node gets through to.
pub(crate) async fn holds(node: &Path, id: &Identity, record: &[u8]) -> bool {
    let ask = format!("record {} {}", id.text(), n333_wire::hex::encode(record));
    request(&Home::new(node.to_path_buf()).control(), &ask).await.is_some_and(|a| a.lines().any(|l| l == "record ok"))
}

/// Follows the names the user has letters with or decided something of where the
/// node says they moved (spec/stable.md 12.9): what was decided goes along, and is
/// kept, since the node forgets a name in time.
pub(crate) async fn follow(app: &App) -> std::io::Result<()> {
    let names: BTreeSet<Identity> = {
        let c = app.core();
        let with = c.letters.all.values().filter(|k| !k.gone).map(|k| &k.name);
        c.settings.names.keys().chain(with).map(|n| c.settings.now(n)).filter(|n| !c.own.is(n)).collect()
    };
    let mut news = false;
    for old in names {
        if let Some(new) = moved(&app.node, &old).await {
            news |= app.core().settings.moves(old, new);
        }
    }
    if news {
        app.core().settings.save(&app.dir)?;
        app.tell(Event::Names);
    }
    Ok(())
}

impl View {
    /// Asks the node; `None` when it does not answer.
    pub(crate) async fn of(node: &Path) -> Option<Self> {
        let control = Home::new(node.to_path_buf()).control();
        let status = request(&control, "status").await?;
        let servers = request(&control, "servers").await.unwrap_or_default();
        let nodes = request(&control, "nodes").await.unwrap_or_default();
        Some(Self::parse(&status, &servers, &nodes))
    }

    fn parse(status: &str, servers: &str, nodes: &str) -> Self {
        let mut out = Self::default();
        for line in status.lines().filter_map(|l| l.strip_prefix("identity ")) {
            let mut words = line.split(' ');
            let Some(id) = words.next().and_then(Identity::parse) else { continue };
            let word = |key: &str| line.split(' ').find_map(|w| w.strip_prefix(key)?.strip_prefix('='));
            out.names.insert(
                id,
                Seen { believes: word("standing") == Some("1"), owner: word("owner").unwrap_or_default().into(), local: word("local") == Some("1") },
            );
        }
        let other = |id: &Identity| !out.names.get(id).is_some_and(|s| s.local);
        out.carriers = servers.lines().filter_map(|l| Identity::parse(l.strip_prefix("mail ")?.split(' ').next()?)).filter(other).collect();
        out.reachable = nodes
            .lines()
            .filter_map(|l| l.strip_prefix("node "))
            .filter(|l| !l.contains(" address=- "))
            .filter_map(|l| Identity::parse(l.split(' ').next()?))
            .filter(other)
            .collect();
        out
    }

    /// `believer`, `other` or, for a name the node does not watch, `unknown`.
    pub(crate) fn word(&self, id: &Identity) -> &'static str {
        match self.names.get(id) {
            Some(s) if s.believes => "believer",
            Some(_) => "other",
            None => "unknown",
        }
    }

    /// Whether `id` is a name of this node's own.
    pub(crate) fn is_own(&self, id: &Identity) -> bool {
        self.names.get(id).is_some_and(|s| s.local)
    }

    pub(crate) fn believes(&self, id: &Identity) -> bool {
        self.names.get(id).is_some_and(|s| s.believes)
    }

    pub(crate) fn watched(&self, id: &Identity) -> bool {
        self.names.contains_key(id)
    }

    /// The other names of the identity that runs `id`.
    pub(crate) fn same(&self, id: &Identity) -> Vec<Identity> {
        let Some(owner) = self.names.get(id).map(|s| &s.owner).filter(|o| !o.is_empty()) else { return Vec::new() };
        self.names.iter().filter(|(n, s)| *n != id && s.owner == *owner).map(|(n, _)| *n).collect()
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_node_says_who_believes_and_who_carries() {
        let n: Vec<Identity> = (1..=4).map(|b| Identity([b; 32])).collect();
        let t: Vec<String> = n.iter().map(Identity::text).collect();
        let status = format!(
            "now 1\nidentity {} local=1 standing=1 owner=0a\nidentity {} local=0 standing=1 owner=0b\nidentity {} local=0 standing=0 owner=0b\n",
            t[0], t[1], t[2]
        );
        let servers = format!("net 20\nserver {} a:1 9\nmail {} a:1 0\nmail {} b:1 0\n", t[1], t[0], t[1]);
        let nodes = format!("node {} created=1 key=0 address=a:1 door=0 holders=-\nnode {} created=1 key=0 address=- door=0 holders=-\n", t[1], t[2]);
        let v = View::parse(&status, &servers, &nodes);
        assert_eq!((v.word(&n[1]), v.word(&n[2]), v.word(&n[3])), ("believer", "other", "unknown"));
        assert_eq!((v.same(&n[1]), v.same(&n[0]), v.same(&n[3])), (vec![n[2]], vec![], vec![]));
        assert_eq!((v.carriers, v.reachable), (BTreeSet::from([n[1]]), BTreeSet::from([n[1]])), "never itself");
    }
}
