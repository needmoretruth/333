//! The tap run: two real `333-nano` nodes that seal, each reachable only through a
//! tapping relay (`crate::tap`), so every byte between them is captured. Each node
//! sits on its own segment behind the router; the router hands every connection
//! to a node's port to that node's relay.
//!
//! - Mode `sealed`: both seal (the default). The capture must hold no identity in
//!   any encoding (the genesis is the first node's identity), no address text, and
//!   no 16 bytes of anything in either node's home: leaves, records, documents.
//!   No 12 bytes may repeat between two connections (no shared key material).
//! - Mode `flip`: the relay changes one byte of each connection's first sealed
//!   chunk; the receiving node must end the connection.
//! - Mode `plain`: the same two nodes with `--encrypt off`, the control: the same
//!   search must find what sealing hides, or the search proves nothing.

use crate::invite::invitation;
use crate::netns::{self, ROUTER, nat_host};
use crate::run::{Run, pause};
use n333_run_std::Home;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// What the nodes pass so that no entry source runs: the second joins by invitation.
const QUIET: [&str; 3] = ["--no-default-sources", "--no-mainline", "--no-nearby"];

/// The two nodes: namespace, segment, address.
const NODES: [(&str, u8, &str); 2] = [("sa", 40, "192.168.40.2:3333"), ("sb", 41, "192.168.41.2:3333")];

/// What must not cross the path: named strings, and windows of home files.
struct Needles {
    named: Vec<(String, Vec<u8>)>,
    windows: Vec<[u8; 16]>,
}

/// Base64 of `bytes` without padding, in the standard or the URL alphabet.
fn base64(bytes: &[u8], url: bool) -> String {
    let abc: &[u8; 64] = if url {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    };
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=c.len() {
            out.push(char::from(abc.get(((n >> (18 - 6 * i)) & 63) as usize).copied().unwrap_or(b'A')));
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Every regular file under `dir` but logs.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let (path, kind) = (e.path(), e.file_type());
        if kind.as_ref().is_ok_and(std::fs::FileType::is_dir) {
            files(&path, out);
        } else if kind.is_ok_and(|k| k.is_file()) && path.extension().is_none_or(|x| x != "log") {
            out.push(path);
        }
    }
}

impl Needles {
    /// The identities of the nodes at `homes` in six encodings and their first 12
    /// bytes, their addresses, and every 16-byte window (at steps of 4) of every
    /// file in the homes that has at least ten different byte values (a zero run
    /// or a stretch of text matches by chance).
    fn of(homes: &[PathBuf]) -> io::Result<Self> {
        let mut named = Vec::new();
        for (h, (_, _, addr)) in homes.iter().zip(NODES) {
            for (_, inception) in Home::new(h.clone()).identities()? {
                let id = inception.identity();
                let raw = id.0.to_vec();
                named.push((format!("{} raw", h.display()), raw.clone()));
                named.push(("first 12 bytes".into(), raw.get(..12).unwrap_or_default().to_vec()));
                named.push(("hex".into(), hex(&raw).into_bytes()));
                named.push(("HEX".into(), hex(&raw).to_uppercase().into_bytes()));
                named.push(("text".into(), id.text().into_bytes()));
                named.push(("base64".into(), base64(&raw, false).into_bytes()));
                named.push(("base64url".into(), base64(&raw, true).into_bytes()));
            }
            named.push(("address".into(), addr.as_bytes().to_vec()));
        }
        let mut windows = HashSet::new();
        let mut all = Vec::new();
        for h in homes {
            files(h, &mut all);
        }
        for f in all {
            let bytes = std::fs::read(&f)?;
            for w in bytes.windows(16).step_by(4) {
                let distinct: HashSet<&u8> = w.iter().collect();
                if distinct.len() >= 10
                    && let Ok(w) = <[u8; 16]>::try_from(w)
                {
                    windows.insert(w);
                }
            }
        }
        Ok(Self { named, windows: windows.into_iter().collect() })
    }
}

/// The capture files of `mode`, one (up, down) pair per connection.
fn capture(dir: &Path, mode: &str) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut names: Vec<String> =
        std::fs::read_dir(dir).map(|d| d.flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).collect()).unwrap_or_default();
    names.retain(|n| n.starts_with(&format!("{mode}-")) && n.ends_with("-up.bin"));
    names.sort();
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap_or_default();
    names.iter().map(|n| (read(n), read(&n.replace("-up.bin", "-down.bin")))).collect()
}

/// Searches the capture of `mode` for the needles and for 12-byte runs shared by
/// two connections; prints one `TAP` line per finding.
fn search(dir: &Path, mode: &str, needles: &Needles) {
    let conns = capture(dir, mode);
    let bytes: usize = conns.iter().map(|(u, d)| u.len() + d.len()).sum();
    println!("TAP {mode}: {} connections, {bytes} bytes captured", conns.len());
    let mut seen: HashSet<[u8; 16]> = HashSet::new();
    for (u, d) in &conns {
        for s in [u, d] {
            seen.extend(s.windows(16).filter_map(|w| <[u8; 16]>::try_from(w).ok()));
        }
    }
    let mut named_hits = 0;
    for (name, n) in &needles.named {
        let hits = conns.iter().filter(|(u, d)| u.windows(n.len()).chain(d.windows(n.len())).any(|w| w == n.as_slice())).count();
        if hits > 0 {
            named_hits += 1;
            println!("TAP {mode}: {name} found in {hits} connections");
        }
    }
    let windows = needles.windows.iter().filter(|w| seen.contains(*w)).count();
    println!("TAP {mode}: identity/address encodings found {named_hits} of {}", needles.named.len());
    println!("TAP {mode}: 16-byte windows of the homes found {windows} of {}", needles.windows.len());
    let mut first: HashMap<[u8; 12], usize> = HashMap::new();
    let mut shared = HashSet::new();
    for (i, (u, d)) in conns.iter().enumerate() {
        for s in [u, d] {
            for w in s.get(..s.len().min(65_536)).unwrap_or_default().windows(12).filter_map(|w| <[u8; 12]>::try_from(w).ok()) {
                if *first.entry(w).or_insert(i) != i {
                    shared.insert(w);
                }
            }
        }
    }
    println!("TAP {mode}: 12-byte runs shared by two connections {}", shared.len());
}

/// Sums up the relay's log lines of mode `flip`.
fn flips(dir: &Path) {
    let log = std::fs::read_to_string(dir.join("tap.log")).unwrap_or_default();
    let lines: Vec<&str> = log.lines().filter(|l| l.starts_with("flip-")).collect();
    let flipped: Vec<&str> = lines.iter().copied().filter(|l| l.contains("flipped=true")).collect();
    let by_answerer = flipped.iter().filter(|l| l.contains("ended_first=answerer")).count();
    let after: Vec<f64> = flipped.iter().filter_map(|l| l.split("ended_after_flip=").nth(1)?.split_whitespace().next()?.parse().ok()).collect();
    let slowest = after.iter().copied().fold(0.0, f64::max);
    println!(
        "TAP flip: {} connections, {} with a changed byte, {by_answerer} of those ended by the receiving node, the slowest {slowest:.3} s after the change",
        lines.len(),
        flipped.len()
    );
}

/// Each node's line about encryption from its status.
fn encryption(run: &Run) {
    for i in 0..run.nodes.len() {
        let s = netns::sh(&[&run.bin, "--home", &run.home(i).to_string_lossy(), "status"]).unwrap_or_default();
        println!("TAP {} {}", run.name(i), s.lines().find(|l| l.starts_with("Encryption")).unwrap_or("(no encryption line)"));
    }
}

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn tap_run(bin: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run);
    run.stop();
    result
}

/// Each node on its own segment, its port handed to its relay in the router.
fn topology(run: &mut Run, taps: &Path) -> io::Result<()> {
    netns::router(&run.dir)?;
    let mut rules = String::from("table ip tap {\n chain pre {\n  type nat hook prerouting priority -100;\n");
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    for (k, (name, seg, addr)) in NODES.iter().enumerate() {
        nat_host(name, *seg)?;
        let port = 4040 + k;
        rules.push_str(&format!("  ip daddr 192.168.{seg}.2 tcp dport 3333 redirect to :{port}\n"));
        let log = run.dir.join(format!("tap{k}.log"));
        run.helpers.push(netns::spawn(ROUTER, &[&me, "tap", &format!("0.0.0.0:{port}"), addr, &taps.to_string_lossy()], &log)?);
    }
    rules.push_str(" }\n}\n");
    let file = run.dir.join("tap.nft");
    std::fs::write(&file, rules)?;
    netns::ns(ROUTER, &["nft", "-f", &file.to_string_lossy()]).map(drop)
}

/// Starts both nodes again with `--encrypt mode` and the relays in `tap_mode`,
/// lets them talk for `epochs`, and stops them.
fn again(run: &mut Run, taps: &Path, tap_mode: &str, mode: &str, epochs: u64) -> io::Result<()> {
    std::fs::write(taps.join("mode"), tap_mode)?;
    for i in 0..run.nodes.len() {
        run.resume(i, &["--encrypt", mode])?;
    }
    pause(epochs * EPOCH);
    encryption(run);
    for i in (0..run.nodes.len()).rev() {
        run.halt(i)?;
    }
    Ok(())
}

fn scene(run: &mut Run) -> io::Result<()> {
    let taps = run.dir.join("tap");
    std::fs::create_dir_all(&taps)?;
    std::fs::write(taps.join("mode"), "sealed")?;
    topology(run, &taps)?;
    pause(1);
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = [&["--epoch-seconds", epoch.as_str()][..], &QUIET[..]].concat();
    let [(na, _, aa), (nb, _, ab)] = NODES;
    let a = run.node(na, &[&base[..], &["--listen", aa, "begin", &file.to_string_lossy()]].concat())?;
    let invite = invitation(run, a, false)?;
    let b = run.node(nb, &[&base[..], &["--listen", ab, "join", &invite]].concat())?;
    let (ab_seen, ba_seen) = (run.seen_by_all(&[a], &run.id(b), 8 * EPOCH), run.seen_by_all(&[b], &run.id(a), 4 * EPOCH));
    println!("TAP sealed: a counts b after {ab_seen:?} s, b counts a after {ba_seen:?} s");
    pause(2 * EPOCH);
    encryption(run);
    run.halt(b)?;
    run.halt(a)?;
    search(&taps, "sealed", &Needles::of(&[run.home(a), run.home(b)])?);
    again(run, &taps, "flip", "on", 2)?;
    flips(&taps);
    again(run, &taps, "plain", "off", 3)?;
    search(&taps, "plain", &Needles::of(&[run.home(a), run.home(b)])?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_is_rfc_4648() {
        assert_eq!(base64(b"foobar", false), "Zm9vYmFy");
        assert_eq!(base64(b"fooba", false), "Zm9vYmE");
        assert_eq!(base64(&[0xfb, 0xff], true), "-_8");
    }
}
