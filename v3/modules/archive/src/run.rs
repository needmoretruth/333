//! The archive at work: each epoch it notes its node's counts; each round it
//! asks serving nodes, seals what they all reported closed, writes its files,
//! and as a full archive with a bucket uploads the last snapshot it wrote.

use crate::fetch::{Failure, Me, fetch};
use crate::format::names;
use crate::node::{self, Server, Status};
use crate::s3::{Bucket, Public, Store};
use crate::seal::Signer;
use crate::snapshot::{DirSource, MANIFEST, Source, archiver_of, import, peek_manifest, write_manifest};
use crate::store::{Archive, Mode, Stat, WINDOW, prefix};
use crate::take::{hold, publish};
use crate::upload::{BucketSource, Outcome, newest, newest_at, upload};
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
    /// A snapshot to start from: a directory, `bucket` for the bucket's newest,
    /// a bucket's public address (`https://...`) for its newest, or `network`
    /// to take one over 333 from archives that offer one.
    pub from: Option<String>,
    /// The archive whose snapshots are taken (identity text).
    pub trust: Option<Identity>,
    pub bucket: Option<BucketOpts>,
    /// Upload snapshots to the bucket (the founder's archive).
    pub upload: bool,
}

/// A running archive.
pub(crate) struct Runner {
    pub(crate) opts: Opts,
    pub archive: Archive,
    pub(crate) signer: Signer,
    bucket: Option<Bucket>,
    last_epoch: u64,
    next_round: u64,
    /// The epoch of the last upload tried.
    uploaded: Option<u64>,
    /// Addresses of nodes left out, until the round of this epoch.
    pub(crate) left_out: HashMap<String, u64>,
    /// The epoch from which a new snapshot may be offered over 333.
    publish_at: u64,
}

pub(crate) fn short(id: &Identity) -> String {
    n333_wire::name_start(&id.text()).into()
}

pub(crate) fn mb(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} KB", bytes.div_ceil(1000)) } else { format!("{:.1} MB", bytes as f64 / 1e6) }
}

impl Runner {
    /// Opens the archive in `opts.dir`, or takes the snapshot `opts.from`, or
    /// starts a new one at the node's epoch.
    pub(crate) async fn open(opts: Opts, st: &Status) -> Result<Self, String> {
        let genesis = st.genesis.ok_or("the node is on no network yet")?;
        let signer = Signer(node::identity(&opts.node).await.ok_or("the node has no name")?);
        std::fs::create_dir_all(&opts.dir).map_err(|e| format!("{}: {e}", opts.dir.display()))?;
        let bucket = match &opts.bucket {
            Some(b) => Some(Bucket::new(&b.endpoint, &b.name, &b.region, &b.key, &b.secret)?),
            None => None,
        };
        let mut archive = match Archive::load(&opts.dir).map_err(|e| e.to_string())? {
            Some(a) => a,
            None => match opts.from.as_deref() {
                Some(from) => take_snapshot(from, &opts, bucket.as_ref(), st.epoch).await?,
                None => Archive::new(opts.mode, st.net, genesis, st.epoch),
            },
        };
        // A chain sealed again, or an identity that crossed or was recovered:
        // the newest head gets a signature its readers check.
        if archive.sign_newest(&signer) {
            archive.save(&opts.dir).map_err(|e| e.to_string())?;
        }
        if archive.genesis != genesis || archive.net != st.net {
            return Err("the archive is of another network".into());
        }
        let uploaded = std::fs::read_to_string(opts.dir.join("uploaded")).ok().and_then(|t| t.trim().parse().ok());
        Ok(Self { opts, archive, signer, bucket, last_epoch: st.epoch, next_round: 0, uploaded, left_out: HashMap::new(), publish_at: 0 })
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
                n333_modkit::errln!("{}: {e}", self.unfilled(st.epoch));
            }
        }
        // After the round, so an upload carries the snapshot the round just
        // wrote; and only once an epoch is sealed, as a snapshot of nothing
        // sealed says nothing a taker could use.
        if self.opts.upload && self.archive.mode == Mode::Full && self.archive.sealed().is_some() && self.opts.dir.join(MANIFEST).is_file() {
            self.upload(st.epoch);
        }
    }

    /// The first epoch not yet sealed.
    fn first_open(&self) -> u64 {
        self.archive.sealed().map_or(self.archive.start, |s| s + 1)
    }

    /// What a failed round leaves unfilled: the epochs from the first not yet
    /// sealed to the last closed one.
    fn unfilled(&self, epoch: u64) -> String {
        let (from, to) = (self.first_open(), epoch.saturating_sub(2));
        match from.cmp(&to) {
            std::cmp::Ordering::Less => format!("could not fill epochs {from} to {to}"),
            std::cmp::Ordering::Equal => format!("could not fill epoch {to}"),
            // Every closed epoch is sealed: the round only looked for new values.
            std::cmp::Ordering::Greater => format!("could not look for new values after epoch {to}"),
        }
    }

    async fn round(&mut self, st: &Status) -> Result<(), String> {
        // The node's identity signs with another key from a crossing or a
        // recovery on: the archive signs on with it.
        if let Some(l) = node::identity(&self.opts.node).await.filter(|l| *l.public() != self.signer.public().1) {
            self.signer = Signer(l);
        }
        let me = Me { net: self.archive.net, genesis: self.archive.genesis, identity: self.signer.0.id, epoch: st.epoch };
        let limit = self.fill_history(st, me).await;
        let mut servers: Vec<Server> = node::servers(&self.opts.node, "server").await;
        // Only nodes that hold every epoch still to fill: one that ran for less
        // would count an identity absent where it simply was not looking. None
        // holds more than a window.
        let need = u32::try_from(st.epoch.saturating_sub(self.first_open()).min(WINDOW)).unwrap_or(u32::MAX);
        let offered = servers.len();
        servers.retain(|s| s.epochs >= need && self.left_out.get(&s.addr).is_none_or(|until| st.epoch >= *until));
        shuffle(&mut servers);
        let (mut answered, mut closed, mut seen) = (0usize, u64::MAX, HashMap::<[u8; 16], usize>::new());
        for s in &servers {
            if answered >= SOURCES && seen.values().all(|n| *n >= SOURCES) {
                break;
            }
            let archive = &self.archive;
            let known = |id: &Identity| archive.has_document(id);
            match fetch(&s.addr, st.via, me, &self.signer, &known, None).await {
                Ok((id, f)) => {
                    for x in &f.seen {
                        *seen.entry(prefix(&x.identity)).or_default() += 1;
                    }
                    closed = closed.min(f.closed);
                    answered += 1;
                    self.archive.merge(&id, &f);
                }
                Err(Failure::Refused(code)) => n333_modkit::errln!("server {} refused ({})", short(&s.id), refusal(code)),
                Err(e) => {
                    n333_modkit::errln!(
                        "server {} {}; asking others",
                        short(&s.id),
                        if e == Failure::Silent { "did not answer" } else { "broke the protocol" }
                    );
                    self.left_out.insert(s.addr.clone(), st.epoch + SILENT_ROUNDS * self.opts.every.max(1));
                }
            }
        }
        if answered == 0 {
            return Err(format!("no server answered of {} that hold the last {need} epochs ({offered} serve)", servers.len()));
        }
        self.seal_and_write(closed.min(limit), answered, st.epoch)
    }

    fn seal_and_write(&mut self, closed: u64, answered: usize, epoch: u64) -> Result<(), String> {
        let dir = self.opts.dir.clone();
        let before = self.archive.heads.len();
        for (w, rows) in self.archive.seal(closed, &self.signer) {
            self.archive.write_closed(&dir, w, &rows).map_err(|e| e.to_string())?;
        }
        self.archive.sign_newest(&self.signer);
        self.archive.save(&dir).map_err(|e| e.to_string())?;
        self.prune(epoch);
        let mode = if self.archive.mode == Mode::Full { "full" } else { "half" };
        let sealed = self.archive.sealed().map_or_else(|| "-".into(), |s| s.to_string());
        let first = self.archive.heads.first().map_or_else(|| "-".into(), |h| h.epoch.to_string());
        // An epoch sealed with nobody present is one no node could speak to:
        // the user should know the record has a hole there.
        let new = self.archive.heads.get(before..).unwrap_or_default();
        let blank = new.iter().filter(|h| h.column == crate::seal::column_hash(h.epoch, h.ids, None).0).count();
        n333_modkit::errln!(
            "archive {mode}: {} identities, {answered} servers, complete from epoch {first} through epoch {sealed}; {} epochs sealed now, {blank} with nobody present",
            self.archive.ids.len(),
            new.len()
        );
        if self.archive.mode == Mode::Full {
            let manifest = write_manifest(&dir, &self.archive, &self.signer)?;
            if epoch >= self.publish_at {
                self.publish(&manifest, epoch);
            }
        }
        Ok(())
    }

    /// Offers the snapshot over 333 through the node beside it, and keeps it
    /// offered as it is long enough for an asker to take it whole.
    fn publish(&mut self, manifest: &[u8], epoch: u64) {
        let Some(m) = peek_manifest(manifest) else { return };
        let bytes: u64 = m.files.iter().map(|f| f.bytes).sum();
        let covers = self.archive.heads.first().map_or(0, |h| m.epoch.saturating_sub(h.epoch) + 1);
        match publish(&self.opts.dir, &self.opts.node, &m, u32::try_from(covers).unwrap_or(u32::MAX)) {
            Ok(()) => {
                self.publish_at = epoch + hold(bytes);
                n333_modkit::errln!("snapshot offered to other archives: {} files, {}, complete through epoch {}", m.files.len(), mb(bytes), m.epoch);
            }
            Err(e) => n333_modkit::errln!("could not offer the snapshot: {e}"),
        }
    }

    /// Uploads a snapshot when one is due. Every try counts, done, refused or
    /// failed, so the bucket is touched at most once every 4 epochs; the epoch is
    /// kept on disk too, so a restart does not try again sooner.
    fn upload(&mut self, epoch: u64) {
        let Some(b) = &self.bucket else { return };
        let outcome = upload(b, &self.opts.dir, epoch, self.uploaded, Duration::from_secs(5));
        match &outcome {
            Outcome::Waiting { .. } => return,
            Outcome::Uploaded { files, bytes, total } => n333_modkit::errln!("upload: {files} files, {}; the bucket holds {}", mb(*bytes), mb(*total)),
            Outcome::Held { epoch } => n333_modkit::errln!("upload: the bucket already holds the snapshot of epoch {epoch}"),
            Outcome::Refused { total } => n333_modkit::errln!("upload refused: the bucket would hold {:.2} GB, more than 20 GB", *total as f64 / 1e9),
            Outcome::Failed(e) => n333_modkit::errln!("upload failed: {e}"),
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

pub(crate) fn refusal(code: u8) -> &'static str {
    match code {
        n333_msg::REFUSED_PEER | n333_msg::REFUSED_SOURCE | n333_msg::REFUSED_NODE => "its share for this epoch is used",
        n333_msg::REFUSED_OFF => "it does not serve",
        n333_msg::REFUSED_NO_IDENTITY => "no identity shown",
        n333_msg::REFUSED_NO_FILE => "it has no such file now",
        n333_msg::REFUSED_NO_WINDOW => "it does not keep that window",
        _ => "unknown reason",
    }
}

/// Takes the snapshot `from` (a directory, `bucket`, or a bucket's public
/// address) into the archive's directory; the node is at `epoch`.
async fn take_snapshot(from: &str, opts: &Opts, bucket: Option<&Bucket>, epoch: u64) -> Result<Archive, String> {
    let dir_src;
    let bucket_src;
    let public;
    if from == "network" {
        return Err("the snapshot over 333 is not taken yet".into());
    }
    let src: &dyn Source = if from == "bucket" {
        let b: &dyn Store = bucket.ok_or("no bucket set")?;
        bucket_src = BucketSource { store: b, epoch: newest(b)? };
        &bucket_src
    } else if from.starts_with("https://") || from.starts_with("http://") {
        public = Public::new(from)?;
        let at = newest_at(&public, epoch).map_err(|e| format!("{from}: {e}"))?;
        bucket_src = BucketSource { store: &public, epoch: at };
        &bucket_src
    } else {
        dir_src = DirSource(PathBuf::from(from));
        &dir_src
    };
    let by = src.get(MANIFEST).ok().and_then(|b| peek_manifest(&b)).as_ref().and_then(archiver_of);
    let keys = node::keys(&opts.node, by.into_iter().chain(opts.trust)).await;
    let (a, m) = import(src, &opts.dir, opts.trust.as_ref(), &keys).map_err(|e| format!("snapshot refused: {e}"))?;
    n333_modkit::errln!("snapshot taken from {from}: {} identities, {} files checked, complete through epoch {}", a.ids.len(), m.files.len(), m.epoch);
    Ok(a)
}

/// A random order, so no node is always asked first.
pub(crate) fn shuffle<T>(v: &mut [T]) {
    for i in (1..v.len()).rev() {
        let mut b = [0u8; 8];
        let _ = getrandom::fill(&mut b);
        let j = usize::try_from(u64::from_le_bytes(b) % (i as u64 + 1)).unwrap_or(0);
        v.swap(i, j);
    }
}
