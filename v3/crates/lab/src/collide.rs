//! A switch no release names (`n333-lab collide BIN DIR`, spec/stable.md
//! 12.4): nodes `a`, `b` and `c` run a build that names no switch, with SHA-2
//! broken on purpose (`N333_LAB_BROKEN=sha2`, the test forger: it keeps 20
//! bits of every SHA-2 digest, so a collision takes a thousand tries, and
//! signs under any SHA-2 key, as a real break would make both cheap). False
//! proofs of both kinds go to `b`, by the command and raw through its local
//! API: nothing moves. A signature under SHA-2's canary key goes to `c`:
//! every node names the same switch epoch. A true collision named in epoch
//! 1 goes to `b`: it counts from the epoch it came in, so the switch stays
//! where it was rather than coming to the present. Every node crosses its
//! identity to suite 2 at the switch and counts the others under their new
//! names. `e`, first started
//! after the switch on the same build, makes its identity in suite 1 (no
//! release told it of a switch), hears of the proof at its first connection,
//! crosses, and knows the new names only. Three nodes are as few as show a
//! proof passed on beyond the node it reached.

use crate::netns::LAN;
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use crate::switch::{EPOCH, counted, epoch_now, followed, forgotten, network, now_ids, short, shown, until};
use crate::tags::api;
use n333_crypto::Family;
use n333_crypto::Scheme;
use n333_crypto::broken::{FORGED, weakened};
use n333_wire::hex;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// The run; `Err` for a broken lab or a step that did not happen.
///
/// # Errors
/// When the lab is not set up for it, the namespaces or processes cannot be
/// made, or a step fails.
pub(crate) fn collide_run(bin: &str, dir: &Path) -> io::Result<()> {
    if std::env::var("N333_LAB_BROKEN").ok().as_deref() != Some("sha2") {
        return Err(io::Error::other("run with N333_LAB_BROKEN=sha2 and a 333-nano built with --features lab"));
    }
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run);
    run.stop();
    result
}

/// Two inputs whose SHA-256 digests agree in the bits the broken family
/// keeps, by a birthday search.
fn collision() -> Option<(Vec<u8>, Vec<u8>)> {
    let mut seen = BTreeMap::new();
    (0u32..1 << 22).find_map(|n| {
        let input = format!("333 lab collision {n}").into_bytes();
        seen.insert(weakened(Family::Sha2.digest(&input)), input.clone()).map(|other| (other, input))
    })
}

/// The switch node `i` goes by, as its status states it (`EPOCH SUITE`).
fn named(run: &Run, i: usize) -> Option<String> {
    api(&run.home(i), "status")?.lines().find_map(|l| l.strip_prefix("switch ").map(str::to_string))
}

/// The switch each of `nodes` goes by.
fn all_named(run: &Run, nodes: &[usize]) -> Vec<Option<String>> {
    nodes.iter().map(|&i| named(run, i)).collect()
}

/// Two files in the run's folder with `x` and `y`; their paths.
fn files(run: &Run, name: &str, x: &[u8], y: &[u8]) -> io::Result<[String; 2]> {
    let (a, b) = (run.dir.join(format!("{name}-1")), run.dir.join(format!("{name}-2")));
    std::fs::write(&a, x)?;
    std::fs::write(&b, y)?;
    Ok([a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned()])
}

/// False proofs reach `b`: two files of two digests by the command, and the
/// same raw through its local API; a signature that verifies under no canary
/// key by the command, and raw the forger's signature under the canary key of
/// SHAKE, which it cannot forge. Whether no node names a switch an epoch
/// later.
fn false_proofs(run: &Run, b: usize, all: &[usize]) -> io::Result<bool> {
    let [one, two] = files(run, "false", b"one", b"two")?;
    let said = run.nano(None, &run.home(b), &["collision", &one, &two]);
    println!("COLLIDE the command refuses two files of two digests: {}", said.is_err());
    let raw = api(&run.home(b), &format!("collision 1 {} {}", hex::encode(b"one"), hex::encode(b"two"))).unwrap_or_default();
    println!("COLLIDE b's local API answers the same pair: {}", raw.lines().last().unwrap_or("-"));
    let [message, signature] = files(run, "false-canary", b"333 lab canary", b"not a signature")?;
    let said = run.nano(None, &run.home(b), &["canary", &message, &signature]);
    println!("COLLIDE the command refuses a signature that does not verify under a canary key: {}", said.is_err());
    let shake = Scheme::SlhDsaShake256s.number();
    let raw = api(&run.home(b), &format!("forgery {shake} {} {}", hex::encode(b"333"), hex::encode(FORGED))).unwrap_or_default();
    println!("COLLIDE b's local API answers the SHA-2 forger's signature under SHAKE's canary key: {}", raw.lines().last().unwrap_or("-"));
    pause(EPOCH);
    let named = all_named(run, all);
    println!("COLLIDE switches named after the false proofs: {named:?}");
    Ok(named.iter().all(Option::is_none))
}

/// A true collision named in epoch 1 reaches `b` through its local API:
/// whether every node still names `want` (it would name epoch 5, long past,
/// if the proof counted from where it says), and `b` kept it as raised in the
/// epoch it came in.
fn old_collision(run: &Run, b: usize, all: &[usize], want: &str) -> io::Result<bool> {
    let (x, y) = collision().ok_or_else(|| io::Error::other("no collision of the broken SHA-2"))?;
    let came = epoch_now();
    let raw = api(&run.home(b), &format!("collision 1 {} {} 1", hex::encode(&x), hex::encode(&y))).unwrap_or_default();
    println!("COLLIDE b's local API takes a true collision named in epoch 1 (now {came}): {}", raw.lines().last().unwrap_or("-"));
    pause(EPOCH / 2);
    let named = all_named(run, all);
    let log = std::fs::read_to_string(run.home(b).join("log")).unwrap_or_default();
    let kept = log
        .lines()
        .find_map(|l| l.split_once("collides (proof of epoch ").and_then(|(_, r)| r.split_once(", named 1)")).and_then(|(e, _)| e.parse::<u64>().ok()));
    println!("COLLIDE switches named after it: {named:?}; b keeps it as of epoch {kept:?}");
    Ok(named.iter().all(|n| n.as_deref() == Some(want)) && kept.is_some_and(|k| k >= came))
}

fn scene(run: &mut Run) -> io::Result<()> {
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let all = network(run, &base)?;
    let (Some(&a), Some(&b), Some(&c)) = (all.first(), all.get(1), all.get(2)) else {
        return Err(io::Error::other("three nodes"));
    };
    let first: Vec<String> = all.iter().map(|&i| run.id(i)).collect();
    println!("COLLIDE a, b and c count each other {}", shown(until(|| counted(run, &first, &all))));
    let quiet = false_proofs(run, b, &all)?;

    let [message, signature] = files(run, "canary", b"333 lab canary", FORGED)?;
    let raised = epoch_now();
    run.nano(None, &run.home(c), &["canary", &message, &signature])?;
    let want = named(run, c).ok_or_else(|| io::Error::other("c names no switch"))?;
    let switch: u64 = want.split_whitespace().next().and_then(|e| e.parse().ok()).unwrap_or_default();
    println!("COLLIDE c took a signature under SHA-2's canary key in epoch {raised}; it names the switch {want}");
    let same = until(|| all_named(run, &all).iter().all(|n| n.as_deref() == Some(want.as_str())));
    println!("COLLIDE a, b and c name the same switch {want}: {}", shown(same));
    let old = old_collision(run, b, &all, &want)?;

    let crossed = until(|| {
        let now = now_ids(run, &all);
        now.iter().zip(&first).all(|(n, f)| n != f) && counted(run, &now, &all)
    });
    let now = now_ids(run, &all);
    println!("COLLIDE every node crossed at epoch {switch} and counts the others' new names {} (now epoch {})", shown(crossed), epoch_now());
    let gone = until(|| forgotten(run, &first, &all));
    println!("COLLIDE no node lists a first name: {}", shown(gone));

    let invite = crate::invite::invitation(run, a, false)?;
    let e = run.node("e", &[&base[..], &["--listen", &format!("{LAN}.15:3333"), "join", &invite]].concat())?;
    let made = run.id(e);
    let heard = until(|| named(run, e).as_deref() == Some(want.as_str()) && now.iter().all(|id| run.present(e, id).is_some_and(|p| p >= 1)));
    println!("COLLIDE e, first started after the switch, names it and counts all three new names: {}", shown(heard));
    let unknown = forgotten(run, &first, &[e]);
    println!("COLLIDE e lists no first name: {unknown}");
    let own = until(|| {
        let id = followed(run, e, &made);
        id != made && all.iter().all(|&i| run.present(i, &id).is_some_and(|p| p >= 1))
    });
    println!("COLLIDE e's own identity, made in suite 1, crossed and all three count it: {}", shown(own));
    println!("COLLIDE names after the switch: {:?}, e as {}", now.iter().map(|n| short(n)).collect::<Vec<_>>(), short(&followed(run, e, &made)));

    let steps = [quiet, same.is_some(), old, crossed.is_some(), gone.is_some(), heard.is_some(), unknown, own.is_some()];
    println!("COLLIDE {}", if steps.iter().all(|s| *s) { "passed" } else { "failed" });
    if steps.iter().all(|s| *s) { Ok(()) } else { Err(io::Error::other(format!("steps {steps:?}"))) }
}
