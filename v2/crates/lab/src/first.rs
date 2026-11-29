//! The first-contact run: the same lab as the entry run, but at the real epoch
//! length (no `--epoch-seconds`). It measures how long a new node takes, from
//! `333-nano start`, until a node it dialled answers (`status` says Connected):
//! by invitation with the inviter up, by invitation while the inviter is still
//! down (as when a Tor transport is not ready yet), and through each entry path.

use crate::netns::LAN;
use crate::scene::{MEET, NO_DEFAULTS, Run, pause, topology};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// The longest wait for one first contact, in seconds.
const LIMIT: u64 = 300;

impl Run {
    /// Whether node `i` says it is connected.
    fn connected(&self, i: usize) -> bool {
        let home = self.home(i);
        crate::netns::sh(&[&self.bin, "--home", &home.to_string_lossy(), "status"]).is_ok_and(|t| t.starts_with("Connected"))
    }

    /// Seconds from `t` until node `i` is connected, if within the limit.
    fn until_connected(&self, i: usize, t: Instant) -> Option<f64> {
        while t.elapsed() < Duration::from_secs(LIMIT) {
            if self.connected(i) {
                return Some(t.elapsed().as_secs_f64());
            }
            pause(1);
        }
        None
    }
}

fn report(what: &str, t: Option<f64>) {
    println!("FIRST {what}: {}", t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.0} s")));
}

/// The run; `Err` only for a broken lab.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn first_run(bin: &str, dir: &Path) -> io::Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    let mut run = Run { bin: bin.to_string(), dir: dir.to_path_buf(), nodes: Vec::new(), helpers: Vec::new() };
    let result = scene(&mut run);
    run.stop();
    result
}

fn scene(run: &mut Run) -> io::Result<()> {
    topology(run)?;
    let ml = format!("{LAN}.31:6881");
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let base = [NO_DEFAULTS, "--meet", MEET, "--mainline", &ml];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    pause(2);
    let invite = run.nano(None, &run.home(a), &["invite"])?.trim().to_string();
    let genesis = run.id(a);

    let t = Instant::now();
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    report("invitation, inviter up", run.until_connected(b, t));

    // The inviter is down while the newcomer starts, and comes up 20 s later.
    run.nano(None, &run.home(a), &["stop"])?;
    pause(2);
    let d = run.node("d", &[&base[..], &["--listen", &format!("{LAN}.13:3333"), "join", &invite]].concat())?;
    pause(20);
    run.nano(Some("a"), &run.home(a), &["start"])?;
    let t = Instant::now();
    report("invitation, inviter up 20 s after the newcomer (from the inviter's start)", run.until_connected(d, t));

    let t = Instant::now();
    let c = run.node("c", &[&base[..], &["join", &invite]].concat())?;
    report("invitation behind NAT", run.until_connected(c, t));
    pause(30);

    let contacts = run.dir.join("contacts");
    std::fs::write(&contacts, format!("{LAN}.13:3333\n"))?;
    let contacts = contacts.to_string_lossy().into_owned();
    let quiet = |more: &[&str]| -> Vec<String> { [NO_DEFAULTS, "--no-nearby"].iter().chain(more).map(|s| (*s).to_string()).collect() };
    let paths: [(&'static str, &str, Vec<String>); 6] = [
        ("nlan", "beacon", vec![NO_DEFAULTS.into(), "--listen".into(), format!("{LAN}.21:3333")]),
        ("ndht", "dht", quiet(&["--listen", &format!("{LAN}.22:3333"), "--seed", &format!("{LAN}.12:3333")])),
        ("nml", "mainline", quiet(&["--listen", &format!("{LAN}.23:3333"), "--mainline", &ml])),
        ("nmeet", "meeting point", quiet(&["--meet", MEET])),
        ("nfile", "contact file", quiet(&["--contacts", &contacts])),
        ("ndef", "built-in sources", Vec::new()),
    ];
    for (name, path, extra) in &paths {
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        let t = Instant::now();
        let i = run.node(name, &[&["--genesis", &genesis][..], &extra, &["enter"]].concat())?;
        report(&format!("entry {path}"), run.until_connected(i, t));
    }
    for n in &run.nodes {
        run.nano(None, &n.home, &["status"])?;
    }
    Ok(())
}
