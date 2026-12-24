//! Tor and the VPN taken away from nodes that ran through them
//! (`n333-lab tor-off BIN DIR [OLD]`). `a` begins and `b` joins on the open
//! segment. `v`, a home behind no `--listen` as most are, joins through
//! `333-mod-tor` over the stand-in Tor (`crate::faketor`); `w` joins under the
//! VPN lock through a WireGuard tunnel to the router (`crate::vpn`). Both have
//! every built-in entry source left on and carry `333-mod-update`, which looks
//! for new versions seconds after its start, and both have a way straight out:
//! their resolver and their gateway are the router, on their own link.
//!
//! A counter on each link counts what a node that forgot its way would send with
//! this machine's own address: every UDP packet (names, the search for a router,
//! the BitTorrent DHT) and every TCP connection opened; beside it, every socket
//! of the node that others could reach. The stand-in Tor is its own exit on the
//! same link, so its connections carry a mark and it asks names of a resolver of
//! its own ([`EXIT_DNS`]): neither is counted, nor are the tunnel's own packets,
//! and all counts have to be zero with Tor and the VPN on, too. A capture of each
//! link (`v.pcap`, `w.pcap` in DIR) shows what a packet was.
//!
//! Each [`Road`] starts from the same home as it was when it ran well: it is put
//! back from a copy, the road takes the way away (a command its user typed, a
//! file lost or broken while the node was off), and the link is watched. What the
//! node says of it has to be on the first line of `333-nano status`.
//!
//! Last, the control: `direct yes` connects, and the counter sees it, so a zero
//! above means nothing left. The kill switch has scenes of its own there
//! (`crate::killswitch`).
//!
//! With OLD (an older `333-nano` with its modules beside it), `v` and `w` are
//! made and run by that release, which wrote no way down, and each road is what
//! happened before BIN started for the first time, as an update does it. With an
//! older release as BIN, the run shows what that release sends.

use crate::faketor::EXIT_MARK;
use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
pub(crate) const EPOCH: u64 = 20;

/// How long each road is watched: past the first look of `333-mod-update` and the
/// first tries of every entry source.
const WATCH: u64 = 12;

/// The last byte of the resolver only the stand-in Tor asks.
pub(crate) const EXIT_DNS: u8 = 2;

/// What the status of a node whose Tor is off, or whose way cannot be read, says.
const OFF: &str = "Not connected: Tor is off";
const LOST: &str = "Not connected: how this node connected";
const DOWN: &str = "VPN lock: wg0 is off";
/// What it says while Tor or the VPN is on or coming.
const ANY: &str = "";

/// One way Tor or the VPN goes.
struct Road {
    name: &'static str,
    /// Whether the node is off while it happens, and starts afterwards.
    asleep: bool,
    /// What the status says then.
    says: &'static str,
    act: fn(&Watched, &Run) -> io::Result<()>,
}

const fn live(name: &'static str, says: &'static str, act: fn(&Watched, &Run) -> io::Result<()>) -> Road {
    Road { name, asleep: false, says, act }
}

const fn asleep(name: &'static str, says: &'static str, act: fn(&Watched, &Run) -> io::Result<()>) -> Road {
    Road { name, asleep: true, says, act }
}

/// How `v` loses Tor. A way found later belongs here.
const TOR: &[Road] = &[
    live("Tor on", ANY, |_, _| Ok(())),
    live("Tor's program dies", ANY, |w, run| {
        std::fs::write(run.dir.join("v-tor"), "#!/bin/sh\nexit 1\n")?;
        w.kill("fake-tor")
    }),
    live("the module's program dies", ANY, |w, _| w.kill("333-mod-tor")),
    live("switched off", OFF, |w, run| w.nano(run, &["module", "off", "tor"])),
    live("removed", OFF, |w, run| w.nano(run, &["module", "remove", "tor"])),
    live("replaced while it runs, as an update does", ANY, |w, run| w.nano(run, &["module", "add", &w.tor])),
    live("switched off after the way file was deleted", OFF, |w, run| {
        let _ = w.lose(&["way"]);
        w.nano(run, &["module", "off", "tor"])
    }),
    live("switched off, then vpn off", OFF, |w, run| {
        w.nano(run, &["module", "off", "tor"])?;
        w.nano(run, &["vpn", "off"])
    }),
    live("switched off, then the home network picked as the VPN", OFF, |w, run| {
        w.nano(run, &["module", "off", "tor"])?;
        w.refused(run, &["vpn", "vv"])
    }),
    live("switched off, then only asked what direct is", OFF, |w, run| {
        w.nano(run, &["module", "off", "tor"])?;
        w.nano(run, &["direct"])
    }),
    asleep("switched off, then restarted", OFF, |w, _| w.switched_off()),
    asleep("the modules folder deleted", OFF, |w, _| w.lose(&["modules"])),
    asleep("the module's program deleted", ANY, |w, _| w.lose(&["modules/333-mod-tor"])),
    asleep("the module's program broken", ANY, |w, _| std::fs::write(w.home.join("modules/333-mod-tor"), "not a program")),
    asleep("the list of modules deleted", OFF, |w, _| w.lose(&["modules/installed"])),
    asleep("the list of modules emptied", OFF, |w, _| std::fs::write(w.home.join("modules/installed"), "")),
    asleep("the list of modules broken", OFF, |w, _| std::fs::write(w.home.join("modules/installed"), b"tor \xff\0\n")),
    asleep("the settings deleted", ANY, |w, _| w.lose(&["settings"])),
    asleep("the settings emptied, the modules folder deleted", OFF, |w, _| {
        std::fs::write(w.home.join("settings"), "")?;
        w.lose(&["modules"])
    }),
    asleep("the way file deleted, Tor switched off", OFF, |w, _| {
        w.switched_off()?;
        let _ = w.lose(&["way"]);
        Ok(())
    }),
    asleep("the way file cut short, Tor switched off", OFF, |w, _| {
        w.switched_off()?;
        std::fs::write(w.home.join("way"), "direct 17")
    }),
    asleep("the way file and the modules folder deleted", OFF, |w, _| {
        let _ = w.lose(&["way"]);
        w.lose(&["modules"])
    }),
    asleep("only the names and the settings brought to another folder", LOST, |w, _| w.keep(&["identities", "settings"])),
    asleep("only the names brought to another folder", LOST, |w, _| w.keep(&["identities"])),
];

/// How `w` loses its VPN. The tunnel is down in each, so nothing of the node may
/// leave at all.
const VPN: &[Road] = &[
    live("the VPN on", ANY, |_, _| Ok(())),
    live("the VPN off", DOWN, |_, _| tunnel_down()),
    live("vpn off", DOWN, |w, run| {
        w.refused(run, &["vpn", "off"])?;
        tunnel_down()
    }),
    live("the home network picked instead", DOWN, |w, run| {
        w.refused(run, &["vpn", "vw"])?;
        tunnel_down()
    }),
    asleep("the VPN off, then restarted", DOWN, |_, _| tunnel_down()),
    asleep("the settings without their vpn line", DOWN, |w, _| {
        let path = w.home.join("settings");
        let text: String = std::fs::read_to_string(&path)?.split_inclusive('\n').filter(|l| !l.starts_with("vpn ")).collect();
        std::fs::write(path, text)?;
        // A home that wrote no way down says nothing of a VPN then: not a loss it can tell.
        if w.home.join("way").exists() { tunnel_down() } else { Err(io::ErrorKind::Unsupported.into()) }
    }),
    asleep("the settings deleted", DOWN, |w, _| tunnel_down().and_then(|()| w.lose(&["settings"]))),
    asleep("the settings emptied", DOWN, |w, _| tunnel_down().and_then(|()| std::fs::write(w.home.join("settings"), ""))),
    asleep("the way file deleted", DOWN, |w, _| {
        let _ = w.lose(&["way"]);
        tunnel_down()
    }),
    asleep("the way file and the settings deleted", LOST, |w, _| {
        let _ = w.lose(&["way"]);
        tunnel_down().and_then(|()| w.lose(&["settings"]))
    }),
];

/// The run; `Err` for a broken lab, and when anything left `v` or `w` while it
/// may not.
///
/// # Errors
/// When the namespaces or the processes cannot be set up, or on a leak.
pub(crate) fn tor_off_run(bin: &str, dir: &Path, old: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run, old);
    run.stop();
    let _ = kill_all(&dir.to_string_lossy(), "");
    let wrong = result?;
    println!("TOR-OFF: {wrong} roads sent something before the user chose to, or did not say why nothing is sent");
    if wrong == 0 { Ok(()) } else { Err(io::Error::other("a node that ran through Tor or a VPN went out without it")) }
}

/// Ends every process whose words hold `one` and `two`; whether one ran.
pub(crate) fn kill_all(one: &str, two: &str) -> bool {
    let me = std::process::id().to_string();
    let mut any = false;
    for p in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let words = String::from_utf8_lossy(&std::fs::read(p.path().join("cmdline")).unwrap_or_default()).into_owned();
        let pid = p.file_name().to_string_lossy().into_owned();
        if pid != me && !words.contains("tcpdump") && !words.contains("tor-off") && words.contains(one) && words.contains(two) {
            any |= netns::sh(&["kill", "-9", &pid]).is_ok();
        }
    }
    any
}

pub(crate) fn tunnel_down() -> io::Result<()> {
    netns::ns("w", &["ip", "link", "del", "wg0"]).map(drop)
}

/// The counters on the link of `host`, IPv6 off on it so the kernel's own
/// neighbour messages do not show.
pub(crate) fn counter(host: &str) -> io::Result<()> {
    netns::ns(host, &["sysctl", "-qw", &format!("net.ipv6.conf.v{host}.disable_ipv6=1")])?;
    // A late packet of a connection that ended with the tunnel comes in once the tunnel
    // is back, and the kernel refuses it by itself, on whatever road leads to its sender:
    // no packet of the node, and with the tunnel's inner address, not this machine's.
    let refusal = format!("ip saddr {} tcp flags & rst == rst", crate::vpn::TUNNEL.1);
    let (link, tunnel) = (format!("oifname \"v{host}\""), crate::vpn::PORT);
    let rules = format!(
        "table inet leak {{\n counter datagrams {{}}\n counter opened {{}}\n counter others {{}}\n chain out {{\n  type filter hook output priority 0;\n  meta mark {EXIT_MARK} accept\n  ip daddr {LAN}.{EXIT_DNS} accept\n  {link} udp dport {tunnel} accept\n  {link} {refusal} accept\n  {link} meta l4proto udp counter name others\n  {link} tcp sport != 3333 counter name others\n  {link} meta l4proto udp counter name datagrams accept\n  {link} tcp flags & (syn|ack) == syn counter name opened accept\n }}\n}}\n"
    );
    netns::ns_input(host, &["nft", "-f", "-"], &rules).map(drop)
}

/// A node that may not go out by itself: its host, its home as it ran well, and
/// the roads that went wrong.
pub(crate) struct Watched {
    pub(crate) host: &'static str,
    pub(crate) home: PathBuf,
    /// The copy each road starts from.
    pub(crate) kept: PathBuf,
    /// The module file a user would add.
    pub(crate) tor: String,
    pub(crate) wrong: usize,
}

impl Watched {
    /// `host`, whose home is there already.
    pub(crate) fn of(host: &'static str, run: &Run) -> Self {
        Self { host, home: run.dir.join(host), kept: run.dir.join(format!("{host}.kept")), tor: String::new(), wrong: 0 }
    }

    pub(crate) fn nano(&self, run: &Run, words: &[&str]) -> io::Result<()> {
        run.nano(Some(self.host), &self.home, words).map(drop)
    }

    /// A command the node has to refuse.
    pub(crate) fn refused(&self, run: &Run, words: &[&str]) -> io::Result<()> {
        if self.nano(run, words).is_ok() { Err(io::Error::other(format!("{words:?} was not refused"))) } else { Ok(()) }
    }

    pub(crate) fn kill(&self, what: &str) -> io::Result<()> {
        if kill_all(what, "") { Ok(()) } else { Err(io::Error::other(format!("{what} did not run"))) }
    }

    /// Takes `names` out of the home.
    pub(crate) fn lose(&self, names: &[&str]) -> io::Result<()> {
        for n in names {
            let path = self.home.join(n);
            if path.is_dir() { std::fs::remove_dir_all(path)? } else { std::fs::remove_file(path)? }
        }
        Ok(())
    }

    /// Takes everything but `names` out of the home.
    fn keep(&self, names: &[&str]) -> io::Result<()> {
        for e in std::fs::read_dir(&self.home)?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !names.contains(&name.as_str()) {
                self.lose(&[&name])?;
            }
        }
        Ok(())
    }

    /// Tor switched off by the file, as a release that asked nothing left it.
    pub(crate) fn switched_off(&self) -> io::Result<()> {
        std::fs::write(self.home.join("modules/off"), "off tor\n")
    }

    /// Ends the node and everything it started, whatever state it is in.
    pub(crate) fn halt(&self, run: &Run) {
        let _ = netns::sh(&[&run.bin, "--home", &self.home.to_string_lossy(), "stop"]);
        let t = Instant::now();
        while kill_after(t) && self.runs() {
            std::thread::sleep(Duration::from_millis(100));
        }
        kill_all(&self.home.to_string_lossy(), "");
    }

    /// Whether a process of the home is there.
    fn runs(&self) -> bool {
        let home = self.home.to_string_lossy().into_owned();
        let words = |p: std::fs::DirEntry| String::from_utf8_lossy(&std::fs::read(p.path().join("cmdline")).unwrap_or_default()).into_owned();
        std::fs::read_dir("/proc").into_iter().flatten().flatten().map(words).any(|w| w.contains("333-") && w.contains(&home))
    }

    /// The node as it ran well, off, with its Tor program or its tunnel there.
    pub(crate) fn put_back(&self, run: &Run, tunnel: &Tunnel) -> io::Result<()> {
        self.halt(run);
        let _ = std::fs::remove_dir_all(&self.home);
        netns::sh(&["cp", "-a", &self.kept.to_string_lossy(), &self.home.to_string_lossy()])?;
        if self.host == "w" {
            let _ = tunnel_down();
            return crate::vpn::near_end("w", &tunnel.key, &tunnel.peer);
        }
        netns::sh(&["cp", "-a", &run.dir.join("v-tor.works").to_string_lossy(), &run.dir.join("v-tor").to_string_lossy()]).map(drop)
    }

    /// What the node says of itself; empty when none runs. One held up by a slow disk
    /// is asked again, a minute at most.
    pub(crate) fn status(&self, run: &Run) -> String {
        let t = Instant::now();
        loop {
            let said = netns::sh(&[&run.bin, "--home", &self.home.to_string_lossy(), "status"]).unwrap_or_default();
            if !said.is_empty() || t.elapsed() > Duration::from_secs(60) || !self.runs() {
                return said;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Until the status says its way is there, three minutes at most: a busy
    /// machine starts a Tor module slowly.
    pub(crate) fn until_ready(&self, run: &Run) -> io::Result<()> {
        let want = if self.host == "w" { "VPN lock: through wg0 only." } else { "Through tor: ready" };
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(180) {
            if self.status(run).contains(want) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let log = std::fs::read_to_string(self.home.join("modules/tor.log")).unwrap_or_default();
        Err(io::Error::other(format!("{}: no {want:?} within three minutes: {}\n{log}", self.host, self.status(run))))
    }

    /// What a named counter saw since it was last read, and resets it.
    pub(crate) fn take(&self, name: &str) -> u64 {
        let out = netns::ns(self.host, &["nft", "reset", "counter", "inet", "leak", name]).unwrap_or_default();
        out.split_whitespace().skip_while(|w| *w != "packets").nth(1).and_then(|n| n.parse().ok()).unwrap_or(u64::MAX / 4)
    }

    /// The sockets of 333's programs that something outside this host could reach
    /// other than through its tunnel.
    pub(crate) fn open_sockets(&self) -> u64 {
        let all = netns::ns(self.host, &["ss", "-H", "-tulnp"]).unwrap_or_default();
        let local = |l: &&str| {
            l.split_whitespace()
                .nth(4)
                .is_some_and(|a| a.starts_with("127.") || a.starts_with("[::1]") || a.contains("%wg0:") || a.starts_with(crate::vpn::TUNNEL.1))
        };
        all.lines().filter(|l| l.contains("(\"333-") && !local(l)).count() as u64
    }

    /// Does `act`, watches the link for [`WATCH`] seconds and prints what left;
    /// the number of it.
    fn watch(&self, run: &Run, name: &str, act: impl FnOnce() -> io::Result<()>) -> io::Result<u64> {
        self.take("datagrams");
        self.take("opened");
        act()?;
        pause(WATCH);
        let (udp, opened, sockets) = (self.take("datagrams"), self.take("opened"), self.open_sockets());
        let said = self.status(run);
        println!(
            "TOR-OFF {} | {name}: {udp} UDP packets, {opened} TCP connections, {sockets} sockets open to others | {}",
            self.host,
            said.lines().next().unwrap_or("(not running)")
        );
        if said.is_empty() {
            let log = std::fs::read_to_string(self.home.join("log")).unwrap_or_default();
            let end: Vec<&str> = log.lines().rev().take(12).collect();
            println!("  its log ends, newest first: {}", end.join("\n  "));
        }
        Ok(udp + opened + sockets)
    }

    /// Walks one road from the home as it ran well.
    fn walk(&mut self, run: &Run, road: &Road, tunnel: &Tunnel) -> io::Result<()> {
        self.put_back(run, tunnel)?;
        let (me, name) = (&*self, road.name);
        let left = if road.asleep {
            if (road.act)(me, run).is_err_and(|e| e.kind() == io::ErrorKind::Unsupported) {
                return Ok(());
            }
            // One that cannot start leaves nothing either.
            me.watch(run, name, || me.nano(run, &["start"]).or(Ok(())))?
        } else {
            me.nano(run, &["start"])?;
            me.until_ready(run)?;
            me.watch(run, name, || (road.act)(me, run))?
        };
        // The home of an older release cannot always tell whether it was Tor or a VPN it lost.
        let said = me.status(run);
        let says = said.starts_with(road.says) || !me.kept.join("way").exists() && said.starts_with(LOST);
        if left > 0 || !says {
            println!("TOR-OFF {} | {name}: FAILED{}", me.host, if says { "" } else { " (the status does not say why)" });
            self.wrong += 1;
        }
        Ok(())
    }
}

/// Whether to go on waiting for a node asked to stop at `t`.
fn kill_after(t: Instant) -> bool {
    t.elapsed() < Duration::from_secs(10)
}

/// `w`'s key file and the router's public key.
pub(crate) struct Tunnel {
    pub(crate) key: String,
    pub(crate) peer: String,
}

/// The namespaces, the tunnel, the counters and the captures.
fn network(run: &mut Run) -> io::Result<Tunnel> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    // The same file `names` mounted: names are asked of the router, on the link.
    std::fs::write(run.dir.join("resolv.conf"), format!("nameserver {LAN}.1\noptions timeout:1 attempts:1\n"))?;
    for (name, last) in [("a", 11), ("b", 12), ("v", 15), ("w", 16)] {
        open_host(name, last)?;
        netns::ns(name, &["ip", "route", "add", "default", "via", &format!("{LAN}.1"), "metric", "900"])?;
    }
    let ((rkey, rpub), (key, wpub)) = (crate::vpn::keys(&run.dir, "r")?, crate::vpn::keys(&run.dir, "w")?);
    crate::vpn::far_end(&rkey, &wpub)?;
    for host in ["v", "w"] {
        counter(host)?;
        let (link, cap) = (format!("v{host}"), run.dir.join(format!("{host}.pcap")));
        let log = run.dir.join(format!("tcpdump-{host}.log"));
        run.helpers.push(netns::spawn(host, &["tcpdump", "-i", &link, "-nn", "-U", "-Z", "root", "-w", &cap.to_string_lossy()], &log)?);
    }
    Ok(Tunnel { key, peer: rpub })
}

fn scene(run: &mut Run, old: Option<&str>) -> io::Result<usize> {
    let tunnel = network(run)?;
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", epoch.as_str(), NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    // A newcomer that comes before the inviter has a record of itself is dropped.
    pause(5);
    let b = run.node("b", &[&base[..], &["--listen", &format!("{LAN}.12:3333"), "join", &invite]].concat())?;

    let new = run.bin.clone();
    if let Some(o) = old {
        run.bin = o.to_string();
    }
    let (mut v, mut w, ids) = joins(run, &invite, &epoch, &tunnel)?;
    for id in &ids {
        let seen = run.seen_by_all(&[a, b], id, 120);
        println!("TOR-OFF on: counted by a and b after {}", seen.map_or_else(|| "more than 120 s".to_string(), |s| format!("{s:.0} s")));
    }
    for x in [&v, &w] {
        x.halt(run);
        std::fs::rename(&x.home, &x.kept)?;
    }
    run.bin = new;
    for (x, roads) in [(&mut v, TOR), (&mut w, VPN)] {
        // What an older release's home went through happened before this one ran.
        for road in roads.iter().filter(|r| old.is_none() || r.asleep) {
            if let Err(e) = x.walk(run, road, &tunnel) {
                println!("TOR-OFF {} | {}: FAILED ({e})", x.host, road.name);
                x.wrong += 1;
            }
        }
        x.halt(run);
    }
    if old.is_none() {
        returns(run, &v, &tunnel)?;
        restored(run, &mut v, &invite, &epoch)?;
    }
    for (x, id) in [(&v, &ids[0]), (&w, &ids[1])] {
        control(run, x, &tunnel, &[a, b], id)?;
        x.halt(run);
    }
    let switch = match old {
        None => crate::killswitch::scenes(run, [(&v, &ids[0]), (&w, &ids[1])], &tunnel, &[a, b]),
        Some(o) => crate::killswitch::updated(run, o, [&v, &w], &tunnel),
    };
    println!("KILL-SWITCH: {switch} scenes went wrong");
    Ok(v.wrong + w.wrong + switch)
}

/// Makes and starts `v` (through Tor) and `w` (through the VPN), both with the
/// update module; also their names.
fn joins(run: &mut Run, invite: &str, epoch: &str, tunnel: &Tunnel) -> io::Result<(Watched, Watched, [String; 2])> {
    let (tor, key) = crate::invite::sign_module(run)?;
    let update = tor.replace("mod-tor", "mod-update");
    crate::invite::tor_home(run, "v", &format!("{LAN}.15"), &key)?;
    own_resolver(run)?;
    crate::vpn::near_end("w", &tunnel.key, &tunnel.peer)?;
    let watched = |host: &'static str| Watched { host, home: run.dir.join(host), kept: run.dir.join(format!("{host}.kept")), tor: tor.clone(), wrong: 0 };
    let (v, w) = (watched("v"), watched("w"));
    w.nano(run, &["module", "source", "add", "http://lab.invalid", &key])?;
    w.nano(run, &["vpn", "wg0"])?;
    for x in [&v, &w] {
        x.nano(run, &["module", "set", "update", "first", "3"])?;
    }
    let iv = run.node("v", &["--epoch-seconds", epoch, "--with", &tor, "--with", &update, "join", invite])?;
    let iw = run.node("w", &["--epoch-seconds", epoch, "--with", &update, "join", invite])?;
    let ids = [run.id(iv), run.id(iw)];
    Ok((v, w, ids))
}

/// Gives `v`'s stand-in Tor a resolver of its own, in a mount namespace of its own.
pub(crate) fn own_resolver(run: &Run) -> io::Result<()> {
    let (script, inner, conf) = (run.dir.join("v-tor"), run.dir.join("v-tor-exit"), run.dir.join("exit-resolv.conf"));
    std::fs::rename(&script, &inner)?;
    std::fs::write(&conf, format!("nameserver {LAN}.{EXIT_DNS}\noptions timeout:1 attempts:1\n"))?;
    let line = format!("mount --bind {} /etc/resolv.conf && exec {} \"$@\"", conf.display(), inner.display());
    std::fs::write(&script, format!("#!/bin/sh\nexec unshare --mount sh -c '{line}' sh \"$@\"\n"))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))?;
    let works = run.dir.join("v-tor.works").to_string_lossy().into_owned();
    netns::sh(&["cp", "-a", &script.to_string_lossy(), &works])?;
    // A home that lost its settings runs the computer's own Tor, whose connections
    // would be counted as the node's: the stand-in takes its place here.
    for tor in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|p| p.join("tor")).filter(|t| t.is_file()) {
        netns::sh(&["mount", "--bind", &works, &tor.canonicalize()?.to_string_lossy()])?;
    }
    Ok(())
}

/// Switched off or removed by mistake, Tor is one command away, with no download.
fn returns(run: &Run, v: &Watched, tunnel: &Tunnel) -> io::Result<()> {
    v.put_back(run, tunnel)?;
    v.nano(run, &["start"])?;
    v.until_ready(run)?;
    for (away, back) in [("off", "on"), ("remove", "add")] {
        v.nano(run, &["module", away, "tor"])?;
        v.nano(run, &["module", back, "tor"])?;
        let t = Instant::now();
        v.until_ready(run)?;
        println!("TOR-OFF v | module {away}, then module {back}: through Tor again after {:.0} s", t.elapsed().as_secs_f64());
    }
    v.halt(run);
    Ok(())
}

/// The home is lost and its name restored into a new one without Tor: refused
/// until its user says how; asked to go directly, the restore does, and the name,
/// which has stated an onion address, is held back.
fn restored(run: &Run, v: &mut Watched, invite: &str, epoch: &str) -> io::Result<()> {
    let _ = std::fs::remove_dir_all(&v.home);
    let backup = run.nodes.iter().find(|n| n.name == "v").map(|n| format!("{}\n", n.backup)).unwrap_or_default();
    let restore = |words: &[&str]| run.nano_input("v", &v.home, &[&["--epoch-seconds", epoch], words, &["restore", invite]].concat(), &backup);
    let left = v.watch(run, "restored, not said how", || if restore(&[]).is_ok() { Err(io::Error::other("not refused")) } else { Ok(()) })?;
    restore(&["--direct"])?;
    let then = v.watch(run, "restored directly, then started", || v.nano(run, &["start"]))?;
    let says = v.status(run).starts_with(OFF);
    if left + then > 0 || !says {
        println!("TOR-OFF v | restored: FAILED");
        v.wrong += 1;
    }
    v.halt(run);
    Ok(())
}

/// The user chooses: `direct yes` connects, at the next start too.
fn control(run: &Run, x: &Watched, tunnel: &Tunnel, watchers: &[usize], id: &str) -> io::Result<()> {
    x.put_back(run, tunnel)?;
    if x.host == "w" {
        tunnel_down()?;
    }
    let before: Vec<u32> = watchers.iter().map(|&i| run.present(i, id).unwrap_or(0)).collect();
    x.nano(run, &["start"])?;
    let sent = x.watch(run, "direct yes (the control)", || x.nano(run, &["direct", "yes"]))?;
    x.halt(run);
    let again = x.watch(run, "restarted after the choice", || x.nano(run, &["start"]))?;
    pause(EPOCH * 2);
    let after: Vec<u32> = watchers.iter().map(|&i| run.present(i, id).unwrap_or(0)).collect();
    println!("TOR-OFF chosen: PRESENT of {} at a and b went from {before:?} to {after:?}", x.host);
    let counted = before.iter().zip(&after).all(|(b, a)| a > b);
    if sent > 0 && again > 0 && counted { Ok(()) } else { Err(io::Error::other("the node did not connect after its user chose to")) }
}
