//! The invitation run at the real epoch length: an inviter and a newcomer on open
//! hosts, once directly and once through `333-mod-tor` over the lab's stand-in Tor
//! (`crate::faketor`), made with the commands a user types (`--with` the module
//! file, a test source key). From the newcomer's `start` it times what a first
//! invitation is for: the newcomer chooses a neighbour, the inviter takes its leaf
//! in this epoch (the newcomer's "Nodes that took your prayer"), the inviter counts
//! it among the believers, and both say Connected. It also counts the times a Tor
//! node's journal holds a record with its machine's lab address.

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest a case waits for all it measures, in seconds.
const LIMIT: u64 = 900;

/// The module's file name as a signed source lists it.
const TOR_FILE: &str = concat!("333-mod-tor-", env!("CARGO_PKG_VERSION"), "-x86_64-linux");

/// The first number after `key` in `text`.
fn after(text: &str, key: &str) -> Option<u64> {
    let rest = text.split_once(key)?.1;
    let digits: String = rest.chars().skip_while(|c| !c.is_ascii_digit() && *c != '\n').take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// When each thing the owner asked about was first seen, in seconds from `start`.
#[derive(Default)]
struct Seen {
    neighbour: Option<f64>,
    took: Option<f64>,
    believer: Option<f64>,
    newcomer_connected: Option<f64>,
    inviter_connected: Option<f64>,
}

impl Seen {
    fn all(&self) -> bool {
        [self.neighbour, self.took, self.believer, self.newcomer_connected, self.inviter_connected].iter().all(Option::is_some)
    }

    fn report(&self, case: &str) {
        let show = |t: Option<f64>| t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.0} s"));
        println!("INVITE {case}: newcomer chose a neighbour {}", show(self.neighbour));
        println!("INVITE {case}: inviter took the newcomer's leaf {}", show(self.took));
        println!("INVITE {case}: inviter counts the newcomer a believer {}", show(self.believer));
        println!("INVITE {case}: newcomer says Connected {}", show(self.newcomer_connected));
        println!("INVITE {case}: inviter says Connected {}", show(self.inviter_connected));
    }
}

impl Run {
    fn status_of(&self, i: usize) -> String {
        netns::sh(&[&self.bin, "--home", &self.home(i).to_string_lossy(), "status"]).unwrap_or_default()
    }

    /// Watches inviter `a` and newcomer `b` from `t` until all is seen or the limit.
    fn watch_pair(&self, a: usize, b: usize, t: Instant) -> Seen {
        let mut s = Seen::default();
        while t.elapsed() < Duration::from_secs(LIMIT) && !s.all() {
            let (sa, sb) = (self.status_of(a), self.status_of(b));
            let now = Some(t.elapsed().as_secs_f64());
            let mark = |slot: &mut Option<f64>, yes: bool| {
                if yes && slot.is_none() {
                    *slot = now;
                }
            };
            mark(&mut s.neighbour, after(&sb, "Neighbours").is_some_and(|n| n >= 1));
            mark(&mut s.took, after(&sb, "Nodes that took your prayer:").is_some_and(|n| n >= 1));
            mark(&mut s.believer, after(&sa, "Believers seen:").is_some_and(|n| n >= 2));
            mark(&mut s.newcomer_connected, sb.starts_with("Connected"));
            mark(&mut s.inviter_connected, sa.starts_with("Connected"));
            pause(2);
        }
        s
    }
}

/// How often the journals under `homes` hold any of `addrs` (a record naming a
/// machine's own address).
fn plain_in_journals(homes: &[PathBuf], addrs: &[&str]) -> usize {
    let mut n = 0;
    for h in homes {
        let Ok(dir) = std::fs::read_dir(h.join("journal")) else { continue };
        for f in dir.flatten() {
            let bytes = std::fs::read(f.path()).unwrap_or_default();
            n += addrs.iter().map(|a| bytes.windows(a.len()).filter(|w| *w == a.as_bytes()).count()).sum::<usize>();
        }
    }
    n
}

/// The run; `Err` only for a broken lab.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn invite_run(bin: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run);
    run.stop();
    result
}

/// Signs the Tor module beside `333-nano`, and the update and mail modules when
/// they are there too, with a key made for this run; returns the Tor module's file and the key.
pub(crate) fn sign_module(run: &Run) -> io::Result<(String, String)> {
    let mods = run.dir.join("mods");
    std::fs::create_dir_all(&mods)?;
    let beside = |n: &str| Path::new(&run.bin).with_file_name(n).to_string_lossy().into_owned();
    std::fs::copy(beside("333-mod-tor"), mods.join(TOR_FILE))?;
    for other in ["mod-update", "mod-mail"] {
        let program = beside(&format!("333-{other}"));
        if Path::new(&program).is_file() {
            std::fs::copy(program, mods.join(TOR_FILE.replace("mod-tor", other)))?;
        }
    }
    let seed = run.dir.join("source.seed").to_string_lossy().into_owned();
    let key = netns::sh(&[&beside("n333-sign"), "keygen", &seed])?.trim().to_string();
    netns::sh(&[&beside("n333-sign"), "manifest", &seed, &mods.to_string_lossy()])?;
    Ok((mods.join(TOR_FILE).to_string_lossy().into_owned(), key))
}

/// Prepares home `name` for Tor before its identity: the source key and the
/// stand-in `tor` program (a script that starts `n333-lab fake-tor`).
pub(crate) fn tor_home(run: &Run, name: &str, ip: &str, key: &str) -> io::Result<()> {
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    let script = run.dir.join(format!("{name}-tor"));
    std::fs::write(&script, format!("#!/bin/sh\nexec {me} fake-tor {} {ip} \"$@\"\n", run.dir.display()))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))?;
    let home = run.dir.join(name);
    run.nano(Some(name), &home, &["module", "source", "add", "http://lab.invalid", key])?;
    run.nano(Some(name), &home, &["module", "set", "tor", "tor", &script.to_string_lossy()])?;
    Ok(())
}

/// The invitation of node `i` once it names an address of the `onion` kind or
/// not, within a minute.
pub(crate) fn invitation(run: &Run, i: usize, onion: bool) -> io::Result<String> {
    let t = Instant::now();
    loop {
        let line = run.nano(None, &run.home(i), &["invite"]).unwrap_or_default().trim().to_string();
        if line.starts_with("3331") && line.contains(".onion") == onion {
            return Ok(line);
        }
        if t.elapsed() > Duration::from_secs(60) {
            return Err(io::Error::other(format!("no invitation: {line}")));
        }
        pause(1);
    }
}

fn scene(run: &mut Run) -> io::Result<()> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    for (name, last) in [("a", 11), ("b", 12), ("ta", 21), ("tb", 22)] {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let file = file.to_string_lossy().into_owned();
    let quiet = [NO_DEFAULTS, "--no-nearby"];

    let a = run.node("a", &[&quiet[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file]].concat())?;
    let invite = invitation(run, a, false)?;
    let t = Instant::now();
    let b = run.node("b", &[&quiet[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;
    run.watch_pair(a, b, t).report("direct");
    run.nano(None, &run.home(a), &["status"])?;
    run.nano(None, &run.home(b), &["status"])?;
    crate::wire::report(run, a, 3);
    run.halt(b)?;
    run.halt(a)?;

    // Through Tor, with the commands the server run used (--listen included).
    let (module, key) = sign_module(run)?;
    tor_home(run, "ta", &format!("{LAN}.21"), &key)?;
    tor_home(run, "tb", &format!("{LAN}.22"), &key)?;
    let ta = run.node("ta", &[&quiet[..], &["--listen", &format!("{LAN}.21:3333"), "--with", &module, "begin", &file]].concat())?;
    let invite = invitation(run, ta, true)?;
    let t = Instant::now();
    let tb = run.node("tb", &[&quiet[..], &["--listen", &format!("{LAN}.22:3333"), "--with", &module, "join", &invite]].concat())?;
    run.watch_pair(ta, tb, t).report("tor");
    run.nano(None, &run.home(ta), &["status"])?;
    run.nano(None, &run.home(tb), &["status"])?;
    let plain = plain_in_journals(&[run.home(ta), run.home(tb)], &[&format!("{LAN}.21:3333"), &format!("{LAN}.22:3333")]);
    crate::wire::report(run, ta, 3);
    println!("INVITE tor: records naming a Tor node's lab address in their journals: {plain}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::after;

    #[test]
    fn reads_the_numbers_a_user_reads() {
        assert_eq!(after("Connected. Neighbours: 2. Nodes", "Neighbours"), Some(2));
        assert_eq!(after("Neighbours this round: none yet.\nBelievers seen: 3", "Neighbours"), None);
        assert_eq!(after("Nodes that took your prayer: 1 this round", "Nodes that took your prayer:"), Some(1));
    }
}
