//! The archive at work: each epoch it notes its node's counts; each round it
//! asks serving nodes, seals what they all reported closed, writes its files,
//! and as a full archive with a bucket uploads a snapshot.

use crate::fetch::{Failure, Me, fetch};
use crate::format::names;
use crate::node::{self, Server, Status};
use crate::s3::{Bucket, Store};
use crate::seal::Signer;
use crate::snapshot::{DirSource, Source, import, write_manifest};
use crate::store::{Archive, Mode, Stat, WINDOW, prefix};
use crate::upload::{BucketSource, Outcome, newest, upload};
use n333_wire::Identity;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Nodes that saw each identity, wanted in a round before it stops asking (D-115).
pub(crate) const SOURCES: usize = 3;

/// Rounds a node that did not answer is left out for.
const SILENT_ROUNDS: u64 = 3;

/// A bucket and its keys.
#[derive(Clone, Debug)]
pub(crate) struct BucketOpts {
    pub endpoint: String,
    pub name: String,
    pub region: String,
    pub key: String,
    pub secret: String,
}

/// What the user chose.
#[derive(Clone, Debug)]
pub(crate) struct Opts {
    pub mode: Mode,
    /// How long to keep closed windows on this disk, in seconds; none: always.
    pub keep: Option<u64>,
    /// Epochs between rounds.
    pub every: u64,
    pub node: PathBuf,
    pub dir: PathBuf,
    /// A snapshot to start from: a directory, or `bucket` for the bucket's newest.
    pub from: Option<String>,
    /// The archive whose snapshots are taken (identity text).
    pub trust: Option<Identity>,
    pub bucket: Option<BucketOpts>,
    /// Upload snapshots to the bucket (the founder's archive).
    pub upload: bool,
}

/// A running archive.
pub(crate) struct Runner {
    opts: Opts,
    pub archive: Archive,
    signer: Signer,
    bucket: Option<Bucket>,
    last_epoch: u64,
    next_round: u64,
    /// The epoch of the last upload tried.
    uploaded: Option<u64>,
    /// Addresses of nodes left out, until the round of this epoch.
    left_out: HashMap<String, u64>,
}

fn short(id: &Identity) -> String {
    id.text().chars().take(12).collect()
}

fn mb(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB", bytes.div_ceil(1000)) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}

impl Runner {
    /// Opens the archive in `opts.dir`, or takes the snapshot `opts.from`, or
    /// starts a new one at the node's epoch.
    pub(crate) fn open(opts: Opts, st: &Status) -> Result<Self, String> {
        let genesis = st.genesis.ok_or("the node is on no network yet")?;
        let signer = Signer(node::identity(&opts.node).ok_or("the node has no identity")?);
        std::fs::create_dir_all(&opts.dir).map_err(|e| format!("{}: {e}", opts.dir.display()))?;
        let bucket = match &opts.bucket {
            Some(b) => Some(Bucket::new(&b.endpoint, &b.name, &b.region, &b.key, &b.secret)?),
            None => None,
        };
        let archive = match Archive::load(&opts.dir).map_err(|e| e.to_string())? {
            Some(a) => a,
            None => match opts.from.as_deref() {
                Some(from) => take_snapshot(from, &opts, bucket.as_ref())?,
                None => Archive::new(opts.mode, st.net, genesis, st.epoch),
            },
        };
        if archive.genesis != genesis || archive.net != st.net {
            return Err("the archive is of another network".into());
        }
        let uploaded = std::fs::read_to_string(opts.dir.join("uploaded")).ok().and_then(|t| t.trim().parse().ok());
        Ok(Self { opts, archive, signer, bucket, last_epoch: st.epoch, next_round: 0, uploaded, left_out: HashMap::new() })
    }

    /// One look at the node: its counts of the epoch that just ended, and a
    /// round when one is due.
    pub(crate) async fn tick(&mut self, st: &Status) {
        if st.epoch != self.last_epoch {
            self.archive.count(st.epoch.saturating_sub(1), Stat { estimate: st.estimate, leaves: st.active });
            self.last_epoch = st.epoch;
        }
        if st.epoch >= self.next_round {
            self.next_round = st.epoch + self.opts.every.max(1);
            if let Err(e) = self.round(st).await {
                println!("round: {e}");
            }
        }
    }

    async fn round(&mut self, st: &Status) -> Result<(), String> {
        let me = Me { net: self.archive.net, genesis: self.archive.genesis, identity: self.signer.0.id, epoch: st.epoch };
        let mut servers: Vec<Server> = node::servers(&self.opts.node).await;
        servers.retain(|s| self.left_out.get(&s.addr).is_none_or(|until| st.epoch >= *until));
        shuffle(&mut servers);
        let (mut answered, mut closed, mut seen) = (0usize, u64::MAX, HashMap::<[u8; 16], usize>::new());
        for s in &servers {
            if answered >= SOURCES && seen.values().all(|n| *n >= SOURCES) {
                break;
            }
            let archive = &self.archive;
            let known = |id: &Identity| archive.has_document(id);
            match fetch(&s.addr, st.via, me, &known).await {
                Ok((id, f)) => {
                    for x in &f.seen {
                        *seen.entry(prefix(&x.identity)).or_default() += 1;
                    }
                    closed = closed.min(f.closed);
                    answered += 1;
                    self.archive.merge(&id, &f);
                }
                Err(Failure::Refused(code)) => println!("server {} refused ({})", short(&s.id), refusal(code)),
                Err(e) => {
                    println!("server {} {}; asking others", short(&s.id), if e == Failure::Silent { "did not answer" } else { "broke the protocol" });
                    self.left_out.insert(s.addr.clone(), st.epoch + SILENT_ROUNDS * self.opts.every.max(1));
                }
            }
        }
        if answered == 0 {
            return Err(format!("no server answered of {}", servers.len()));
        }
        self.seal_and_write(closed, answered, st.epoch)
    }

    fn seal_and_write(&mut self, closed: u64, answered: usize, epoch: u64) -> Result<(), String> {
        let dir = self.opts.dir.clone();
        for (w, rows) in self.archive.seal(closed, &self.signer) {
            self.archive.write_closed(&dir, w, &rows).map_err(|e| e.to_string())?;
        }
        self.archive.save(&dir).map_err(|e| e.to_string())?;
        self.prune(epoch);
        let mode = if self.archive.mode == Mode::Full { "full" } else { "half" };
        let sealed = self.archive.sealed().map_or_else(|| "-".into(), |s| s.to_string());
        println!("archive {mode}: {} identities, {answered} servers, sealed to epoch {sealed}", self.archive.ids.len());
        if self.archive.mode == Mode::Full {
            write_manifest(&dir, &self.archive, &self.signer)?;
            if self.opts.upload {
                self.upload(epoch);
            }
        }
        Ok(())
    }

    /// Uploads a snapshot when one is due. Every try counts, done, refused or
    /// failed, so the bucket is touched at most once every 4 epochs; the epoch is
    /// kept on disk too, so a restart does not try again sooner.
    fn upload(&mut self, epoch: u64) {
        let Some(b) = &self.bucket else { return };
        let outcome = upload(b, &self.opts.dir, epoch, self.uploaded, Duration::from_secs(5));
        match &outcome {
            Outcome::Waiting { .. } => return,
            Outcome::Uploaded { files, bytes, total } => println!("upload: {files} files, {}; the bucket holds {}", mb(*bytes), mb(*total)),
            Outcome::Refused { total } => println!("upload refused: the bucket would hold {:.2} GB, more than 20 GB", *total as f64 / 1e9),
            Outcome::Failed(e) => println!("upload failed: {e}"),
        }
        self.uploaded = Some(epoch);
        let _ = std::fs::write(self.opts.dir.join("uploaded"), format!("{epoch}\n"));
    }

    /// Drops closed windows older than the keep period from this disk.
    fn prune(&self, epoch: u64) {
        let Some(keep) = self.opts.keep.map(|s| s / u64::from(self.archive.net.max(1))) else {
            return;
        };
        let (on, half) = (names(&self.opts.dir, "on-").unwrap_or_default(), names(&self.opts.dir, "half-").unwrap_or_default());
        for name in on.iter().chain(&half) {
            let w = name.trim_start_matches("on-").trim_start_matches("half-").trim_end_matches(".zst").parse::<u64>().ok();
            if w.is_some_and(|w| (w + 1) * WINDOW + keep <= epoch) {
                let _ = std::fs::remove_file(self.opts.dir.join(name));
            }
        }
    }
}

fn refusal(code: u8) -> &'static str {
    match code {
        n333_msg::REFUSED_PEER | n333_msg::REFUSED_SOURCE | n333_msg::REFUSED_NODE => "its share for this epoch is used",
        n333_msg::REFUSED_OFF => "it does not serve",
        n333_msg::REFUSED_NO_IDENTITY => "no identity shown",
        _ => "unknown reason",
    }
}

/// Takes the snapshot `from` (a directory, or `bucket`) into the archive's directory.
fn take_snapshot(from: &str, opts: &Opts, bucket: Option<&Bucket>) -> Result<Archive, String> {
    let dir_src;
    let bucket_src;
    let src: &dyn Source = if from == "bucket" {
        let b: &dyn Store = bucket.ok_or("no bucket set")?;
        bucket_src = BucketSource { store: b, epoch: newest(b)? };
        &bucket_src
    } else {
        dir_src = DirSource(PathBuf::from(from));
        &dir_src
    };
    let (a, m) = import(src, &opts.dir, opts.trust.as_ref()).map_err(|e| format!("snapshot refused: {e}"))?;
    println!("snapshot taken from {from}: {} identities, {} files checked, sealed to epoch {}", a.ids.len(), m.files.len(), m.epoch);
    Ok(a)
}

/// A random order, so no node is always asked first.
fn shuffle<T>(v: &mut [T]) {
    for i in (1..v.len()).rev() {
        let mut b = [0u8; 8];
        let _ = getrandom::fill(&mut b);
        let j = usize::try_from(u64::from_le_bytes(b) % (i as u64 + 1)).unwrap_or(0);
        v.swap(i, j);
    }
}
