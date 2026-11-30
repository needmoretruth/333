//! The entry run: real `333-nano` processes in network namespaces. Four nodes make
//! a network by invitation (one behind NAT); then one new node per entry path
//! enters with no invitation (beacon, DHT seed, mainline stand-in, meeting point,
//! contact file; two of them behind NAT), then one with no entry flag at all
//! behind NAT, whom only the built-in sources can lead in: the lab's `/etc/hosts`
//! maps the built-in names to stand-ins. The run measures how long the others take
//! to count each new node present, and what a node costs.

use crate::netns::{self, LAN, link_bytes, memory, nat_host, open_host};
use crate::run::{Run, pause};
use std::io;
use std::path::Path;
use std::time::Instant;

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The lab's meeting point: the address `meet.the333.dev:3330` resolves to here.
pub(crate) const MEET: &str = "10.33.0.30:3330";

/// What every node but the one that tests the built-in sources passes, so each
/// path is tested alone.
pub(crate) const NO_DEFAULTS: &str = "--no-default-sources";

/// The topology: router, open hosts, NAT hosts, helpers. Returns the genesis's
/// address and the helpers' addresses.
pub(crate) fn topology(run: &mut Run) -> io::Result<()> {
    netns::router(&run.dir)?;
    // The program's built-in names lead to the lab's stand-ins (ports as built in).
    let (mp_ip, ml1_ip, ml2_ip) = (format!("{LAN}.30"), format!("{LAN}.31"), format!("{LAN}.32"));
    netns::names(
        &run.dir,
        &[(&mp_ip, "meet.the333.dev"), (&ml1_ip, "router.bittorrent.com"), (&ml2_ip, "dht.transmissionbt.com"), (&ml2_ip, "dht.libtorrent.org")],
    )?;
    for (name, last) in [("a", 11), ("b", 12), ("d", 13), ("mp", 30), ("ml1", 31), ("ml2", 32), ("nlan", 21), ("ndht", 22), ("nml", 23)] {
        open_host(name, last)?;
    }
    for (name, seg) in [("c", 33), ("nmeet", 34), ("nfile", 35), ("ndef", 36)] {
        nat_host(name, seg)?;
    }
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    let ml1 = format!("{ml1_ip}:6881");
    let ml2 = format!("{ml2_ip}:6881");
    let ml3 = format!("{ml2_ip}:25401");
    run.helpers.push(netns::spawn("ml1", &[&me, "mainline", &ml1, &ml2], &run.dir.join("ml1.log"))?);
    run.helpers.push(netns::spawn("ml2", &[&me, "mainline", &ml2, &ml1], &run.dir.join("ml2.log"))?);
    run.helpers.push(netns::spawn("ml2", &[&me, "mainline", &ml3, &ml1], &run.dir.join("ml3.log"))?);
    let mp = MEET.to_string();
    // The meeting point is the module program beside 333-nano, run on its own.
    // Without it every node still runs and only the meeting point's row fails,
    // so the run stops here instead (`cargo build -p n333-nano` does not build it).
    let meet = Path::new(&run.bin).with_file_name("333-mod-meet").to_string_lossy().into_owned();
    let log = run.dir.join("mp.log");
    run.helpers.push(netns::spawn("mp", &[&meet, "--listen", &mp], &log)?);
    for _ in 0..50 {
        if meeting_point(&std::fs::read_to_string(&log).unwrap_or_default(), false).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    meeting_point(&std::fs::read_to_string(&log).unwrap_or_default(), false).map_err(|e| io::Error::other(format!("{meet}: {e}")))
}

/// Whether the meeting point's log shows it listening and, once nodes visited
/// (`visited`), keeping their records: a `333-mod-meet` of another build than
/// `333-nano` listens but refuses every record.
pub(crate) fn meeting_point(log: &str, visited: bool) -> Result<(), String> {
    if !log.contains("meeting point on") {
        let said = log.lines().last().unwrap_or("nothing");
        return Err(format!("the meeting point did not start ({said}); build it beside 333-nano: cargo build --release -p n333-mod-meet"));
    }
    if visited && !log.contains("visit kept") {
        return Err("the meeting point kept no node's record: build 333-mod-meet from the same tree as 333-nano".into());
    }
    Ok(())
}

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn entry_run(bin: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run);
    run.stop();
    result
}

/// An epoch for the base network to settle; by then the nodes that can be
/// dialled left their records at the meeting point.
fn settled(run: &Run) -> io::Result<()> {
    pause(EPOCH);
    meeting_point(&std::fs::read_to_string(run.dir.join("mp.log")).unwrap_or_default(), true).map_err(io::Error::other)
}

fn scene(run: &mut Run) -> io::Result<()> {
    topology(run)?;
    let epoch = EPOCH.to_string();
    let (meet, ml) = (MEET.to_string(), format!("{LAN}.31:6881"));
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let base = ["--epoch-seconds", &epoch, NO_DEFAULTS, "--meet", &meet, "--mainline", &ml];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(1);
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    let genesis = run.id(a);
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    let d = run.node("d", &[&base[..], &["--listen", &format!("{LAN}.13:3333"), "join", &invite]].concat())?;
    let c = run.node("c", &[&base[..], &["join", &invite]].concat())?;
    let watchers = [a, b, d, c];
    for w in [b, d, c] {
        let id = run.id(w);
        let t = run.seen_by_all(&[a], &id, 4 * EPOCH);
        println!("base {}: counted present by a after {t:?} s", run.name(w));
    }
    settled(run)?;
    let contacts = run.dir.join("contacts");
    std::fs::write(&contacts, format!("{LAN}.13:3333\n"))?;
    let contacts = contacts.to_string_lossy().into_owned();
    let common = ["--epoch-seconds", &epoch, "--genesis", &genesis];
    let quiet = |more: &[&str]| -> Vec<String> { [NO_DEFAULTS, "--no-nearby"].iter().chain(more).map(|s| (*s).to_string()).collect() };
    let paths: [(&'static str, &str, Vec<String>); 6] = [
        ("nlan", "beacon", vec![NO_DEFAULTS.into(), "--listen".into(), format!("{LAN}.21:3333")]),
        ("ndht", "dht", quiet(&["--listen", &format!("{LAN}.22:3333"), "--seed", &format!("{LAN}.12:3333")])),
        ("nml", "mainline", quiet(&["--listen", &format!("{LAN}.23:3333"), "--mainline", &ml])),
        ("nmeet", "meeting point", quiet(&["--meet", &meet])),
        ("nfile", "contact file", quiet(&["--contacts", &contacts])),
        // No entry flag at all, behind NAT and alone on its segment: only the
        // built-in meeting point and mainline nodes can lead it in.
        ("ndef", "built-in sources", Vec::new()),
    ];
    let mut results = Vec::new();
    for (name, path, extra) in &paths {
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        let i = run.node(name, &[&common[..], &extra, &["enter"]].concat())?;
        let id = run.id(i);
        let t = run.seen_by_all(&watchers, &id, 3 * EPOCH);
        println!(
            "ENTRY {path}: {name} counted present by a, b, d, c after {}",
            t.map_or("never (3 epochs)".into(), |s| format!("{s:.0} s = {:.2} epochs", s / EPOCH as f64))
        );
        results.push((*path, t));
    }
    measure(run)?;
    for (path, t) in results {
        println!("RESULT {path} {}", t.map_or("fail".into(), |s| format!("{:.2}", s / EPOCH as f64)));
    }
    Ok(())
}

/// Traffic over two quiet epochs, memory and threads of every node.
fn measure(run: &Run) -> io::Result<()> {
    let start: Vec<(u64, u64)> = run.nodes.iter().map(|n| link_bytes(n.name)).collect();
    let t = Instant::now();
    pause(2 * EPOCH);
    let epochs = t.elapsed().as_secs_f64() / EPOCH as f64;
    for (n, (tx0, rx0)) in run.nodes.iter().zip(start) {
        let (tx, rx) = link_bytes(n.name);
        let (rss, hwm, threads) = n.pid.and_then(memory).unwrap_or_default();
        let per = |now: u64, then: u64| (now.saturating_sub(then)) as f64 / epochs;
        println!("NODE {} rss_kib={rss} peak_kib={hwm} threads={threads} tx_per_epoch={:.0} rx_per_epoch={:.0}", n.name, per(tx, tx0), per(rx, rx0));
        let [code, heap, stack, other] = n.pid.and_then(|p| netns::smaps(p, &run.bin, "Rss")).unwrap_or_default();
        let dirty: u64 = n.pid.and_then(|p| netns::smaps(p, &run.bin, "Private_Dirty")).unwrap_or_default().iter().sum();
        println!("SMAPS {} program={code} heap_anon={heap} stack={stack} other={other} private_dirty={dirty}", n.name);
    }
    crate::wire::report(run, 0, 2);
    run.working_set(1, 3 * EPOCH)?;
    run.working_set(2, 3 * EPOCH)?;
    for n in &run.nodes {
        run.nano(None, &n.home, &["status"])?;
    }
    println!("BINARY {} bytes", std::fs::metadata(&run.bin)?.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::meeting_point;

    #[test]
    fn a_missing_or_foreign_meeting_point_stops_the_run() {
        let missing = "exec of \"/lab/333-mod-meet\" failed: No such file or directory\n";
        assert!(meeting_point(missing, false).is_err_and(|e| e.contains("No such file")));
        let up = "1796006290 meeting point on 10.33.0.30:3330; it learns the address of every visitor\n";
        assert!(meeting_point(up, false).is_ok());
        assert!(meeting_point(&format!("{up}1796006291 visit refused\n"), true).is_err(), "another build refuses every record");
        assert!(meeting_point(&format!("{up}1796006291 visit kept\n"), true).is_ok());
    }
}
