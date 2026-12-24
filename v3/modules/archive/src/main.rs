//! `333-mod-archive`: keeps the network's record beside a node, as its own
//! process, so the node's memory stays what it is.
//!
//! The node watches a few thousand identities and serves what it observed of
//! them (spec/archive.md); the archive asks enough serving nodes that each
//! identity is covered by three, and keeps the record: `--half` a summary of
//! each 333-epoch window (D-115), `--full` every bit, every identity document and
//! every newest chain value (D-118), with snapshots others can check and continue
//! from, on a disk, in an S3-compatible bucket, or over 333 from the node beside
//! it, which offers the snapshot to other archives within its serving shares.
//!
//! Beside a node: `333-mod-archive --half|--full --node-home DIR [--dir DIR]
//! [--keep 2y] [--every N] [--from DIR|bucket|network|URL] [--trust IDENTITY]
//! [--bucket ENDPOINT NAME REGION] [--upload]`; `--from` a bucket's public
//! address (`https://...`) takes its newest snapshot with no keys. Bucket keys come from
//! `S3_ACCESS_KEY_ID` and `S3_SECRET_ACCESS_KEY`, or from the file `s3-key`
//! in the archive's directory (key, then secret, one per line). As a module
//! started by its node, the same choices come as settings
//! (`333-nano module set archive mode full`).

#![forbid(unsafe_code)]

#[cfg(all(test, debug_assertions))]
mod broken_tests;
mod fetch;
mod fill;
mod format;
mod node;
mod run;
mod s3;
mod seal;
#[cfg(test)]
mod sizes;
mod snapshot;
mod store;
mod take;
#[cfg(test)]
mod tests;
mod upload;
#[cfg(test)]
mod vectors;

use n333_modkit::Link;
use n333_modkit::link::Order;
use n333_wire::Identity;
use run::{BucketOpts, Opts, Runner};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use store::Mode;

/// Epochs between rounds unless chosen: a third of the window, so every epoch
/// is asked about in about three rounds and one node down in one is no loss.
const EVERY: u64 = 111;

/// How often the archive looks at its node.
const LOOK: Duration = Duration::from_secs(2);

const USAGE: &str = "usage: 333-mod-archive --half|--full --node-home DIR [--dir DIR] [--keep 2y|400d] [--every EPOCHS]\n\
                     \x20      [--from DIR|bucket|network|URL] [--trust IDENTITY] [--bucket ENDPOINT NAME REGION] [--upload]";

/// A keep period: `<n>d` days, `<n>y` years; in seconds.
fn keep(text: &str) -> Option<u64> {
    let (n, unit) = text.split_at(text.len().checked_sub(1)?);
    let n: u64 = n.parse().ok()?;
    match unit {
        "d" => n.checked_mul(86_400),
        "y" => n.checked_mul(31_557_600),
        _ => None,
    }
}

/// The bucket keys, from the environment or the archive's `s3-key` file.
fn keys(dir: &Path) -> Option<(String, String)> {
    if let (Ok(k), Ok(s)) = (std::env::var("S3_ACCESS_KEY_ID"), std::env::var("S3_SECRET_ACCESS_KEY")) {
        return Some((k, s));
    }
    let text = std::fs::read_to_string(dir.join("s3-key")).ok()?;
    let mut lines = text.lines().map(str::trim);
    Some((lines.next()?.to_string(), lines.next()?.to_string()))
}

/// Choices as `(key, value)` pairs, from the command line or a module's Setup.
fn opts(pairs: &[(String, String)]) -> Result<Opts, String> {
    let get = |k: &str| pairs.iter().rev().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
    let mode = match get("mode") {
        Some("full") => Mode::Full,
        Some("half") => Mode::Half,
        _ => return Err(USAGE.into()),
    };
    let node = PathBuf::from(get("node-home").ok_or(USAGE)?);
    let dir = get("dir").map_or_else(|| node.join("archive"), PathBuf::from);
    let bucket = match get("bucket") {
        Some(b) => {
            let mut w = b.split(' ');
            let (endpoint, name, region) = (w.next().ok_or(USAGE)?, w.next().ok_or(USAGE)?, w.next().unwrap_or("auto"));
            let (key, secret) = keys(&dir).ok_or("no bucket keys: set S3_ACCESS_KEY_ID and S3_SECRET_ACCESS_KEY")?;
            Some(BucketOpts { endpoint: endpoint.into(), name: name.into(), region: region.into(), key, secret })
        }
        None => None,
    };
    Ok(Opts {
        mode,
        keep: get("keep").map(|k| keep(k).ok_or(USAGE)).transpose()?,
        every: get("every").map_or(Ok(EVERY), |e| e.parse().map_err(|_| USAGE))?,
        node,
        dir,
        from: get("from").map(String::from),
        trust: get("trust").map(|t| Identity::typed(t).map_err(|_| "--trust: a 333 name is 64 digits, 0 to 9 and a to f, and starts with 333")).transpose()?,
        bucket,
        upload: get("upload") == Some("1"),
    })
}

/// The command line as `(key, value)` pairs.
fn args() -> Result<Vec<(String, String)>, String> {
    let mut it = std::env::args().skip(1);
    let mut out = Vec::new();
    while let Some(w) = it.next() {
        let mut take = |k: &str| it.next().map(|v| (k.to_string(), v)).ok_or_else(|| USAGE.to_string());
        let pair = match w.as_str() {
            "--half" => ("mode".into(), "half".into()),
            "--full" => ("mode".into(), "full".into()),
            "--upload" => ("upload".into(), "1".into()),
            "--node-home" | "--dir" | "--keep" | "--every" | "--from" | "--trust" => take(w.trim_start_matches("--"))?,
            "--bucket" => {
                let parts: Vec<String> = (0..3).filter_map(|_| it.next()).collect();
                ("bucket".into(), parts.join(" "))
            }
            _ => return Err(USAGE.into()),
        };
        out.push(pair);
    }
    Ok(out)
}

/// Looks at the node until it runs and is on a network.
async fn node_status(node: &Path) -> node::Status {
    loop {
        if let Some(s) = node::status(node).await.filter(|s| s.genesis.is_some()) {
            return s;
        }
        tokio::time::sleep(LOOK).await;
    }
}

async fn work(o: Opts) -> Result<(), String> {
    let mut st = node_status(&o.node).await;
    if o.from.as_deref() == Some("network") && !o.dir.join(format::CHAIN).is_file() {
        std::fs::create_dir_all(&o.dir).map_err(|e| format!("{}: {e}", o.dir.display()))?;
        let (a, m) = take::over_333(&o).await?;
        n333_modkit::errln!("snapshot taken over 333: {} identities, {} files checked, complete through epoch {}", a.ids.len(), m.files.len(), m.epoch);
        st = node_status(&o.node).await;
    }
    let node = o.node.clone();
    let mut r = Runner::open(o, &st).await?;
    loop {
        if let Some(st) = node::status(&node).await {
            r.tick(&st).await;
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// Started by a node: the choices come in the Setup, and a Stop ends it.
async fn as_module() -> Result<(), String> {
    let mut link = Link::from_stdio().map_err(|e| e.to_string())?;
    let setup = link.hello("archive", env!("CARGO_PKG_VERSION"), &["archive"]).await.map_err(|e| e.to_string())?;
    let pairs: Vec<(String, String)> = ["mode", "keep", "every", "from", "trust", "bucket", "upload", "node-home"]
        .iter()
        .filter_map(|k| Some((k.to_string(), setup.get(k)?.to_string())))
        .chain(setup.get("home").map(|h| ("dir".to_string(), h.to_string())))
        .collect();
    let o = match opts(&pairs) {
        Ok(o) => o,
        Err(e) => {
            let _ = link.state(&[("ready", "0"), ("problem", "set a mode: 333-nano module set archive mode half")]).await;
            while !matches!(link.order().await, Order::Stop) {}
            return Err(e);
        }
    };
    let _ = link.state(&[("ready", "1")]).await;
    tokio::select! {
        r = work(o) => r,
        () = async { while !matches!(link.order().await, Order::Stop) {} } => Ok(()),
    }
}

fn main() -> ExitCode {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    let standalone = std::env::args().len() > 1;
    let result = if standalone { args().and_then(|a| opts(&a)).and_then(|o| rt.block_on(work(o))) } else { rt.block_on(as_module()) };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{e}");
            ExitCode::FAILURE
        }
    }
}
