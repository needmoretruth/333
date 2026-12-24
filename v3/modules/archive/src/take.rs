//! Snapshots over 333 (spec/archive.md): a full archive publishes its snapshot
//! beside its node, which offers it in its address record and serves it a part
//! at a time within its shares; another archive takes it from there, from one
//! archive or several, over as many epochs as the shares need, and checks it
//! whole before it continues on its own. No bucket is involved.

use crate::fetch::{Failure, Me, next_of, send, session};
use crate::format::{ChainFile, get};
use crate::node::{self, Server};
use crate::run::{Opts, mb, refusal, short};
use crate::seal::Signer;
use crate::snapshot::{DirSource, Keys, MANIFEST, Manifest, archiver_of, import, open_manifest, peek_manifest, signed_by, trusted};
use crate::store::Archive;
use n333_msg::{PART_BYTES, Part, SERVED, Take};
use n333_run_std::socks::Via;
use n333_wire::Identity;
use n333_wire::Kind;
use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::Path;
use tokio::net::TcpStream;

use crate::format::CHAIN;

/// Where a snapshot being taken gathers, in the archive's directory.
pub(crate) const TAKING: &str = "taking";

/// Where the node offers what its archive published, in the node's home.
const PUBLISHED: &str = "snapshot";

/// The fewest epochs a published snapshot stays as it is.
const HOLD: u64 = 4;

/// Bytes one asker may take from one node in an epoch (the engine's
/// `SERVE_PEER`): a published snapshot stays at least twice as long as one
/// asker needs to take it whole at that share.
const PEER_SHARE: u64 = 1 << 20;

/// Epochs a snapshot of `bytes` stays published.
pub(crate) fn hold(bytes: u64) -> u64 {
    HOLD.max(2 * bytes.div_ceil(PEER_SHARE))
}

/// Publishes the snapshot in `dir` (its manifest written) beside the node in
/// `node`: links to the files, so the archive writing on does not change what
/// is offered, then `offer` with the epochs it covers. Replaces the one before
/// whole, so an asker never sees half of each.
pub(crate) fn publish(dir: &Path, node: &Path, m: &Manifest, covers: u32) -> Result<(), String> {
    // Named by process, so two archives beside one node never build in one place.
    let id = std::process::id();
    let (new, live, old) = (node.join(format!("snapshot.new-{id}")), node.join(PUBLISHED), node.join(format!("snapshot.old-{id}")));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    for name in m.files.iter().map(|f| f.name.as_str()).chain([MANIFEST]) {
        let (from, to) = (dir.join(name), new.join(name));
        if std::fs::hard_link(&from, &to).is_err() {
            std::fs::copy(&from, &to).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    std::fs::write(new.join("offer"), format!("{covers}\n")).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&old);
    match std::fs::rename(&live, &old) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    std::fs::rename(&new, &live).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Why a try at taking stopped.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The server did not answer or broke the protocol.
    Failed(Failure),
    /// The server published a newer snapshot: start over from its manifest.
    Changed,
    /// The snapshot is not of the archive trusted (why).
    Untrusted(String),
}

/// The whole file `name` as one server has it now, a part at a time, appended
/// to `out` from `from`. Returns the file's length.
async fn take_file(s: &mut TcpStream, name: &str, from: u64, out: &mut dyn std::io::Write, want: Option<u64>) -> Result<u64, Stop> {
    let mut offset = from;
    loop {
        send(s, Kind::Take, &Take { name: name.into(), offset }).await.map_err(Stop::Failed)?;
        let p: Part = next_of(s, Kind::Part).await.map_err(Stop::Failed)?.read().map_err(|_| Stop::Failed(Failure::Broken))?;
        if p.refused != SERVED {
            return Err(Stop::Failed(Failure::Refused(p.refused)));
        }
        if want.is_some_and(|w| w != p.total) || offset + p.bytes.len() as u64 > p.total || p.bytes.len() > PART_BYTES as usize {
            return Err(Stop::Changed);
        }
        out.write_all(&p.bytes).map_err(|_| Stop::Failed(Failure::Broken))?;
        offset += p.bytes.len() as u64;
        if offset == p.total {
            return Ok(p.total);
        }
        if p.bytes.is_empty() {
            return Err(Stop::Changed);
        }
    }
}

/// One try at the snapshot of `server` into `staging`: its manifest, then
/// each file from where the last try stopped, the chain first: whether the
/// archive trusted signed it decides whether the rest is worth taking. Files
/// the manifest no longer matches are dropped. `Ok(true)` once every file is
/// whole and matches.
pub(crate) async fn take_from(server: &Server, via: Via, me: Me, signer: &Signer, staging: &Path, trust: Option<&Identity>, node: &Path) -> Result<bool, Stop> {
    let (mut s, _) = session(&server.addr, via, me, signer).await.map_err(Stop::Failed)?;
    let mut bytes = Vec::new();
    take_file(&mut s, MANIFEST, 0, &mut bytes, None).await?;
    let keys = keys_for(node, &bytes, trust).await;
    let m = open_manifest(&bytes, &keys).map_err(|_| Stop::Failed(Failure::Broken))?;
    let _ = std::fs::create_dir_all(staging);
    if std::fs::read(staging.join(MANIFEST)).ok().as_deref() != Some(&bytes[..]) {
        drop_stale(staging, &m);
        std::fs::write(staging.join(MANIFEST), &bytes).map_err(|_| Stop::Failed(Failure::Broken))?;
    }
    let mut files: Vec<_> = m.files.iter().collect();
    files.sort_by_key(|f| f.name != CHAIN);
    for f in files {
        if f.name.contains(['/', '\\', ':']) || f.name.starts_with('.') {
            return Err(Stop::Failed(Failure::Broken));
        }
        let path = staging.join(&f.name);
        let have = std::fs::metadata(&path).map_or(0, |x| x.len());
        if have != f.bytes {
            let mut out = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|_| Stop::Failed(Failure::Broken))?;
            take_file(&mut s, &f.name, have, &mut out, Some(f.bytes)).await?;
            out.flush().map_err(|_| Stop::Failed(Failure::Broken))?;
            if !std::fs::read(&path).is_ok_and(|b| f.matches(&b)) {
                let _ = std::fs::remove_file(&path);
                return Err(Stop::Changed);
            }
        }
        if f.name == CHAIN {
            let signed =
                get::<ChainFile>(staging, CHAIN).ok().flatten().map(|c| signed_by(&c.genesis, &c.heads, &c.signers, &c.sigs, &keys)).unwrap_or_default();
            trusted(&signed, &m, trust).map_err(Stop::Untrusted)?;
        }
    }
    let _ = send(&mut s, Kind::Bye, &n333_msg::Bye).await;
    Ok(true)
}

/// The keys the node knows for the archive the manifest `bytes` names and for
/// the one trusted.
async fn keys_for(node: &Path, bytes: &[u8], trust: Option<&Identity>) -> Keys {
    let by = peek_manifest(bytes).as_ref().and_then(archiver_of);
    node::keys(node, by.into_iter().chain(trust.copied())).await
}

/// Drops the files in `staging` that `m` lists otherwise, or not at all: what
/// is left are parts of files still offered as they were.
fn drop_stale(staging: &Path, m: &Manifest) {
    let Some(old) = std::fs::read(staging.join(MANIFEST)).ok().and_then(|b| peek_manifest(&b)) else { return };
    for f in &old.files {
        if !m.files.contains(f) {
            let _ = std::fs::remove_file(staging.join(&f.name));
        }
    }
}

/// Bytes of the snapshot gathered in `staging`, and in all, by its manifest.
pub(crate) fn progress(staging: &Path) -> (u64, u64) {
    let Some(m) = std::fs::read(staging.join(MANIFEST)).ok().and_then(|b| peek_manifest(&b)) else {
        return (0, 0);
    };
    let have = m.files.iter().map(|f| std::fs::metadata(staging.join(&f.name)).map_or(0, |x| x.len()).min(f.bytes)).sum();
    (have, m.files.iter().map(|f| f.bytes).sum())
}

/// Checks a whole snapshot taken into `staging` as any snapshot ([`import`])
/// and lets the staging directory go either way.
async fn import_taken(o: &Opts, staging: &std::path::Path) -> Result<(Archive, Manifest), String> {
    let keys = keys_for(&o.node, &std::fs::read(staging.join(MANIFEST)).unwrap_or_default(), o.trust.as_ref()).await;
    let taken = import(&DirSource(staging.to_path_buf()), &o.dir, o.trust.as_ref(), &keys);
    let _ = std::fs::remove_dir_all(staging);
    taken
}

/// Takes a snapshot over 333 into the archive's directory: each epoch it tries
/// the archives its node knows to offer one, the trusted one first, until one is
/// whole; then checks it as any snapshot ([`import`]).
pub(crate) async fn over_333(o: &Opts) -> Result<(Archive, Manifest), String> {
    let signer = Signer(node::identity(&o.node).await.ok_or("the node has no name")?);
    let staging = o.dir.join(TAKING);
    let (mut last, mut refused) = (None, BTreeSet::<Identity>::new());
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let Some((st, genesis)) = node::status(&o.node).await.and_then(|s| Some((s.clone(), s.genesis?))) else { continue };
        if last == Some(st.epoch) {
            continue;
        }
        last = Some(st.epoch);
        let me = Me { net: st.net, genesis, identity: signer.0.id, epoch: st.epoch };
        let mut servers = node::servers(&o.node, "snapshot").await;
        servers.retain(|s| !refused.contains(&s.id));
        // The archive trusted first, then the one that reaches back furthest.
        servers.sort_by_key(|s| (Some(s.id) != o.trust, std::cmp::Reverse(s.epochs)));
        if servers.is_empty() {
            n333_modkit::errln!("no archive offers a snapshot yet; asking again next epoch");
        }
        for s in &servers {
            match take_from(s, st.via, me, &signer, &staging, o.trust.as_ref(), &o.node).await {
                Ok(_) => match import_taken(o, &staging).await {
                    Ok(taken) => return Ok(taken),
                    Err(e) => {
                        n333_modkit::errln!("snapshot of {} refused: {e}", short(&s.id));
                        refused.insert(s.id);
                    }
                },
                Err(Stop::Failed(Failure::Refused(code))) => n333_modkit::errln!("server {} refused ({})", short(&s.id), refusal(code)),
                Err(Stop::Failed(_)) => n333_modkit::errln!("server {} did not answer; asking others", short(&s.id)),
                Err(Stop::Changed) => n333_modkit::errln!("server {} offers a newer snapshot; taking that", short(&s.id)),
                Err(Stop::Untrusted(e)) => {
                    n333_modkit::errln!("snapshot of {} refused: {e}", short(&s.id));
                    refused.insert(s.id);
                    let _ = std::fs::remove_dir_all(&staging);
                }
            }
        }
        let (have, total) = progress(&staging);
        if total > 0 {
            n333_modkit::errln!("taking the snapshot: {} of {}", mb(have), mb(total));
        }
    }
}
