//! Tor taken away from a node that ran through it (`n333-lab tor-off BIN DIR
//! [OLD]`). `a` begins and `b` joins on the open segment; `v`, a home behind no
//! `--listen` as most are, joins through `333-mod-tor` over the stand-in Tor
//! (`crate::faketor`) with every built-in entry source left on, and carries
//! `333-mod-update`, which looks for new versions seconds after its start. Its
//! resolver is the router, so a name looked up shows on its link.
//!
//! A counter on `v`'s link counts what a node that forgot Tor would send with
//! this machine's own address: every UDP packet (names, the search for a router,
//! the BitTorrent DHT) and every TCP connection opened. The stand-in Tor is its
//! own exit on the same link, so its connections carry a mark and it asks names
//! of a resolver of its own ([`EXIT_DNS`]): neither is counted, and the count has
//! to be zero with Tor on, too. A capture of the link (`vv.pcap` in DIR) shows
//! what each packet was.
//!
//! Phases: Tor dies, comes back, is switched off, the node restarts, the home
//! network's own interface is picked as the VPN, Tor is switched on again,
//! removed, added again, the whole `modules` folder is deleted, the name is
//! restored from its backup into a new folder that never had Tor. Last, the
//! control: `direct` says what it shows and still sends nothing, `direct yes`
//! connects, and the counter sees it.
//!
//! With OLD (an older `333-nano`), `v` runs on that release and its Tor is
//! switched off there; then BIN takes over, as an update does. With OLD given as
//! BIN too, the run shows what that release sends.

use crate::faketor::EXIT_MARK;
use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// How long each phase counts: past the first look of `333-mod-update` and the
/// first tries of every entry source.
const WATCH: u64 = 20;

/// The last byte of the resolver only the stand-in Tor asks.
const EXIT_DNS: u8 = 2;

/// The run; `Err` for a broken lab, and when anything left `v` while it was held.
///
/// # Errors
/// When the namespaces or the processes cannot be set up, or on a leak.
pub(crate) fn tor_off_run(bin: &str, dir: &Path, old: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, old);
    run.stop();
    kill_tor(dir);
    let leaked = result?;
    println!("TOR-OFF: {leaked} packets and connections left v by the node itself before its user chose to");
    if leaked == 0 { Ok(()) } else { Err(io::Error::other("a node that ran through Tor went out without it")) }
}

/// Ends the stand-in Tor of this run (its command names the run's folder).
fn kill_tor(dir: &Path) {
    let dir = dir.to_string_lossy();
    for p in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let words = std::fs::read(p.path().join("cmdline")).unwrap_or_default();
        let words: Vec<String> = words.split(|b| *b == 0).map(|w| String::from_utf8_lossy(w).into_owned()).collect();
        if words.iter().any(|w| w == "fake-tor") && words.iter().any(|w| *w == dir) {
            let _ = netns::sh(&["kill", "-9", &p.file_name().to_string_lossy()]);
        }
    }
}

/// The counters on `v`'s link, IPv6 off on it so the kernel's own neighbour
/// messages do not show.
fn counter() -> io::Result<()> {
    netns::ns("v", &["sysctl", "-qw", "net.ipv6.conf.vv.disable_ipv6=1"])?;
    let rules = format!(
        "table inet leak {{\n counter datagrams {{}}\n counter opened {{}}\n chain out {{\n  type filter hook output priority 0;\n  meta mark {EXIT_MARK} accept\n  ip daddr {LAN}.{EXIT_DNS} accept\n  oifname \"vv\" meta l4proto udp counter name datagrams accept\n  oifname \"vv\" tcp flags & (syn|ack) == syn counter name opened accept\n }}\n}}\n"
    );
    netns::ns_input("v", &["nft", "-f", "-"], &rules).map(drop)
}

/// What a named counter saw since it was last read, and resets it.
fn take(name: &str) -> u64 {
    let out = netns::ns("v", &["nft", "reset", "counter", "inet", "leak", name]).unwrap_or_default();
    out.split_whitespace().skip_while(|w| *w != "packets").nth(1).and_then(|n| n.parse().ok()).unwrap_or(u64::MAX / 4)
}

/// `v`: its home, and what it sent in the phases that must be silent.
struct Watched {
    home: PathBuf,
    leaked: u64,
}

impl Watched {
    /// Does `act`, watches the link for [`WATCH`] seconds and prints what left;
    /// `held`: nothing may.
    fn phase(&mut self, run: &Run, name: &str, held: bool, act: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<u64> {
        take("datagrams");
        take("opened");
        act(&self.home)?;
        pause(WATCH);
        let (udp, opened) = (take("datagrams"), take("opened"));
        let said = netns::sh(&[&run.bin, "--home", &self.home.to_string_lossy(), "status"]).unwrap_or_default();
        println!("TOR-OFF {name}: {udp} UDP packets and {opened} TCP connections left v; status: {}", said.lines().next().unwrap_or("(not running)"));
        if held {
            self.leaked += udp + opened;
        }
        Ok(udp + opened)
    }
}

/// Until `v`'s status says its Tor is ready, a minute at most.
fn until_ready(run: &Run, home: &Path) -> io::Result<()> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(60) {
        if netns::sh(&[&run.bin, "--home", &home.to_string_lossy(), "status"]).is_ok_and(|s| s.contains("Through tor: ready")) {
            return Ok(());
        }
        pause(1);
    }
    Err(io::Error::other("the stand-in Tor never was ready"))
}

/// The namespaces, the counters and the capture.
fn network(run: &mut Run) -> io::Result<()> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    // The same file `names` mounted: names are asked of the router, on the link.
    std::fs::write(run.dir.join("resolv.conf"), format!("nameserver {LAN}.1\noptions timeout:1 attempts:1\n"))?;
    for (name, last) in [("a", 11), ("b", 12), ("v", 15)] {
        open_host(name, last)?;
        netns::ns(name, &["ip", "route", "add", "default", "via", &format!("{LAN}.1")])?;
    }
    counter()?;
    let cap = run.dir.join("vv.pcap");
    let dump = netns::spawn("v", &["tcpdump", "-i", "vv", "-nn", "-U", "-Z", "root", "-w", &cap.to_string_lossy()], &run.dir.join("tcpdump.log"))?;
    run.helpers.push(dump);
    Ok(())
}

fn scene(run: &mut Run, old: Option<&str>) -> io::Result<u64> {
    network(run)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;

    let new = run.bin.clone();
    let v = joins(run, old, &invite, &epoch)?;
    let id = run.id(v);
    let seen = run.seen_by_all(&[a, b], &id, 120);
    println!("TOR-OFF on: v counted by a and b after {}", seen.map_or_else(|| "more than 120 s".to_string(), |s| format!("{s:.0} s")));
    let mut w = Watched { home: run.home(v), leaked: 0 };
    w.phase(run, "Tor on", true, |_| Ok(()))?;
    let nano = |run: &Run, home: &Path, words: &[&str]| run.nano(Some("v"), home, words).map(drop);
    if old.is_some() {
        nano(run, &w.home, &["stop"])?;
        nano(run, &w.home, &["module", "off", "tor"])?;
        run.bin = new;
        w.phase(run, "switched off on the old release, then updated", true, |h| nano(run, h, &["start"]))?;
    } else {
        dies(run, &mut w)?;
        w.phase(run, "switched off", true, |h| nano(run, h, &["module", "off", "tor"]))?;
    }
    if w.leaked > 0 {
        // What it is was shown; the rest would only repeat it.
        return Ok(w.leaked);
    }
    w.phase(run, "restarted", true, |h| nano(run, h, &["stop"]).and_then(|()| nano(run, h, &["start"])))?;
    w.phase(run, "the home network picked as the VPN", true, |h| nano(run, h, &["vpn", "vv"]))?;
    nano(run, &w.home, &["vpn", "off"])?;
    nano(run, &w.home, &["module", "on", "tor"])?;
    until_ready(run, &w.home)?;
    w.phase(run, "removed", true, |h| nano(run, h, &["module", "remove", "tor"]))?;
    w.phase(run, "added again, Tor on", true, |h| nano(run, h, &["module", "add", "tor"]))?;
    until_ready(run, &w.home)?;
    w.phase(run, "the modules folder deleted", true, |h| {
        nano(run, h, &["stop"])?;
        std::fs::remove_dir_all(h.join("modules"))?;
        nano(run, h, &["start"])
    })?;
    restored(run, &mut w, v, &invite, &epoch)?;
    control(run, &mut w, &[a, b], &id)?;
    Ok(w.leaked)
}

/// Makes and starts `v`, with both modules, on the release OLD when given.
fn joins(run: &mut Run, old: Option<&str>, invite: &str, epoch: &str) -> io::Result<usize> {
    let (tor, key) = crate::invite::sign_module(run)?;
    let update = Path::new(&tor).with_file_name(Path::new(&tor).file_name().unwrap_or_default().to_string_lossy().replace("mod-tor", "mod-update"));
    crate::invite::tor_home(run, "v", &format!("{LAN}.15"), &key)?;
    own_resolver(run)?;
    let home = run.dir.join("v");
    run.nano(Some("v"), &home, &["module", "set", "update", "first", "3"])?;
    if let Some(o) = old {
        run.bin = o.to_string();
    }
    run.node("v", &["--epoch-seconds", epoch, "--with", &tor, "--with", &update.to_string_lossy(), "join", invite])
}

/// Gives `v`'s stand-in Tor a resolver of its own, in a mount namespace of its own.
fn own_resolver(run: &Run) -> io::Result<()> {
    let (script, inner, conf) = (run.dir.join("v-tor"), run.dir.join("v-tor-exit"), run.dir.join("exit-resolv.conf"));
    std::fs::rename(&script, &inner)?;
    std::fs::write(&conf, format!("nameserver {LAN}.{EXIT_DNS}\noptions timeout:1 attempts:1\n"))?;
    let line = format!("mount --bind {} /etc/resolv.conf && exec {} \"$@\"", conf.display(), inner.display());
    std::fs::write(&script, format!("#!/bin/sh\nexec unshare --mount sh -c '{line}' sh \"$@\"\n"))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
}

/// The stand-in Tor ends and cannot start again; then it can.
fn dies(run: &Run, w: &mut Watched) -> io::Result<()> {
    let script = run.dir.join("v-tor");
    let works = std::fs::read(&script)?;
    w.phase(run, "Tor dies", true, |_| {
        std::fs::write(&script, "#!/bin/sh\nexit 1\n")?;
        kill_tor(&run.dir);
        Ok(())
    })?;
    std::fs::write(&script, works)?;
    until_ready(run, &w.home)
}

/// The home is lost and its name restored into a new one, without Tor: the
/// restore itself goes out as its user asked, the name does not.
fn restored(run: &mut Run, w: &mut Watched, v: usize, invite: &str, epoch: &str) -> io::Result<()> {
    run.nano(Some("v"), &w.home, &["stop"])?;
    let (home, backup) = (run.dir.join("v2"), run.nodes.get(v).map(|n| format!("{}\n", n.backup)).unwrap_or_default());
    run.nano_input("v", &home, &["--epoch-seconds", epoch, "restore", invite], &backup)?;
    w.home.clone_from(&home);
    if let Some(n) = run.nodes.get_mut(v) {
        n.home = home;
    }
    w.phase(run, "restored without Tor", true, |h| run.nano(Some("v"), h, &["start"]).map(drop))?;
    Ok(())
}

/// The user chooses: `direct` alone sends nothing, `direct yes` connects, at the
/// next start too.
fn control(run: &Run, w: &mut Watched, watchers: &[usize], id: &str) -> io::Result<()> {
    let before: Vec<u32> = watchers.iter().map(|&i| run.present(i, id).unwrap_or(0)).collect();
    w.phase(run, "direct, asked only", true, |h| run.nano(Some("v"), h, &["direct"]).map(drop))?;
    let sent = w.phase(run, "direct yes (the control)", false, |h| run.nano(Some("v"), h, &["direct", "yes"]).map(drop))?;
    let again = w.phase(run, "restarted after the choice", false, |h| {
        run.nano(Some("v"), h, &["stop"])?;
        run.nano(Some("v"), h, &["start"]).map(drop)
    })?;
    pause(EPOCH * 2);
    let after: Vec<u32> = watchers.iter().map(|&i| run.present(i, id).unwrap_or(0)).collect();
    println!("TOR-OFF chosen: PRESENT of v at a and b went from {before:?} to {after:?}");
    let counted = before.iter().zip(&after).all(|(b, a)| a > b);
    if sent > 0 && again > 0 && counted { Ok(()) } else { Err(io::Error::other("the node did not connect after its user chose to")) }
}
