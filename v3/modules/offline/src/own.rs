//! Who this home is: its name, the key that signs for it if that is here, and the
//! records that made it so. A running node is asked; without one its files are read.

use crate::say::Trouble;
use n333_engine::{Config, Engine, MemJournal};
use n333_msg::{Item, Recovery, open_canonical};
use n333_run_std::node::PINNED_GENESIS;
use n333_run_std::{Home, Node, OsPlatform, beside, control, open};
use n333_wire::{Identity, Inception, Kind, hex};
use std::path::Path;

/// The key that signs for a name, where it is held.
enum Signer {
    /// In the opened files of a home whose node does not run.
    Files(Box<Node>),
    /// Read beside a running node.
    Read(Box<beside::Local>),
    /// Nowhere here: the keys are on the other computer.
    None,
}

/// This home's name.
pub(crate) struct Own {
    pub net: u32,
    pub genesis: Identity,
    /// The document of the name, then those of its other nodes, each with the
    /// generation its key is at.
    pub documents: Vec<(Inception, u8)>,
    /// The records that led there.
    pub records: Vec<Item>,
    signer: Signer,
}

/// One request to the node of `home`; `None` when none runs.
pub(crate) async fn ask(home: &Path, what: &str) -> Option<String> {
    control::request(&Home::new(home.to_path_buf()).control(), what).await
}

/// The network of `home`: its epoch length and its genesis, once it has one.
pub(crate) fn network(home: &Path) -> Result<(u32, Option<Identity>), Trouble> {
    let s = Home::new(home.to_path_buf()).settings().map_err(|e| Trouble::files(home, &e))?;
    Ok((s.net, s.genesis.as_deref().and_then(Identity::parse).or(PINNED_GENESIS)))
}

fn fault(home: &Path) -> impl Fn(std::io::Error) -> Trouble {
    let home = home.to_path_buf();
    move |e| Trouble::files(&home, &e)
}

impl Own {
    /// The name of `home`.
    pub(crate) async fn of(home: &Path) -> Result<Self, Trouble> {
        let stored = Home::new(home.to_path_buf()).stored().map_err(fault(home))?;
        let first = stored.first().ok_or_else(|| Trouble::new("no-name", ""))?.inception.identity();
        match ask(home, "status").await {
            Some(status) => Self::running(home, &first, &status).await,
            None => Self::still(home),
        }
    }

    /// A name `home` prays for from a kit, as its running node knows it.
    pub(crate) async fn guest(home: &Path, id: &Identity) -> Result<Self, Trouble> {
        let status = ask(home, "status").await.ok_or_else(|| Trouble::new("node-off", ""))?;
        Self::life(home, id, &status, Signer::None).await
    }

    /// From the running node.
    async fn running(home: &Path, first: &Identity, status: &str) -> Result<Self, Trouble> {
        let now = beside::moved(home, first).await.unwrap_or(*first);
        let signer = beside::identity(home).await.map_or(Signer::None, |l| Signer::Read(Box::new(l)));
        Self::life(home, &now, status, signer).await
    }

    /// What the running node knows of `id`.
    async fn life(home: &Path, id: &Identity, status: &str, signer: Signer) -> Result<Self, Trouble> {
        let value = |k: &str| status.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(' '));
        let net = value("net").and_then(|v| v.parse().ok()).ok_or_else(|| Trouble::new("no-network", ""))?;
        let genesis = value("genesis").and_then(Identity::parse).ok_or_else(|| Trouble::new("no-network", ""))?;
        let life = ask(home, &format!("life {}", id.text())).await.unwrap_or_default();
        let documents = documents(&life);
        if documents.is_empty() {
            return Err(Trouble::new("no-name", ""));
        }
        let records = life.lines().filter_map(|l| {
            let (kind, bytes) = l.strip_prefix("record ")?.split_once(' ')?;
            Some(Item { kind: kind.parse().ok()?, bytes: hex::decode(bytes)? })
        });
        Ok(Self { net, genesis, documents, records: records.collect(), signer })
    }

    /// From the files of a home whose node does not run.
    pub(crate) fn still(home: &Path) -> Result<Self, Trouble> {
        let engine = open(&Home::new(home.to_path_buf())).map_err(fault(home))?;
        let genesis = engine.genesis().ok_or_else(|| Trouble::new("no-network", ""))?;
        let documents: Vec<(Inception, u8)> = engine.locals().iter().map(|l| (l.inception, engine.generation(&l.id))).collect();
        if documents.is_empty() {
            return Err(Trouble::new("no-name", ""));
        }
        let mut records: Vec<Item> = Vec::new();
        for item in documents.iter().flat_map(|(d, _)| engine.life(&d.identity())) {
            if !records.contains(&item) {
                records.push(item);
            }
        }
        Ok(Self { net: network(home)?.0, genesis, documents, records, signer: Signer::Files(Box::new(engine)) })
    }

    pub(crate) fn name(&self) -> Identity {
        self.documents.first().map_or(Identity([0; 32]), |(d, _)| d.identity())
    }

    /// The generation its key is at.
    pub(crate) fn generation(&self) -> u8 {
        self.documents.first().map_or(0, |(_, g)| *g)
    }

    /// Its key, when it is here and is the one the name has now.
    pub(crate) fn local(&self) -> Option<&beside::Local> {
        let l = match &self.signer {
            Signer::Files(e) => e.locals().first()?,
            Signer::Read(l) => l,
            Signer::None => return None,
        };
        let now = match newest(&self.records, &l.inception) {
            Some(r) => r.head()?.1,
            None => l.inception.key,
        };
        (now == *l.public()).then_some(l)
    }

    /// The opened files; none beside a running node.
    pub(crate) fn engine(&mut self) -> Option<&mut Node> {
        if let Signer::Files(e) = &mut self.signer { Some(e) } else { None }
    }

    /// Whether its backup ended it.
    pub(crate) fn ended(&self) -> bool {
        self.documents.first().is_some_and(|(d, _)| newest(&self.records, d).is_some_and(|r| r.to.is_none()))
    }

    /// The record the key it has now came with.
    pub(crate) fn turn(&self) -> Option<&[u8]> {
        let (d, _) = self.documents.first()?;
        let best = self.records.iter().filter_map(|i| Some((i, recovery(i).filter(|r| r.document() == Some(*d))?.leaf())));
        best.max_by_key(|(_, g)| *g).map(|(i, _)| i.bytes.as_slice())
    }
}

/// The body of a key's change.
fn recovery(item: &Item) -> Option<Recovery> {
    (item.kind == Kind::Recovery.number()).then(|| open_canonical::<Recovery>(&item.bytes).ok()).flatten().map(|o| o.body)
}

/// The newest change of the key of `document` among `records`.
fn newest(records: &[Item], document: &Inception) -> Option<Recovery> {
    records.iter().filter_map(recovery).filter(|r| r.document() == Some(*document)).max_by_key(Recovery::leaf)
}

/// The `document HEX GENERATION` lines of an answer.
fn documents(lines: &str) -> Vec<(Inception, u8)> {
    let one = |l: &str| {
        let (doc, generation) = l.strip_prefix("document ")?.split_once(' ')?;
        Some((Inception::from_bytes(&hex::decode(doc)?)?, generation.parse().ok()?))
    };
    lines.lines().filter_map(one).collect()
}

/// A node that knows `documents` and took `records`, and nothing else: what the
/// records prove, by the same checks every node makes of them.
pub(crate) fn proven(net: u32, genesis: Identity, now: u64, documents: &[Inception], records: &[Item]) -> Engine<MemJournal, OsPlatform> {
    let mut cfg = Config::new(net, None, n333_run_std::Settings::default().height);
    cfg.genesis = Some(genesis);
    let mut engine = Engine::new(cfg, MemJournal::default(), OsPlatform::default(), now);
    engine.watch_documents(documents);
    for r in records {
        engine.take_carried(r.kind, r.bytes.clone());
    }
    engine
}
