//! What the computer makes for a board and puts in over the cable: the
//! network it is on, its identity, and its address records signed ahead.
//!
//! The identity is made here, as `333-nano` makes one: a board would take
//! minutes to derive the key and build the presence chain in software, the
//! computer a second (design 6.2). The seed stays in the computer's home too
//! (the module's folder), so that the computer can sign the board's next
//! address records later (`records`).

use crate::cable::Cable;
use n333_crypto::{SecretKey, Seed, domain};
use n333_engine::{Local, Platform as _};
use n333_msg::{Address, bound, seal};
use n333_rules::{BASE_RULE, epoch_at};
use n333_wire::{Identity, Inception, encode};
use n333_zero::board::AHEAD;
use n333_zero::settings::{Contact, IDENTITY, NETWORK, Network, Secret, TIME, Via, WATCH, WIFI, Wifi};
use std::io;
use std::path::{Path, PathBuf};

/// Batch height of a board's identity, as the desktop's (2^20 epochs a batch: a
/// board never needs a second one).
const HEIGHT: u8 = 20;

fn other(what: String) -> io::Error {
    io::Error::other(what)
}

/// Unix seconds now.
#[must_use]
pub(crate) fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The network a board joins: the one of the running node at `home`, with
/// that node as its first contact.
///
/// # Errors
/// When the node is not running or has no address others can dial.
pub(crate) fn network_of(home: &Path, watch: u16, via: Via) -> io::Result<Network> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build()?;
    let control = n333_run_std::Home::new(home.to_path_buf()).control();
    let status = rt.block_on(n333_run_std::control::request(&control, "status")).ok_or_else(|| other(format!("no node runs at {}", home.display())))?;
    let get = |key: &str| status.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).map(str::trim);
    let net = get("net").and_then(|n| n.parse().ok()).ok_or_else(|| other("the node said no epoch length".into()))?;
    let genesis = get("genesis").and_then(Identity::parse).ok_or_else(|| other("the node is on no network yet".into()))?;
    let addr = get("address").filter(|a| *a != "-").ok_or_else(|| other("the node has no address a board can dial (--listen)".into()))?;
    // The node's first identity is the one its Hello shows.
    let first = n333_run_std::Home::new(home.to_path_buf()).identities()?.into_iter().next();
    let id = first.map(|(_, inc)| inc.identity()).ok_or_else(|| other("the node has no identity".into()))?;
    Ok(Network { net, genesis: genesis.0, contacts: vec![Contact { addr: addr.to_string(), id: id.0 }], via, watch: if watch == 0 { WATCH } else { watch } })
}

/// Where the computer keeps a board identity's seed.
fn seed_file(dir: &Path, id: &Identity) -> PathBuf {
    dir.join(format!("board-{}.seed", id.text()))
}

/// Makes a board identity in epoch `epoch`; keeps its seed in `dir`.
///
/// # Errors
/// When the seed cannot be kept.
pub(crate) fn make_identity(dir: &Path, epoch: u64) -> io::Result<(Local, Vec<u8>, Secret)> {
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| other(e.to_string()))?;
    let (local, marks) = Local::create(Seed::from_bytes(seed), epoch, HEIGHT).ok_or_else(|| other("no identity".into()))?;
    let key = SecretKey::derive(local.seed(), 0);
    let secret = Secret { seed, key: key.to_bytes().to_vec(), inception: local.inception.to_bytes().to_vec() };
    std::fs::create_dir_all(dir)?;
    let file = seed_file(dir, &local.id);
    // Made private from the start, on every system, so the seed is never readable by others.
    std::io::Write::write_all(&mut n333_modkit::os::create_private(&file)?, &[&seed[..], &secret.inception].concat())?;
    Ok((local, marks, secret))
}

/// The identity of a board this computer made, from its kept seed.
///
/// # Errors
/// When the seed is not here.
pub(crate) fn kept_identity(dir: &Path, id: &Identity) -> io::Result<Local> {
    let bytes = std::fs::read(seed_file(dir, id))?;
    let (seed, inc) = bytes.split_at_checked(32).ok_or_else(|| other("seed file too short".into()))?;
    let seed: [u8; 32] = seed.try_into().map_err(|_| other("seed file".into()))?;
    let inc = Inception::from_bytes(inc).ok_or_else(|| other("seed file".into()))?;
    Local::open(Seed::from_bytes(seed), inc).ok_or_else(|| other("seed file of another identity".into()))
}

/// `count` address records of `local` for the network of `genesis`, signed
/// for epochs `from`, `from + AHEAD`, ...
///
/// # Errors
/// When signing fails.
pub(crate) fn records(local: &Local, genesis: &Identity, from: u64, count: u64) -> io::Result<Vec<Vec<u8>>> {
    let dom = bound(domain::REC_ADDR, genesis);
    let inception = local.inception.to_bytes().to_vec();
    let mut platform = n333_run_std::OsPlatform::default();
    (0..count)
        .map(|k| {
            let a = Address { rule: BASE_RULE, epoch: from + k * AHEAD, inception: inception.clone(), addr: None, key: None, only: false, offers: Vec::new() };
            let signed = seal(&a, |body| platform.sign(local.key(), &dom, body));
            if signed.scheme == 0 { Err(other("signing failed".into())) } else { Ok(encode(&signed)) }
        })
        .collect()
}

/// Empties the board and puts a new identity and the network into it, with `count` address
/// records signed ahead; returns the identity.
///
/// # Errors
/// When the board refuses a part or does not answer.
pub(crate) fn setup(cable: &mut Cable, dir: &Path, network: &Network, count: u64) -> io::Result<Identity> {
    let epoch = epoch_at(unix_now(), network.net);
    let (local, marks, secret) = make_identity(dir, epoch)?;
    println!("Made the board's identity {}.", local.id.text());
    // A new identity starts on an empty board: nothing of an earlier one stays.
    println!("Emptying the board...");
    cable.forget()?;
    say(cable.put(NETWORK, &bytes(network)?)?);
    say(cable.put(IDENTITY, &bytes(&secret)?)?);
    say(cable.put(&Local::chain_key(&local.id, 0), &marks)?);
    put_records(cable, &local, &Identity(network.genesis), epoch, count)?;
    Ok(local.id)
}

/// Signs and puts `count` address records of `local` from epoch `from`.
///
/// # Errors
/// When signing fails or the board refuses one.
pub(crate) fn put_records(cable: &mut Cable, local: &Local, genesis: &Identity, from: u64, count: u64) -> io::Result<()> {
    println!("Signing {count} address records for epochs {from} to {}...", from + count.saturating_sub(1) * AHEAD);
    for r in records(local, genesis, from, count)? {
        say(cable.put("signed", &r)?);
    }
    Ok(())
}

/// The Wi-Fi to put in: from `file` (its name on the first line, its password
/// on the second, nothing for an open one), else from `N333_WIFI_SSID` and
/// `N333_WIFI_PASSWORD`; with the time servers `time` (the NTP pool when none).
///
/// # Errors
/// When neither names a Wi-Fi, or the file cannot be read.
pub(crate) fn wifi_given(file: Option<&Path>, time: &[String]) -> Result<Wifi, String> {
    let (ssid, password) = match file {
        Some(f) => {
            let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
            let mut lines = text.lines();
            (lines.next().unwrap_or_default().to_string(), lines.next().unwrap_or_default().to_string())
        }
        None => {
            let get = |k: &str| std::env::var(k).unwrap_or_default();
            (get("N333_WIFI_SSID"), get("N333_WIFI_PASSWORD"))
        }
    };
    if ssid.is_empty() {
        return Err("no Wi-Fi named: give --from FILE (name, then password) or set N333_WIFI_SSID".into());
    }
    let time = if time.is_empty() { vec![TIME.to_string()] } else { time.to_vec() };
    Ok(Wifi { ssid, password, time })
}

/// Puts the Wi-Fi in.
///
/// # Errors
/// When the board refuses it.
pub(crate) fn wifi(cable: &mut Cable, wifi: &Wifi) -> io::Result<()> {
    say(cable.put(WIFI, &bytes(wifi)?)?);
    Ok(())
}

fn say(what: String) {
    println!("  board: {what}");
}

/// The postcard bytes of a part of the settings.
fn bytes<T: serde::Serialize>(part: &T) -> io::Result<Vec<u8>> {
    postcard::to_allocvec(part).map_err(|e| other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_wire::{Signed, decode};

    /// The board cannot sign: what the computer signs for it must be what the
    /// network checks, an address record of the board bound to the network, one
    /// for each epoch it will be due in.
    #[test]
    fn records_signed_here_verify_for_the_network_and_their_epochs() -> Result<(), String> {
        let (local, _) = Local::create(Seed::from_bytes([7; 32]), 100, 4).ok_or("identity")?;
        let genesis = Identity([9; 32]);
        let got = records(&local, &genesis, 100, 2).map_err(|e| e.to_string())?;
        for (k, bytes) in (0u64..).zip(&got) {
            let s: Signed = decode(bytes).map_err(|e| format!("{e:?}"))?;
            let a: Address = decode(&s.body).map_err(|e| format!("{e:?}"))?;
            assert_eq!(a.epoch, 100 + k * AHEAD);
            assert!(n333_crypto::verify(&local.inception.key, &bound(domain::REC_ADDR, &genesis), &s.body, s.scheme, &s.signature).is_ok());
            assert!(n333_crypto::verify(&local.inception.key, &bound(domain::REC_ADDR, &Identity([8; 32])), &s.body, s.scheme, &s.signature).is_err());
        }
        Ok(())
    }
}
