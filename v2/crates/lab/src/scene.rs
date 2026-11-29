//! The entry run: real `333-nano` processes in network namespaces. Four nodes make
//! a network by invitation (one behind NAT); then one new node per entry path
//! enters with no invitation (beacon, DHT seed, mainline stand-in, meeting point,
//! contact file; two of them behind NAT), then one with no entry flag at all
//! behind NAT, whom only the built-in sources can lead in: the lab's `/etc/hosts`
//! maps the built-in names to stand-ins. The run measures how long the others take
//! to count each new node present, and what a node costs.

use crate::netns::{self, LAN, link_bytes, memory, nat_host, open_host};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The lab's meeting point: the address `meet.the333.dev:3330` resolves to here.
pub(crate) const MEET: &str = "10.33.0.30:3330";

/// What every node but the one that tests the built-in sources passes, so each
/// path is tested alone.
pub(crate) const NO_DEFAULTS: &str = "--no-default-sources";

/// One node of the run.
pub(crate) struct Nano {
    name: &'static str,
    pub home: PathBuf,
    pid: Option<u32>,
    id: String,
}

/// The run's paths and processes.
pub(crate) struct Run {
    pub bin: String,
    pub dir: PathBuf,
    pub nodes: Vec<Nano>,
    pub helpers: Vec<Child>,
}

pub(crate) fn pause(seconds: u64) {
    std::thread::sleep(Duration::from_secs(seconds));
}

impl Run {
    /// `333-nano` in namespace `ns` (or the outer one for the local API).
    pub(crate) fn nano(&self, ns: Option<&str>, home: &Path, args: &[&str]) -> io::Result<String> {
        let home = home.to_string_lossy();
        let mut all = vec![self.bin.as_str(), "--home", &home];
        all.extend_from_slice(args);
        let out = match ns {
            Some(n) => netns::ns(n, &all),
            None => netns::sh(&all),
        };
        println!("$ {} {}\n{}", ns.unwrap_or("-"), args.join(" "), out.as_deref().unwrap_or("(failed)").trim_end());
        out
    }

    /// Makes node `name` with `args` (ending in its command), starts it, and
    /// returns its index.
    pub(crate) fn node(&mut self, name: &'static str, args: &[&str]) -> io::Result<usize> {
        let home = self.dir.join(name);
        let made = self.nano(Some(name), &home, args)?;
        let id = made.split_whitespace().find(|w| w.starts_with("333")).unwrap_or_default().to_string();
        let started = self.nano(Some(name), &home, &["start"])?;
        let pid = started.split("process ").nth(1).and_then(|r| r.split(')').next()).and_then(|p| p.parse().ok());
        self.nodes.push(Nano { name, home, pid, id });
        Ok(self.nodes.len() - 1)
    }

    pub(crate) fn home(&self, i: usize) -> PathBuf {
        self.nodes.get(i).map(|n| n.home.clone()).unwrap_or_default()
    }

    pub(crate) fn id(&self, i: usize) -> String {
        self.nodes.get(i).map(|n| n.id.clone()).unwrap_or_default()
    }

    fn name(&self, i: usize) -> &str {
        self.nodes.get(i).map_or("-", |n| n.name)
    }

    /// The PRESENT count node `at` shows for identity `id`.
    fn present(&self, at: usize, id: &str) -> Option<u32> {
        let n = self.nodes.get(at)?;
        let table = netns::sh(&[&self.bin, "--home", &n.home.to_string_lossy(), "status"]).ok()?;
        let row = table.lines().find(|l| l.starts_with(id))?;
        row.split_whitespace().nth(2)?.parse().ok()
    }

    /// Seconds until every node in `watchers` counts `id` present, if within
    /// `limit` seconds.
    fn seen_by_all(&self, watchers: &[usize], id: &str, limit: u64) -> Option<f64> {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(limit) {
            if watchers.iter().all(|&w| self.present(w, id).is_some_and(|p| p >= 1)) {
                return Some(t.elapsed().as_secs_f64());
            }
            pause(1);
        }
        None
    }

    pub(crate) fn stop(&mut self) {
        for n in &self.nodes {
            let _ = netns::sh(&[&self.bin, "--home", &n.home.to_string_lossy(), "stop"]);
        }
        pause(1);
        for n in &self.nodes {
            if let Some(pid) = n.pid.filter(|p| Path::new(&format!("/proc/{p}")).exists()) {
                let _ = netns::sh(&["kill", &pid.to_string()]);
            }
        }
        for h in &mut self.helpers {
            let _ = h.kill();
            let _ = h.wait();
        }
    }
}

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
    let meet = Path::new(&run.bin).with_file_name("333-mod-meet").to_string_lossy().into_owned();
    run.helpers.push(netns::spawn("mp", &[&meet, "--listen", &mp], &run.dir.join("mp.log"))?);
    Ok(())
}

/// The run; `Err` only for a broken lab, not for a failed expectation (printed).
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn entry_run(bin: &str, dir: &Path) -> io::Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    let mut run = Run { bin: bin.to_string(), dir: dir.to_path_buf(), nodes: Vec::new(), helpers: Vec::new() };
    let result = scene(&mut run);
    run.stop();
    result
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
    pause(EPOCH);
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
    working_set(run, 1)?;
    working_set(run, 2)?;
    for n in &run.nodes {
        run.nano(None, &n.home, &["status"])?;
    }
    println!("BINARY {} bytes", std::fs::metadata(&run.bin)?.len());
    Ok(())
}

/// The pages each node touches over three quiet epochs (its working set): RSS
/// counts every cached program page the kernel maps around a touched one, so
/// it overstates what a node needs.
fn working_set(run: &Run, round: u32) -> io::Result<()> {
    for pid in run.nodes.iter().filter_map(|n| n.pid) {
        netns::clear_refs(pid)?;
    }
    pause(3 * EPOCH);
    for n in &run.nodes {
        let Some(pid) = n.pid else { continue };
        let [code, heap, stack, other] = netns::smaps(pid, &run.bin, "Referenced").unwrap_or_default();
        let pss: u64 = netns::smaps(pid, &run.bin, "Pss").unwrap_or_default().iter().sum();
        let dirty: u64 = netns::smaps(pid, &run.bin, "Private_Dirty").unwrap_or_default().iter().sum();
        let total = code + heap + stack + other;
        println!("WSET{round} {} total={total} program={code} heap_anon={heap} stack={stack} other={other} pss={pss} private_dirty={dirty}", n.name);
    }
    Ok(())
}
