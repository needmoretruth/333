//! `n333-lab`: release measurements.
//!
//! - `n333-lab` times the operations that decide what hardware can run a node.
//! - `n333-lab entry BIN DIR` runs real `333-nano` nodes in network namespaces and
//!   lets new nodes enter through every entry path; run it inside
//!   `unshare -rn --mount`, which leaves no link to any outside network.
//! - `n333-lab first BIN DIR` runs the same lab at the real epoch length and
//!   times each new node's first contact (by invitation and by each entry path).
//! - `n333-lab invite BIN DIR` runs an invitation directly and over a stand-in
//!   Tor at the real epoch length and times what the newcomer and its inviter
//!   see: a neighbour, the leaf taken, each other counted, both connected.
//!   `n333-lab fake-tor LABDIR IP ...` is that stand-in, started by `333-mod-tor`.
//! - `n333-lab rotate BIN DIR` runs a thief with a copy of a node's files, the
//!   owner's `333-nano rotate` and `retire`, and times how the others stop
//!   counting the thief and then the identity (`crate::rotate`); with OLD the
//!   owner's identity is made by that release (document version 1) and moves
//!   to a new name.
//! - `n333-lab restore OLD NEW DIR` deletes the folders of a version 1 and a
//!   version 2 identity (two nodes) and runs them again from their backups
//!   alone, before and after a crossing, a copy of each lost folder beside.
//!   `n333-lab restore-window BIN DIR SCRIPT` runs SCRIPT on the lost folder
//!   to restore it in 333 Standard by hand.
//! - `n333-lab plugin BIN DIR SCRIPT` has SCRIPT put a plugin that moves a node to
//!   Tor on and off in 333 Standard, counts what goes past Tor meanwhile and the
//!   prayers the change costs (`crate::pluginwin`; same isolation).
//! - `n333-lab vpn BIN DIR [SCRIPT]` runs a node under the VPN lock behind a
//!   WireGuard tunnel and counts its packets outside the tunnel while the VPN
//!   is on, gone, broken at the far end and back (`crate::vpn`; same
//!   isolation); SCRIPT takes the pictures of 333 Standard at each phase.
//! - `n333-lab tor-off BIN DIR [OLD]` takes Tor and the VPN away from nodes
//!   that ran through them, in every way a user or a fault can, and fails when
//!   anything then leaves them before their user chose to connect directly;
//!   with OLD, from homes that release made (`crate::toroff`; same isolation).
//!   Then the same with the kill switch on, off, turned on again, and its files
//!   lost or broken, counting every packet (`crate::killswitch`).
//! - `n333-lab mail BIN DIR [OLD]` sends letters between nodes with the module
//!   `333-mod-mail`: to one that is off, with the sender off when it comes back,
//!   past a node that drops and forges, past one that fills disks, from one that
//!   goes through Tor only, and beside nodes without the module (`crate::mail`).
//!   `n333-lab liar-mail` is that hostile module, started by its node.
//! - `n333-lab collide BIN DIR` (with `N333_LAB_BROKEN=sha2` and a
//!   `333-nano` built with `--features lab`) raises a signature under the
//!   canary key of the broken SHA-2 at one node of three that no release told
//!   of a switch, and shows every node naming the same switch, crossing at it
//!   and staying counted, false proofs moving nothing, a true collision named
//!   long ago not bringing the switch to the present, and a node first
//!   started later knowing the new names only (`crate::collide`; same
//!   isolation).
//! - `n333-lab tab BIN SITE SITEDIR CHROME DIR` runs a browser tab as a node
//!   through the site's gateway and moves it to `333-nano` by its backup
//!   (`crate::tab`; same isolation, the browser included).
//! - `n333-lab worker BIN SITE SITEDIR WRANGLER DIR` makes a 333 worker from
//!   the site and runs it in Cloudflare's local runtime (`WRANGLER dev`), praying
//!   to lab nodes once an epoch (`crate::worker`; same isolation).
//! - `n333-lab switch OLD NEW DIR` runs four nodes on the release before
//!   bridges, moves them one at a time to a release naming a switch, adds a
//!   fifth, and shows every identity crossing at the switch and staying
//!   counted under its name (`crate::switch`; same isolation).
//! - `n333-lab mark BIN DIR` runs a node whose name starts with six 3s and one
//!   that shows its mark, then a switch at which the first crosses to the name
//!   it found ahead and keeps its step (`crate::mark`; same isolation).
//! - `n333-lab tags BIN DIR` has nodes set and change their tags and times how
//!   long until others show them, with the bytes the tags cost (`crate::tags`).
//! - `n333-lab nodes BIN DIR` runs one identity's three nodes, two in one
//!   process and one on another host, and shows what observers see of them and
//!   their official counts; `n333-lab nodes-memory BIN DIR [COUNT]` measures one
//!   process growing to 2, 5 and 20 nodes of its identity while it watches
//!   COUNT identities (default 3,000) (`crate::nodes`; same isolation).
//! - `n333-lab many BIN DIR COUNT [on|off] [noserve]` runs one `333-nano` holding
//!   COUNT identities next to one peer and measures its memory and journal reads
//!   (same isolation), both nodes in the encryption mode given. With `noserve`,
//!   the node does not serve recent records (asked or not). Last, 400 greedy
//!   strangers (`n333-lab greedy ADDR NET GENESIS COUNT`) flood the peer while a
//!   newcomer joins it.
//! - `n333-lab prune BIN DIR [COUNT] [ROUNDS]` has one node holding COUNT
//!   identities (default 3,000) sign their addresses, then sign them all again
//!   ROUNDS times (default 2), and prints the size of every file it and its peer
//!   write each epoch; a newcomer then joins by the peer alone (`crate::prune`).
//! - `n333-lab defaults BIN DIR [NODES]` runs one network of NODES nodes (default
//!   48) with 4 to 32 neighbours and with smaller watches, and prints when every
//!   leaf is everywhere, what a node sends and what is left when every third
//!   node goes at once (`crate::defaults`; same isolation).
//! - `n333-lab answers BIN DIR COUNT` has a newcomer that watches 3,000 and one
//!   that watches 300 fill their watch from one node holding COUNT identities,
//!   and prints the bytes each received, the measure of the answer shares
//!   (`crate::answers`; same isolation).
//! - `n333-lab tap BIN DIR` captures every byte between two sealing nodes through
//!   tapping relays and searches it for what sealing must hide, changes a byte on
//!   the way, and runs the same with sealing off as the control
//!   (`crate::sealing`; `n333-lab tap LISTEN TARGET DIR` is one relay).
//! - `n333-lab mixed BIN DIR [off|on]` runs one network of nodes in all three
//!   encryption modes, two behind the stand-in Tor, and times the count (`off`,
//!   `on`: the same network all in one mode).
//! - `n333-lab archive BIN MODULE DIR COUNT` runs the archive module beside real
//!   nodes with a stand-in S3 bucket (`n333-lab fake-s3 ...`) and askers of
//!   recent records (`n333-lab ask ...`): fill, flood, upload, snapshot taken.
//! - `n333-lab keep BIN MODULE DIR COUNT EPOCH EPOCHS` runs nodes that keep
//!   their past windows and ones that do not, on EPOCH-second epochs, a node and
//!   its archive off for a day, and after EPOCHS epochs a new node whose archive
//!   fills the epochs before it joined from ordinary nodes (`crate::keep`).
//! - `n333-lab board BIN MODULE DIR [COUNT] [PORT]` sets up a 333 nano zero
//!   board on this machine's USB (`PORT`, default the Espressif board in `/dev/serial/by-id`) with the
//!   module `333-mod-esp32` and lets it join a lab network over its cable, one
//!   node holding COUNT identities (default 300) for it to watch (`crate::board`).
//! - `n333-lab board-cross BIN MODULE DIR [PORT]` sets the board up the same
//!   way on a network whose build names a switch, and follows it across under
//!   the new name its computer made for it (`crate::boardcross`).
//! - `n333-lab board-wifi BIN MODULE DIR [COUNT] [WIFI-FILE]` runs the same with
//!   the board on Wi-Fi, reaching the lab through a door on this machine's LAN
//!   address; run it on this machine's network, not inside `unshare`: it
//!   isolates the lab itself (`crate::boardwifi`). WIFI-FILE defaults to
//!   `~/.config/333/board-wifi` (name, then password). `n333-lab door-in DIR
//!   PORT ADDR` is a door's inner half there.
//! - `n333-lab sample N K EPOCHS [R [MOVES [MODE]]]` compares the sampling rules
//!   on a simulated population of N identities for a node watching K, over EPOCHS
//!   epochs, the identities re-signing every R epochs (0 or left out: never)
//!   and moving MOVES times in 10,000 epochs; MODE 0 keeps a record in the
//!   samples only while it is fresh, 1 (default, the rule) also while its
//!   identity is seen, 2 as 1 with moves needing no record (`trial::variant`);
//!   `n333-lab attacks N K` measures the attacks against them (spec/sample.md);
//!   `n333-lab attacks N K M [0]` a burst of M fresh identities per honest one
//!   against light nodes' neighbour sets (`crate::eclipse`; 0: a move signs a
//!   new sample key, as before 2026-12-05).
//! - `n333-lab nat BIN BEFORE DIR` runs nodes behind each kind of home router,
//!   build BEFORE then build BIN in one run, and measures who can dial whom,
//!   punched connections and bytes per epoch (`crate::natscene`); `n333-lab
//!   gateway MODE LAN WAN` is a router's UPnP, NAT-PMP or PCP service there.
//! - `n333-lab holes DIR` compares TCP simultaneous open with UDP hole punching
//!   for every pair of router kinds (`crate::holes`).
//! - `n333-lab mainline LISTEN [PEER...]` is a stand-in mainline DHT node for that
//!   run.
//!
//! Run with `--release`. Prints one `name value unit` line per measurement, so a
//! release record can quote it and two machines can be compared line by line.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![forbid(unsafe_code)]

#[cfg(unix)]
mod answers;
#[cfg(unix)]
mod archive;
#[cfg(unix)]
mod attacks;
#[cfg(unix)]
mod board;
#[cfg(unix)]
mod boardcross;
#[cfg(unix)]
mod boardwifi;
#[cfg(unix)]
mod cdp;
#[cfg(unix)]
mod collide;
#[cfg(unix)]
mod defaults;
#[cfg(unix)]
mod door;
#[cfg(unix)]
mod eclipse;
#[cfg(unix)]
mod fakes3;
#[cfg(unix)]
mod faketor;
#[cfg(unix)]
mod first;
#[cfg(unix)]
mod flood;
#[cfg(unix)]
mod gateway;
#[cfg(unix)]
mod holes;
#[cfg(unix)]
mod invite;
#[cfg(unix)]
mod keep;
#[cfg(unix)]
mod killswitch;
#[cfg(unix)]
mod mail;
#[cfg(unix)]
mod mailnew;
#[cfg(unix)]
mod mainline;
#[cfg(unix)]
mod many;
#[cfg(unix)]
mod mark;
#[cfg(unix)]
mod mixed;
#[cfg(unix)]
mod natlab;
#[cfg(unix)]
mod natscene;
#[cfg(unix)]
mod netns;
#[cfg(unix)]
mod nodes;
#[cfg(unix)]
mod observers;
#[cfg(unix)]
mod pass;
#[cfg(unix)]
mod pluginwin;
#[cfg(unix)]
mod population;
#[cfg(unix)]
mod prune;
#[cfg(unix)]
mod restore;
#[cfg(unix)]
mod restorewin;
#[cfg(unix)]
mod rotate;
#[cfg(unix)]
mod route;
#[cfg(unix)]
mod routing;
#[cfg(unix)]
mod run;
#[cfg(unix)]
mod scene;
#[cfg(unix)]
mod sealing;
#[cfg(unix)]
mod switch;
#[cfg(unix)]
mod tab;
#[cfg(unix)]
mod tags;
#[cfg(unix)]
mod tap;
#[cfg(unix)]
mod toroff;
#[cfg(unix)]
mod traffic;
#[cfg(unix)]
mod trial;
#[cfg(unix)]
mod vpn;
#[cfg(unix)]
mod wire;
#[cfg(unix)]
mod worker;

#[cfg(unix)]
use n333_crypto::{SecretKey, Seed, sign, verify};
#[cfg(unix)]
use n333_presence::{Checkpoints, DEFAULT_HEIGHT, Tweak, position, reaches};
#[cfg(unix)]
use std::process::ExitCode;
#[cfg(unix)]
use std::time::Instant;

#[cfg(unix)]
fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let v = f();
    (v, t.elapsed().as_secs_f64())
}

#[cfg(unix)]
fn costs() {
    let seed = Seed::from_bytes([3; 32]);
    let tweak = Tweak::new(&SecretKey::derive(&seed, 0).public(), 0);
    let (chain, s) = timed(|| Checkpoints::build(&seed, &tweak, DEFAULT_HEIGHT));
    println!("chain_build_height_{DEFAULT_HEIGHT} {s:.3} s");
    let Some((anchor, marks)) = chain else {
        eprintln!("chain build failed");
        return;
    };
    // The slowest reveal: the index just above a checkpoint, 4,095 steps below it.
    let (value, s) = timed(|| marks.value(&tweak, 4_096));
    println!("presence_value {:.2} ms", s * 1e3);
    let held = marks.value(&tweak, 4_095).unwrap_or_default();
    if let Some(v) = value {
        let (ok, s) = timed(|| reaches(&tweak, &v, position(4_096), &held, position(4_095)));
        println!("presence_check {:.2} us ok={ok}", s * 1e6);
    }
    // First checks: one step an epoch of age, to the anchor.
    for (name, epochs) in [("1y", 1_580u32), ("100y", 158_000)] {
        let v = marks.value(&tweak, epochs - 1).unwrap_or_default();
        let (ok, s) = timed(|| reaches(&tweak, &v, position(epochs - 1), &anchor, 0));
        println!("first_check_{name} {:.2} ms ok={ok}", s * 1e3);
    }
    handshake_costs();
    let (key, s) = timed(|| SecretKey::derive(&seed, 0));
    println!("key_generation {s:.3} s");
    let (sig, s) = timed(|| sign(&key, b"333.v2.lab", b"body", [1; 32]));
    println!("signing {s:.3} s");
    if let Ok(sig) = sig {
        let pk = key.public();
        let (ok, s) = timed(|| verify(&pk, b"333.v2.lab", b"body", 1, &sig.0));
        println!("verifying {:.2} ms ok={}", s * 1e3, ok.is_ok());
    }
}

/// One sealed handshake as two nodes make it (both sides on this core, keys from
/// the operating system), its bytes on the wire, and sealing a megabyte.
#[cfg(unix)]
fn handshake_costs() {
    use n333_seal::{Handshake, StaticKey};
    type Os = clatter::crypto::rng::DefaultRng;
    let key = StaticKey::from_secret([5; 32]);
    let once = || -> Option<usize> {
        let (mut d, mut r) = (Handshake::<Os>::dial(Some(key.public())).ok()?, Handshake::<Os>::answer(&key).ok()?);
        let mut wire = 0;
        while !(d.is_finished() && r.is_finished()) {
            let (from, to) = if let Some(m) = d.outgoing().ok()? { (m, &mut r) } else { (r.outgoing().ok()??, &mut d) };
            wire += 6 + from.len();
            to.take(&from).ok()?;
        }
        Some(wire)
    };
    let rounds = 200;
    let (wire, s) = timed(|| {
        let mut wire = None;
        for _ in 0..rounds {
            wire = once();
        }
        wire
    });
    println!("seal_handshake_both_sides {:.3} ms", s * 1e3 / f64::from(rounds));
    println!("seal_handshake_bytes {} bytes", wire.unwrap_or(0));
    let Some(mut session) = Handshake::<Os>::dial(None).ok().and_then(|mut d| {
        let mut r = Handshake::<Os>::answer(&key).ok()?;
        while !(d.is_finished() && r.is_finished()) {
            match d.outgoing().ok()? {
                Some(m) => r.take(&m).ok()?,
                None => d.take(&r.outgoing().ok()??).ok()?,
            }
        }
        Some((d.finish().ok()?, r.finish().ok()?))
    }) else {
        return;
    };
    let mb = vec![0x33u8; 1 << 20];
    let (sealed, s) = timed(|| session.0.sealer.seal(&mb).unwrap_or_default());
    println!("seal_megabyte {:.2} ms overhead={} bytes", s * 1e3, sealed.len() - mb.len());
    let (opened, s) = timed(|| {
        let (mut rest, mut out) = (sealed.as_slice(), Vec::new());
        while let Some(n) = rest.first_chunk::<2>().and_then(|p| n333_seal::chunk_len(*p)) {
            let Some(chunk) = rest.get(2..2 + n) else { break };
            out.extend(session.1.opener.open(chunk).unwrap_or_default());
            rest = rest.get(2 + n..).unwrap_or_default();
        }
        out
    });
    println!("open_megabyte {:.2} ms ok={}", s * 1e3, opened == mb);
}

/// The simulations: `sample N K EPOCHS`, `attacks N K`, `route N K EPOCHS [1]`
/// (1: with churn), `table N`.
#[cfg(unix)]
fn simulate(cmd: &str, nums: &[&str]) -> std::io::Result<()> {
    let n: Vec<usize> = nums.iter().filter_map(|x| x.parse().ok()).collect();
    match (cmd, n.as_slice()) {
        ("sample", [n, k, e, rest @ ..]) if rest.len() <= 3 => {
            let (habits, live) = trial::variant(rest);
            trial::compare(*n, *k, *e as u64, habits, live);
        }
        ("attacks", [n, k]) => attacks::attacks(*n, *k),
        ("attacks", [n, k, m]) => eclipse::eclipse(*n, *k, *m, true),
        ("attacks", [n, k, m, 0]) => eclipse::eclipse(*n, *k, *m, false),
        ("route", [n, k, e]) => route::route_run(*n, *k, *e as u64, false),
        ("route", [n, k, e, 1]) => route::route_run(*n, *k, *e as u64, true),
        ("table", [n]) => route::table_run(*n),
        _ => return Err(std::io::Error::other("the simulations take numbers: sample N K EPOCHS, attacks N K, route N K EPOCHS, table N")),
    }
    Ok(())
}

/// The scenes that take only the `333-nano` binary and a run directory.
#[cfg(unix)]
fn node_scene(cmd: &str, bin: &str, dir: &std::path::Path) -> std::io::Result<()> {
    match cmd {
        "entry" => scene::entry_run(bin, dir),
        "first" => first::first_run(bin, dir),
        "invite" => invite::invite_run(bin, dir),
        "tags" => tags::tags_run(bin, dir),
        "nodes" => nodes::nodes_run(bin, dir),
        _ => rotate::rotate_run(bin, dir, None),
    }
}

/// The scenes that also take the archive module: `archive COUNT` and `keep
/// COUNT EPOCH EPOCHS`.
#[cfg(unix)]
fn module_scene(cmd: &str, bin: &str, module: &str, dir: &std::path::Path, nums: &[&str]) -> std::io::Result<()> {
    let n: Vec<u64> = nums.iter().filter_map(|x| x.parse().ok()).collect();
    match (cmd, n.as_slice()) {
        ("archive", [count]) if nums.len() == 1 => archive::archive_run(bin, module, dir, usize::try_from(*count).unwrap_or(usize::MAX)),
        ("keep", [count, epoch, epochs]) if nums.len() == 3 => keep::keep_run(bin, module, dir, usize::try_from(*count).unwrap_or(usize::MAX), *epoch, *epochs),
        _ => Err(std::io::Error::other("archive takes COUNT; keep takes COUNT EPOCH EPOCHS, all numbers")),
    }
}

#[allow(clippy::too_many_lines, reason = "one match arm per lab scene; splitting the dispatch would only scatter the scenes")]
#[cfg(unix)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        [] => {
            costs();
            Ok(())
        }
        [cmd @ ("entry" | "first" | "invite" | "rotate" | "nodes" | "tags"), bin, dir] => node_scene(cmd, bin, std::path::Path::new(dir)),
        ["rotate", bin, dir, old] => rotate::rotate_run(bin, std::path::Path::new(dir), Some(old)),
        ["switch", old, new, dir] => switch::switch_run(old, new, std::path::Path::new(dir)),
        ["collide", bin, dir] => collide::collide_run(bin, std::path::Path::new(dir)),
        ["restore", old, new, dir] => restore::restore_run(old, new, std::path::Path::new(dir)),
        ["tor-off", bin, dir, rest @ ..] => toroff::tor_off_run(bin, std::path::Path::new(dir), rest.first().copied()),
        ["vpn", bin, dir] => vpn::vpn_run(bin, std::path::Path::new(dir), None),
        ["vpn", bin, dir, script] => vpn::vpn_run(bin, std::path::Path::new(dir), Some(script)),
        ["tab", bin, site, site_dir, chrome, dir] => tab::tab_run(bin, site, site_dir, chrome, std::path::Path::new(dir)),
        ["tab-drive", chrome, url, folder] => tab::drive(chrome, url, folder),
        ["worker", bin, site, site_dir, wrangler, dir] => worker::worker_run(bin, site, site_dir, wrangler, std::path::Path::new(dir)),
        ["restore-window", bin, dir, script] => restorewin::restore_window_run(bin, std::path::Path::new(dir), script),
        ["plugin", bin, dir, script] => pluginwin::plugin_run(bin, std::path::Path::new(dir), script),
        ["mark", bin, dir] => mark::mark_run(bin, std::path::Path::new(dir)),
        ["mail", bin, dir, rest @ ..] => mail::mail_run(bin, std::path::Path::new(dir), rest.first().copied()),
        ["liar-mail"] => mail::liar(),
        ["fake-tor", lab, ip, rest @ ..] => faketor::run(lab, ip, rest),
        [cmd @ ("sample" | "attacks" | "route" | "table"), nums @ ..] => simulate(cmd, nums),
        ["tap", listen, target, dir] => tap::run(listen, target, dir),
        ["tap", bin, dir] => sealing::tap_run(bin, std::path::Path::new(dir)),
        ["mixed", bin, dir, rest @ ..] => mixed::mixed_run(bin, std::path::Path::new(dir), rest.first().copied()),
        ["fake-s3", rest @ ..] => fakes3::run(rest),
        ["ask", rest @ ..] => flood::run(rest),
        ["relay", listen, target] => flood::relay(listen, target),
        ["greedy", rest @ ..] => flood::greedy(rest),
        [cmd @ ("keep" | "archive"), bin, module, dir, nums @ ..] => module_scene(cmd, bin, module, std::path::Path::new(dir), nums),
        [cmd @ ("board" | "board-cross" | "board-wifi" | "board-wifi-in" | "door-in"), rest @ ..] => boardwifi::command(cmd, rest),
        ["nodes-memory", bin, dir, rest @ ..] => match rest.first().map_or(Ok(3000), |c| c.parse()) {
            Ok(n) => nodes::memory_run(bin, std::path::Path::new(dir), n),
            Err(_) => Err(std::io::Error::other("COUNT is a number")),
        },
        ["prune", bin, dir, rest @ ..] => prune::prune_cmd(bin, std::path::Path::new(dir), rest),
        ["defaults", bin, dir, rest @ ..] => match rest.first().map_or(Ok(48), |c| c.parse()) {
            Ok(n) => defaults::defaults_run(bin, std::path::Path::new(dir), n),
            Err(_) => Err(std::io::Error::other("NODES is a number")),
        },
        ["answers", bin, dir, count] => match count.parse() {
            Ok(n) => answers::answers_run(bin, std::path::Path::new(dir), n),
            Err(_) => Err(std::io::Error::other("COUNT is a number")),
        },
        ["many", bin, dir, count, rest @ ..] => match count.parse() {
            Ok(n) => {
                let encrypt = rest.iter().copied().find(|w| *w == "on" || *w == "off").unwrap_or("on");
                many::many_run(bin, std::path::Path::new(dir), n, encrypt, !rest.contains(&"noserve"))
            }
            Err(_) => Err(std::io::Error::other("COUNT is a number")),
        },
        [cmd @ ("nat" | "holes" | "holes-rv" | "holes-client" | "gateway"), rest @ ..] => natscene::command(cmd, rest),
        ["mainline", listen, peers @ ..] => match listen.parse() {
            Ok(l) => mainline::serve(l, &peers.iter().filter_map(|p| p.parse().ok()).collect::<Vec<_>>()),
            Err(_) => Err(std::io::Error::other("LISTEN is IP:PORT")),
        },
        _ => Err(std::io::Error::other(
            "usage: n333-lab [entry BIN DIR | first BIN DIR | invite BIN DIR | rotate BIN DIR [OLD] | restore OLD NEW DIR | tab BIN SITE SITEDIR CHROME DIR | worker BIN SITE SITEDIR WRANGLER DIR | restore-window BIN DIR SCRIPT | plugin BIN DIR SCRIPT | vpn BIN DIR [SCRIPT] | tor-off BIN DIR [OLD] | mail BIN DIR [OLD] | tags BIN DIR | nodes BIN DIR | nodes-memory BIN DIR [COUNT] | tap BIN DIR | mixed BIN DIR [off|on] | many BIN DIR COUNT [on|off] [noserve] | prune BIN DIR [COUNT] [ROUNDS] | answers BIN DIR COUNT | defaults BIN DIR [NODES] | archive BIN MODULE DIR COUNT | keep BIN MODULE DIR COUNT EPOCH EPOCHS | board BIN MODULE DIR [COUNT] [PORT] | board-wifi BIN MODULE DIR [COUNT] [WIFI-FILE] | sample N K EPOCHS | attacks N K | mainline LISTEN [PEER...]]",
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The lab builds its networks out of Linux network namespaces, so elsewhere it
/// only says where it runs.
#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("n333-lab runs on Linux only: its networks are Linux network namespaces.");
    std::process::ExitCode::FAILURE
}
