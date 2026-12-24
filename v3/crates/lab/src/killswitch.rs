//! The kill switch turned off and on (part of `n333-lab tor-off`), on the homes,
//! the links and the counters of `crate::toroff`: with it on nothing leaves,
//! however it came to be on, and with it off the node goes on directly while its
//! way is gone. That the second is counted shows that the first is not blind.

use crate::netns;
use crate::run::{Run, pause};
use crate::toroff::{Tunnel, Watched, kill_all, tunnel_down};
use std::io;
use std::time::{Duration, Instant};

/// How long a node is watched whose way went off, or that starts without it: past
/// the wait for a VPN and for a Tor to come back (`n333_run_std`'s `fallback`).
const LONG: u64 = 40;

/// How long one that could go out at once is.
const SHORT: u64 = 12;

/// What the status of a node says first while it goes round its way.
const DIRECT: &str = "Connecting directly";

/// What a scene expects of the link.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    Nothing,
    /// Nothing at all, not even the end of a connection.
    Silence,
    Direct,
}

/// What a home has gone through while its node was off and its kill switch too.
type Harm = (&'static str, Want, fn(&Watched) -> io::Result<()>);

const ASLEEP: &[Harm] = &[
    ("off, started without its way (the control)", Want::Direct, |_| Ok(())),
    ("off, then the kill-switch file deleted", Want::Nothing, |x| x.lose(&["kill-switch"])),
    ("off, then the kill-switch file emptied", Want::Nothing, |x| std::fs::write(x.home.join("kill-switch"), "")),
    ("off, then the kill-switch file cut short", Want::Nothing, |x| {
        let path = x.home.join("kill-switch");
        let text = std::fs::read(&path)?;
        std::fs::write(&path, text.get(..text.len() - 1).unwrap_or_default())
    }),
    ("off, then the kill-switch file broken", Want::Nothing, |x| std::fs::write(x.home.join("kill-switch"), b"off \xff\0\n")),
    ("off, then the way file deleted", Want::Nothing, |x| x.lose(&["way"])),
    ("off, then the way file cut short", Want::Nothing, |x| {
        let path = x.home.join("way");
        let text = std::fs::read(&path)?;
        std::fs::write(&path, text.get(..text.len() - 1).unwrap_or_default())
    }),
];

/// One host and what its scenes need.
struct Scenes<'a> {
    x: &'a Watched,
    run: &'a Run,
    tunnel: &'a Tunnel,
    wrong: usize,
}

impl Scenes<'_> {
    /// The node as it ran well, running, with its kill switch off or on.
    fn runs(&self, off: bool) -> io::Result<()> {
        self.x.put_back(self.run, self.tunnel)?;
        self.x.nano(self.run, &["start"])?;
        self.x.until_ready(self.run)?;
        if off { self.off() } else { Ok(()) }
    }

    /// Turns the kill switch off. Through Tor it asks first, and changes nothing by that.
    fn off(&self) -> io::Result<()> {
        if self.x.host == "v" {
            self.x.refused(self.run, &["kill-switch", "off"])?;
            if !self.is_on()? {
                return Err(io::Error::other("off before its user confirmed it"));
            }
            return self.x.nano(self.run, &["kill-switch", "off", "yes"]);
        }
        self.x.nano(self.run, &["kill-switch", "off"])
    }

    fn on(&self) -> io::Result<()> {
        self.x.nano(self.run, &["kill-switch", "on"])
    }

    fn is_on(&self) -> io::Result<bool> {
        Ok(self.run.nano(Some(self.x.host), &self.x.home, &["kill-switch"])?.starts_with("Kill switch: on"))
    }

    /// Takes Tor's program or the tunnel away.
    fn gone(&self) -> io::Result<()> {
        if self.x.host == "w" {
            return tunnel_down();
        }
        std::fs::write(self.run.dir.join("v-tor"), "#!/bin/sh\nexit 1\n")?;
        self.x.kill("fake-tor")
    }

    /// The same before the node starts: the tunnel down, or Tor switched off.
    fn gone_asleep(&self) -> io::Result<()> {
        if self.x.host == "w" { tunnel_down() } else { self.x.switched_off() }
    }

    fn back(&self) -> io::Result<()> {
        if self.x.host == "w" {
            return crate::vpn::near_end("w", &self.tunnel.key, &self.tunnel.peer);
        }
        let of = |n: &str| self.run.dir.join(n).to_string_lossy().into_owned();
        netns::sh(&["cp", "-a", &of("v-tor.works"), &of("v-tor")]).map(drop)
    }

    /// Until the node says that it goes round its way.
    fn until_direct(&self) -> io::Result<()> {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(120) {
            if self.x.status(self.run).starts_with(DIRECT) {
                println!("KILL-SWITCH {}: goes directly after {:.0} s", self.x.host, t.elapsed().as_secs_f64());
                return Ok(());
            }
            pause(1);
        }
        Err(io::Error::other(format!("does not go round its way: {}", self.x.status(self.run))))
    }

    /// The node going round its way, which is gone.
    fn goes_round(&self) -> io::Result<()> {
        self.runs(true)?;
        self.gone()?;
        self.until_direct()
    }

    /// Watches the link from now for `seconds` and says whether it was as `want` has it.
    fn judge(&mut self, name: &str, want: Want, seconds: u64) {
        let x = self.x;
        for c in ["datagrams", "opened", "others"] {
            x.take(c);
        }
        self.told(name, want, seconds);
    }

    /// The same, counting from the last [`Self::judge`] or [`Self::zero`] on.
    fn told(&mut self, name: &str, want: Want, seconds: u64) {
        pause(seconds);
        let x = self.x;
        let (udp, opened, all, sockets) = (x.take("datagrams"), x.take("opened"), x.take("others"), x.open_sockets());
        let said = x.status(self.run);
        let first = said.lines().next().unwrap_or("(not running)");
        let right = match want {
            Want::Nothing => udp + opened + sockets == 0 && !said.starts_with(DIRECT),
            Want::Silence => udp + opened + sockets + all == 0 && !said.starts_with(DIRECT),
            Want::Direct => udp + opened > 0 && said.starts_with(DIRECT),
        };
        println!(
            "KILL-SWITCH {} | {name}: {udp} UDP packets, {opened} TCP connections, {all} packets in all, {sockets} sockets open to others | {}{first}",
            x.host,
            if right { "" } else { "FAILED | " }
        );
        self.wrong += usize::from(!right);
    }

    fn zero(&self) {
        for c in ["datagrams", "opened", "others"] {
            self.x.take(c);
        }
    }

    /// Does `scene`; one that cannot be set up went wrong.
    fn scene(&mut self, name: &str, scene: impl FnOnce(&mut Self) -> io::Result<()>) {
        if let Err(e) = scene(self) {
            println!("KILL-SWITCH {} | {name}: FAILED ({e})", self.x.host);
            self.wrong += 1;
        }
    }

    /// A download typed by the user while nothing may leave.
    fn download(&self) {
        let _ = self.x.nano(self.run, &["module", "add", "meet"]);
    }

    /// Kills the node (and with `all` the command too) `ms` after a command
    /// that turns the kill switch on began, in a node that goes round its way.
    fn dies(&mut self, ms: u64, all: bool) -> io::Result<()> {
        self.goes_round()?;
        let home = self.x.home.to_string_lossy().into_owned();
        let mut cmd = netns::spawn(self.x.host, &[&self.run.bin, "--home", &home, "kill-switch", "on"], &self.run.dir.join("on.log"))?;
        std::thread::sleep(Duration::from_millis(ms));
        kill_all(&home, if all { "" } else { "\0run" });
        let _ = cmd.wait();
        kill_all(&home, "");
        self.zero();
        let on = self.is_on()?;
        self.x.nano(self.run, &["start"])?;
        let what = if all { "the node and the command killed" } else { "the node killed" };
        let (then, want) = if on { ("on", Want::Nothing) } else { ("still off", Want::Direct) };
        if !on {
            // How long it waits for its way first is not what this scene is about.
            self.until_direct()?;
        }
        self.told(&format!("turned on, {what} {ms} ms later ({then}), then started"), want, LONG);
        Ok(())
    }

    fn all(&mut self, watchers: &[usize], id: &str) {
        self.gone_awake(watchers, id);
        self.turned_on();
        self.asleep();
        self.x.halt(self.run);
    }

    /// The way of a running node goes, with its kill switch on, off, and on again.
    fn gone_awake(&mut self, watchers: &[usize], id: &str) {
        self.scene("on, its way gone", |s| {
            s.runs(false)?;
            s.zero();
            s.gone()?;
            s.download();
            s.told("on, its way gone", Want::Nothing, LONG);
            Ok(())
        });
        self.scene("off, its way gone", |s| {
            s.runs(true)?;
            let count = |s: &Self| -> Vec<u32> { watchers.iter().map(|&i| s.run.present(i, id).unwrap_or(0)).collect() };
            s.zero();
            s.gone()?;
            s.until_direct()?;
            let before = count(s);
            s.download();
            s.told("off, its way gone", Want::Direct, SHORT);
            pause(crate::toroff::EPOCH * 2);
            let after = count(s);
            println!("KILL-SWITCH {}: PRESENT at a and b while it goes directly went from {before:?} to {after:?}", s.x.host);
            s.wrong += usize::from(!before.iter().zip(&after).all(|(b, a)| a > b));
            s.back()?;
            s.x.until_ready(s.run)?;
            s.judge("off, its way back", Want::Silence, SHORT);
            Ok(())
        });
        self.scene("off, on again, then its way gone", |s| {
            s.runs(true)?;
            s.on()?;
            s.zero();
            s.gone()?;
            s.download();
            s.told("off, on again, then its way gone", Want::Nothing, LONG);
            Ok(())
        });
    }

    /// A node that goes directly stops at once.
    fn turned_on(&mut self) {
        self.scene("turned on while it goes directly", |s| {
            s.goes_round()?;
            s.on()?;
            s.judge("turned on while it goes directly", Want::Silence, SHORT);
            Ok(())
        });
        self.scene("the kill-switch file deleted while it goes directly", |s| {
            s.goes_round()?;
            s.x.lose(&["kill-switch"])?;
            pause(2);
            s.judge("the kill-switch file deleted while it goes directly", Want::Silence, SHORT);
            Ok(())
        });
        if self.x.host == "v" {
            self.scene("off, then Tor switched off and on", |s| {
                s.runs(true)?;
                s.zero();
                s.x.nano(s.run, &["module", "off", "tor"])?;
                s.told("off, then Tor switched off", Want::Direct, SHORT);
                s.x.nano(s.run, &["module", "on", "tor"])?;
                s.x.until_ready(s.run)?;
                s.judge("off, then Tor switched on again", Want::Silence, SHORT);
                Ok(())
            });
        }
    }

    /// The way goes and the files are harmed while the node is stopped, and the node
    /// dies as its kill switch is turned on.
    fn asleep(&mut self) {
        for (name, want, harm) in ASLEEP {
            self.scene(name, |s| {
                s.x.put_back(s.run, s.tunnel)?;
                s.off()?;
                s.gone_asleep()?;
                harm(s.x)?;
                s.zero();
                s.x.nano(s.run, &["start"])?;
                s.told(name, *want, if s.x.host == "w" { LONG } else { SHORT });
                Ok(())
            });
        }
        for (ms, all) in [(0, false), (30, false), (10, true)] {
            self.scene("turned on as the node dies", |s| s.dies(ms, all));
        }
    }

    /// A home of the release `old`: on after the update, and as it was with that
    /// release again after its user turned the kill switch off, if it can hold a node.
    fn updated(&mut self, old: &Run) {
        self.scene("updated, its way gone", |s| {
            s.runs(false)?;
            if !s.is_on()? {
                return Err(io::Error::other("the kill switch is off after an update"));
            }
            s.zero();
            s.gone()?;
            s.told("updated, its way gone", Want::Nothing, LONG);
            Ok(())
        });
        if self.x.kept.join("way").exists() {
            self.scene("off, then the older release again", |s| {
                s.x.put_back(s.run, s.tunnel)?;
                s.off()?;
                s.x.nano(old, &["start"])?;
                s.x.until_ready(old)?;
                s.zero();
                s.gone()?;
                s.told("off, then the older release again, its way gone", Want::Nothing, LONG);
                Ok(())
            });
        }
        self.x.halt(self.run);
    }
}

/// Every scene on `v` and `w` at the same time; how many went wrong.
pub(crate) fn scenes(run: &Run, hosts: [(&Watched, &str); 2], tunnel: &Tunnel, watchers: &[usize]) -> usize {
    std::thread::scope(|s| {
        let of = |(x, id): (&Watched, &str)| {
            let mut scenes = Scenes { x, run, tunnel, wrong: 0 };
            scenes.all(watchers, id);
            scenes.wrong
        };
        let running = hosts.map(|h| s.spawn(move || of(h)));
        running.into_iter().map(|t| t.join().unwrap_or(1)).sum()
    })
}

/// The scenes of homes that the release `old` made; how many went wrong.
pub(crate) fn updated(run: &Run, old: &str, hosts: [&Watched; 2], tunnel: &Tunnel) -> usize {
    // Not `Run::new`, which empties the directory both share.
    let older = Run { bin: old.to_string(), dir: run.dir.clone(), nodes: Vec::new(), helpers: Vec::new() };
    let mut wrong = 0;
    for x in hosts {
        let mut scenes = Scenes { x, run, tunnel, wrong: 0 };
        scenes.updated(&older);
        wrong += scenes.wrong;
    }
    wrong
}
