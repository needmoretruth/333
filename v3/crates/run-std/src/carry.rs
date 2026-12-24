//! Connections the module `mail` carries letters over (spec/messages.md section 2).
//!
//! The module opens no network socket. A connection another node opened with a
//! Carry frame instead of a Hello is handed to it, frame by frame, over its own
//! socket; to reach a node it asks the local API for `carry IDENTITY`, with that
//! node's address record when another node told it, and the node dials as it dials
//! everybody (its address record's address and key, its door, the way the user chose). So whatever keeps the node to Tor or a VPN
//! keeps the letters to it, and they end with the node's own connections when
//! that way changes.

use crate::net::{Open, write_out};
use crate::seal::{self, Encrypt, Sealing, static_key};
use crate::socks::{self, Via};
use n333_engine::Seal;
use n333_modkit::os::control_path;
use n333_wire::{Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::watch;

/// The module that carries; it is ready when its State says so.
pub const MODULE: &str = "mail";

/// The largest Carry frame.
pub const CARRY_MAX: usize = 131_072;

/// How long a carried connection may be silent.
const IDLE: Duration = Duration::from_secs(60);

/// The most carried connections taken at once, from one address, and dialled.
const TAKEN: usize = 16;
const TAKEN_FROM_ONE: usize = 4;
const DIALLED: usize = 8;

/// The key dialled connections are counted under (no address hashes to it:
/// `crate::serving::source_of` gives odd numbers or 0).
const OURS: u64 = 2;

/// The folder in the module's own where it takes the connections this node took.
#[must_use]
pub fn inbox(module_dir: &Path) -> PathBuf {
    module_dir.join("in")
}

/// Whom a request names: an identity, and its address record when one follows it
/// in hex.
pub(crate) fn whom(words: &str) -> Option<(Identity, Option<Vec<u8>>)> {
    match words.split_once(' ') {
        Some((id, record)) => Some((Identity::parse(id)?, Some(n333_wire::hex::decode(record).filter(|r| r.len() <= CARRY_MAX)?))),
        None => Some((Identity::parse(words)?, None)),
    }
}

/// How many carried connections are open, by the number of the address they came from.
type Counts = Arc<Mutex<BTreeMap<u64, usize>>>;

/// One open carried connection in [`Counts`].
struct Place(Counts, u64);

impl Place {
    /// A place for one more, if there is room.
    fn take(counts: &Counts, source: u64) -> Option<Self> {
        let mut c = counts.lock().unwrap_or_else(PoisonError::into_inner);
        let ours = c.get(&OURS).copied().unwrap_or(0);
        let taken = c.values().sum::<usize>() - ours;
        // Behind an onion service every address is the same one (0).
        let one = if source == 0 { TAKEN } else { TAKEN_FROM_ONE };
        let room = if source == OURS { ours < DIALLED } else { taken < TAKEN && c.get(&source).copied().unwrap_or(0) < one };
        room.then(|| {
            *c.entry(source).or_default() += 1;
            Self(counts.clone(), source)
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut c = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = c.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                c.remove(&self.1);
            }
        }
    }
}

/// The carried connections of a running node.
pub(crate) struct Carry {
    /// Where the module takes them.
    inbox: PathBuf,
    counts: Counts,
    /// Ends every one of them.
    ends: watch::Sender<()>,
}

/// A connection the local API may open for the module: all that dialling needs.
pub(crate) struct Lent {
    addr: String,
    seal: Seal,
    door: Option<Identity>,
    via: Via,
    ends: watch::Receiver<()>,
    _place: Place,
}

impl std::fmt::Debug for Lent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lent")
    }
}

impl Carry {
    /// For the module whose folder is `module_dir`.
    pub(crate) fn new(module_dir: &Path) -> Self {
        Self { inbox: control_path(&inbox(module_dir)), counts: Counts::default(), ends: watch::Sender::new(()) }
    }

    /// Hands a connection this node took to the module, when it is sealed, the
    /// module runs and there is room; `source` is the number of the address it came from.
    pub(crate) fn take(&self, open: Open, source: u64) {
        let Some(place) = Place::take(&self.counts, source).filter(|_| open.sealed) else {
            return;
        };
        let (path, ends) = (self.inbox.clone(), self.ends.subscribe());
        tokio::spawn(async move {
            let _place = place;
            if let Some(mut local) = crate::control::connect(&path).await
                && local.write_all(format!("from {source}\n").as_bytes()).await.is_ok()
            {
                bridge(open, local, ends).await;
            }
        });
    }

    /// What dialling `way` (an identity's address, seal and door) goes by.
    pub(crate) fn lend(&self, way: Option<(String, Seal, Option<Identity>)>, via: Via) -> Option<Lent> {
        let (addr, seal, door) = way?;
        if via == Via::Down {
            return None;
        }
        Place::take(&self.counts, OURS).map(|p| Lent { addr, seal, door, via, ends: self.ends.subscribe(), _place: p })
    }

    /// Ends every carried connection: the node goes another way now.
    pub(crate) fn end(&self) {
        let _ = self.ends.send(());
    }
}

/// Dials what was lent, always sealed. Nothing links it to another connection
/// of this node: no ticket of an earlier one is used or kept, no Hello goes on
/// it, and through Tor it has a circuit of its own.
async fn dial(lent: &Lent) -> Option<Open> {
    let apart = Sealing::new(Encrypt::Only, static_key(None));
    let link = match (lent.via, lent.door) {
        (Via::Direct, Some(id)) => crate::punch::through(&lent.addr, id, lent.seal, &apart).await,
        (_, Some(_)) => None,
        (via, None) => {
            let mut own = [0u8; 16];
            getrandom::fill(&mut own).ok()?;
            let stream = socks::connect_apart(via, &lent.addr, &n333_wire::hex::encode(&own)).await.ok()?;
            seal::dial_on(stream, &lent.addr, lent.seal, &apart).await
        }
    };
    link.filter(|l| l.session.is_some()).map(Open::from)
}

/// Answers `carry IDENTITY` on `local`: dials, says whether it did, and passes
/// frames both ways until either side ends.
pub(crate) async fn serve<S: AsyncRead + AsyncWrite + Unpin>(mut local: S, lent: Option<Lent>) {
    let open = match &lent {
        Some(l) => {
            let mut ends = l.ends.clone();
            tokio::select! {
                biased;
                _ = ends.changed() => None,
                o = dial(l) => o,
            }
        }
        None => None,
    };
    let said = if open.is_some() { "carry ok" } else { "carry none" };
    if local.write_all(format!("{}\n{said}\n", crate::control::API_VERSION).as_bytes()).await.is_ok()
        && let (Some(open), Some(l)) = (open, &lent)
    {
        bridge(open, local, l.ends.clone()).await;
    } else {
        let _ = local.shutdown().await;
    }
}

/// One frame from the module.
async fn read_local<R: AsyncRead + Unpin>(r: &mut R) -> io::Result<Frame> {
    let mut prefix = [0u8; LENGTH_LEN];
    r.read_exact(&mut prefix).await?;
    let n = frame_length(prefix).filter(|n| *n <= CARRY_MAX).ok_or(io::ErrorKind::InvalidData)?;
    let mut body = vec![0u8; n];
    r.read_exact(&mut body).await?;
    Frame::from_bytes(body).filter(is_carry).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// Whether `f` is of the one kind a carried connection has.
pub(crate) const fn is_carry(f: &Frame) -> bool {
    f.kind == Kind::Carry.number()
}

/// Passes Carry frames between the connection and the module, one at a time each
/// way, so neither side's haste fills this node's memory.
async fn bridge<S: AsyncRead + AsyncWrite>(open: Open, local: S, mut ends: watch::Receiver<()>) {
    let Open { mut source, mut w, mut sealer, first, .. } = open;
    let (mut from_module, mut to_module) = tokio::io::split(local);
    let inward = async {
        if let Some(f) = first {
            to_module.write_all(&f.to_bytes()).await?;
        }
        loop {
            let f = source.read_frame(CARRY_MAX, IDLE).await?;
            if !is_carry(&f) {
                return io::Result::<()>::Err(io::ErrorKind::InvalidData.into());
            }
            to_module.write_all(&f.to_bytes()).await?;
        }
    };
    let outward = async {
        loop {
            let f = read_local(&mut from_module).await?;
            write_out(&mut w, sealer.as_mut(), &f.to_bytes()).await?;
        }
        #[allow(unreachable_code, reason = "the type of the loop's error")]
        io::Result::<()>::Ok(())
    };
    tokio::select! {
        biased;
        _ = ends.changed() => {}
        _ = inward => {}
        _ = outward => {}
    }
    let _ = w.shutdown().await;
    let _ = to_module.shutdown().await;
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn one_address_takes_four_places_and_all_sixteen() {
        let counts = Counts::default();
        let mut held: Vec<Place> = (0..4).map(|_| Place::take(&counts, 11).unwrap()).collect();
        assert!(Place::take(&counts, 11).is_none(), "four from one address");
        held.extend((0..12).map(|i| Place::take(&counts, 101 + 2 * i).unwrap()));
        assert!(Place::take(&counts, 999).is_none(), "sixteen in all");
        let ours: Vec<Place> = (0..DIALLED).map(|_| Place::take(&counts, OURS).unwrap()).collect();
        assert!(Place::take(&counts, OURS).is_none(), "dialled ones have their own room");
        drop(held);
        assert!((0..TAKEN).map(|_| Place::take(&counts, 0)).collect::<Option<Vec<_>>>().is_some(), "an onion service's callers share one number");
        drop(ours);
        assert!(counts.lock().unwrap().is_empty());
    }
}
