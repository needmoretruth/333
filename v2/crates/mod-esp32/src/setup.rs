//! What the computer makes for a board and puts in over the cable: the
//! network it is on, its identity, and its address records signed ahead.
//!
//! The identity is made here, as `333-nano` makes one: a board would take
//! minutes to derive the key and build the presence chain in software, the
//! computer a second (design 6.2). The seed stays in the computer's home too
//! (the module's folder), so that the computer can sign the board's next
//! address records later (`records`).

use crate::cable::Cable;
use n333_crypto::{Seed, domain};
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

pub(crate) fn other(what: String) -> io::Error {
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

/// Makes a board identity in epoch `epoch`, in the suite the network runs on
/// then under `switch`; keeps its seed in `dir`.
///
/// # Errors
/// When the seed cannot be kept.
pub(crate) fn make_identity(dir: &Path, epoch: u64, switch: Option<n333_engine::Switch>) -> io::Result<(Local, Vec<u8>, Secret)> {
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| other(e.to_string()))?;
    let suite = n333_engine::Switch::suite_at(switch, epoch);
    let (local, marks) = Local::create_in(Seed::from_bytes(seed), epoch, HEIGHT, suite).ok_or_else(|| other("no identity".into()))?;
    let secret = Secret { seed, key: local.key().to_bytes().to_vec(), inception: local.inception.to_bytes().to_vec() };
    std::fs::create_dir_all(dir)?;
    let file = seed_file(dir, &local.id);
    // Made private from the start, on every system, so the seed is never readable by others.
    std::io::Write::write_all(&mut n333_modkit::os::create_private(&file)?, &[&seed[..], &secret.inception].concat())?;
    Ok((local, marks, secret))
}

/// Where the computer keeps the documents a board identity's crossings made
/// since the one its seed file holds.
fn docs_file(dir: &Path, id: &Identity) -> PathBuf {
    dir.join(format!("board-{}.docs", id.text()))
}

/// Where the computer notes that it made the crossings of a board identity.
fn crossed_file(dir: &Path, id: &Identity) -> PathBuf {
    dir.join(format!("board-{}.crossed", id.text()))
}

fn docs(dir: &Path, id: &Identity) -> Vec<Vec<u8>> {
    std::fs::read(docs_file(dir, id)).ok().and_then(|b| postcard::from_bytes(&b).ok()).unwrap_or_default()
}

/// The identity of a board this computer made, from its kept seed, under the
/// documents its crossings made since.
///
/// # Errors
/// When the seed is not here.
pub(crate) fn kept_identity(dir: &Path, id: &Identity) -> io::Result<Local> {
    let bytes = std::fs::read(seed_file(dir, id))?;
    let (seed, inc) = bytes.split_at_checked(32).ok_or_else(|| other("seed file too short".into()))?;
    let seed: [u8; 32] = seed.try_into().map_err(|_| other("seed file".into()))?;
    let inc = Inception::from_bytes(inc).ok_or_else(|| other("seed file".into()))?;
    let mut local = Local::open(Seed::from_bytes(seed), inc).ok_or_else(|| other("seed file of another identity".into()))?;
    for doc in docs(dir, id) {
        let doc = Inception::from_bytes(&doc).ok_or_else(|| other("documents file".into()))?;
        local = local.reopen(doc).ok_or_else(|| other("a document the seed does not open".into()))?;
    }
    (local.id == *id).then_some(local).ok_or_else(|| other("seed file of another identity".into()))
}

/// Keeps board identity `next`, which `from` crosses to: its seed file (the
/// same first seed and document) and the documents walked to it.
///
/// # Errors
/// When the files cannot be written.
pub(crate) fn keep_crossed(dir: &Path, from: &Identity, next: &Local) -> io::Result<()> {
    let seed = std::fs::read(seed_file(dir, from))?;
    std::io::Write::write_all(&mut n333_modkit::os::create_private(&seed_file(dir, &next.id))?, &seed)?;
    let mut walked = docs(dir, from);
    walked.push(next.inception.to_bytes().to_vec());
    std::fs::write(docs_file(dir, &next.id), postcard::to_allocvec(&walked).map_err(|e| other(e.to_string()))?)?;
    std::fs::write(crossed_file(dir, from), next.id.text())
}

/// Whether the computer made the crossings of board identity `id` already.
#[must_use]
pub(crate) fn crossed(dir: &Path, id: &Identity) -> bool {
    crossed_file(dir, id).exists()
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
/// records signed ahead; returns the identity. Under a switch the node names,
/// the crossing follows (`crate::cross`).
///
/// # Errors
/// When the board refuses a part or does not answer.
pub(crate) fn setup(cable: &mut Cable, dir: &Path, network: &Network, count: u64, switch: Option<n333_engine::Switch>) -> io::Result<Identity> {
    let epoch = epoch_at(unix_now(), network.net);
    let (local, marks, secret) = make_identity(dir, epoch, switch)?;
    println!("Made the board's identity {}.", local.id.text());
    // A new identity starts on an empty board: nothing of an earlier one stays.
    println!("Emptying the board...");
    cable.forget()?;
    say(cable.put(NETWORK, &bytes(network)?)?);
    say(cable.put(IDENTITY, &bytes(&secret)?)?);
    say(cable.put(&Local::chain_key(&local.id, 0), &marks)?);
    // Before a switch, the name runs only until it: the crossing brings the next one's.
    let count = switch.filter(|s| s.suite != local.suite()).map_or(count, |s| count.min(s.epoch.saturating_sub(epoch).div_ceil(AHEAD)).max(1));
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

pub(crate) fn say(what: String) {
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

    /// A board's identity the computer crossed opens again under each new
    /// name from the first seed and the documents kept beside it, so the
    /// computer signs the new name's records later; a document of version 1
    /// moves first, then crosses.
    #[test]
    fn a_board_identity_crossed_here_opens_again_under_its_new_names() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("n333-esp32-cross-{}", std::process::id()));
        let switch = n333_engine::Switch { epoch: 110, suite: n333_crypto::Suite::Two };
        let genesis = Identity([9; 32]);
        for v1 in [false, true] {
            let seed = Seed::from_bytes([if v1 { 5 } else { 6 }; 32]);
            let (local, _) = if v1 { Local::create_v1(seed.clone(), 100, 4) } else { Local::create(seed.clone(), 100, 4) }.ok_or("identity")?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(seed_file(&dir, &local.id), [&seed.as_bytes()[..], &local.inception.to_bytes()].concat()).map_err(|e| e.to_string())?;
            let made = n333_zero::crossing::steps(&local, switch, &genesis, 100, 1, &mut n333_engine::deterministic, &mut |_, _, _| None).ok_or("steps")?;
            assert_eq!(made.len(), if v1 { 2 } else { 1 });
            let mut from = local.id;
            for (_, next, _) in &made {
                keep_crossed(&dir, &from, next).map_err(|e| e.to_string())?;
                assert!(crossed(&dir, &from));
                let again = kept_identity(&dir, &next.id).map_err(|e| e.to_string())?;
                assert_eq!((again.id, again.suite()), (next.id, next.suite()));
                from = next.id;
            }
            assert_eq!(kept_identity(&dir, &from).map_err(|e| e.to_string())?.suite(), switch.suite);
            assert!(!crossed(&dir, &from), "the newest name is not crossed yet");
        }
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
    }
}
