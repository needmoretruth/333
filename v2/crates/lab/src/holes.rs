//! `n333-lab holes DIR`: how often two hosts behind each pair of home routers
//! (`crate::natlab`) reach each other by TCP simultaneous open and by UDP hole
//! punching, each side starting from the address a rendezvous host saw, with no
//! port prediction. It answers whether a UDP path would connect pairs TCP cannot
//! (the owner's question of 2026-11-30): run inside `unshare -rn --mount`.
//!
//! `n333-lab holes-rv ADDR` is the rendezvous; `n333-lab holes-client RV TAG`
//! is one side, printing `CONNECT`, `LISTEN` and `UDP` lines, each `ok|fail MS`.

use crate::natlab::{self, Kind};
use crate::netns;
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::Path;
use std::time::{Duration, Instant};

/// How long each side tries, as `n333_run_std::punch` does.
const TRY: Duration = Duration::from_secs(5);
const ATTEMPT: Duration = Duration::from_millis(1500);
const AGAIN: Duration = Duration::from_millis(150);

/// The rendezvous host's address.
const RV: &str = "203.0.113.5:4000";

/// The rendezvous: pairs the two clients of a tag and tells each the other's
/// outside address, over TCP (one line) and over UDP (one datagram).
pub(crate) fn rendezvous(addr: &str) -> io::Result<()> {
    let udp = UdpSocket::bind(addr)?;
    std::thread::spawn(move || {
        let mut seen: HashMap<String, Vec<SocketAddr>> = HashMap::new();
        let mut buf = [0u8; 256];
        while let Ok((n, from)) = udp.recv_from(&mut buf) {
            let tag = String::from_utf8_lossy(buf.get(..n).unwrap_or_default()).into_owned();
            let both = seen.entry(tag).or_default();
            if !both.contains(&from) && both.len() < 2 {
                both.push(from);
            }
            if let Some(other) = both.iter().find(|a| **a != from).filter(|_| both.len() == 2) {
                let _ = udp.send_to(other.to_string().as_bytes(), from);
            }
        }
    });
    let mut waiting: HashMap<String, (TcpStream, SocketAddr)> = HashMap::new();
    for s in TcpListener::bind(addr)?.incoming() {
        let mut s = s?;
        let from = s.peer_addr()?;
        let mut tag = String::new();
        BufReader::new(s.try_clone()?).read_line(&mut tag)?;
        match waiting.remove(tag.trim()) {
            Some((mut first, at)) => {
                writeln!(first, "{from}")?;
                writeln!(s, "{at}")?;
                // Kept open until both sides are done: closing it could free the
                // router's mapping of the port.
                std::thread::spawn(move || {
                    std::thread::sleep(3 * TRY);
                    drop((first, s));
                });
            }
            None => drop(waiting.insert(tag.trim().to_string(), (s, from))),
        }
    }
    Ok(())
}

fn shared(local: SocketAddr) -> io::Result<Socket> {
    let s = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    s.set_reuse_address(true)?;
    s.set_reuse_port(true)?;
    s.bind(&local.into())?;
    Ok(s)
}

/// TCP: the rendezvous connection and the meeting share one local port; with
/// `listen` the port also takes a connection from the peer's address (any port),
/// as `n333_run_std::punch::meet` does.
fn tcp(rv: SocketAddr, tag: &str, listen: bool) -> io::Result<(bool, u128)> {
    let to_rv = shared("0.0.0.0:0".parse().map_err(io::Error::other)?)?;
    let local = to_rv.local_addr()?.as_socket().ok_or_else(|| io::Error::other("no local address"))?;
    to_rv.connect(&rv.into())?;
    let mut to_rv: TcpStream = to_rv.into();
    writeln!(to_rv, "{tag}")?;
    let mut line = String::new();
    BufReader::new(to_rv.try_clone()?).read_line(&mut line)?;
    let peer: SocketAddr = line.trim().parse().map_err(io::Error::other)?;
    let t = Instant::now();
    let (tx, rx) = std::sync::mpsc::channel();
    if listen {
        let l = shared(local)?;
        l.listen(4)?;
        let l: TcpListener = l.into();
        std::thread::spawn(move || {
            while let Ok((s, at)) = l.accept() {
                if at.ip() == peer.ip() {
                    let _ = tx.send(t.elapsed().as_millis());
                    std::thread::sleep(TRY);
                    drop(s);
                }
            }
        });
    }
    while t.elapsed() < TRY {
        let s = shared(local)?;
        if s.connect_timeout(&peer.into(), ATTEMPT).is_ok() {
            return Ok((true, t.elapsed().as_millis()));
        }
        if let Ok(ms) = rx.recv_timeout(AGAIN) {
            return Ok((true, ms));
        }
    }
    Ok((false, t.elapsed().as_millis()))
}

/// UDP: probes to the address the rendezvous saw until one arrives from the
/// peer's address (any port), then a little longer so the peer hears too.
fn udp(rv: SocketAddr, tag: &str) -> io::Result<(bool, u128)> {
    let s = UdpSocket::bind("0.0.0.0:0")?;
    s.set_read_timeout(Some(Duration::from_millis(100)))?;
    let mut buf = [0u8; 256];
    let peer: SocketAddr = loop {
        s.send_to(tag.as_bytes(), rv)?;
        if let Ok((n, from)) = s.recv_from(&mut buf)
            && from == rv
        {
            break String::from_utf8_lossy(buf.get(..n).unwrap_or_default()).parse().map_err(io::Error::other)?;
        }
    };
    let t = Instant::now();
    let mut heard = None;
    while t.elapsed() < TRY && heard.is_none_or(|h: Instant| h.elapsed() < Duration::from_millis(500)) {
        s.send_to(b"punch", peer)?;
        if let Ok((_, from)) = s.recv_from(&mut buf)
            && from.ip() == peer.ip()
            && heard.is_none()
        {
            heard = Some(Instant::now());
            // Answer where it really came from (a symmetric NAT's new port).
            s.send_to(b"punch", from)?;
        }
    }
    Ok((heard.is_some(), heard.map_or(t.elapsed(), |h| h.duration_since(t)).as_millis()))
}

/// One side of a pair.
pub(crate) fn client(rv: &str, tag: &str) -> io::Result<()> {
    let rv: SocketAddr = rv.parse().map_err(io::Error::other)?;
    for (what, listen) in [("CONNECT", false), ("LISTEN", true)] {
        let (ok, ms) = tcp(rv, &format!("{tag}-{what}"), listen)?;
        println!("{what} {} {ms}", if ok { "ok" } else { "fail" });
    }
    let (ok, ms) = udp(rv, &format!("{tag}-udp"))?;
    println!("UDP {} {ms}", if ok { "ok" } else { "fail" });
    Ok(())
}

/// The kinds compared: a public host, then each kind of home router.
const KINDS: [Option<Kind>; 7] =
    [None, Some(Kind::Full), Some(Kind::Restricted), Some(Kind::Port), Some(Kind::PortRst), Some(Kind::Symmetric), Some(Kind::Cgnat)];

fn word(k: Option<Kind>) -> &'static str {
    k.map_or("public", Kind::word)
}

/// What one side printed for `what` (TCP or UDP): (ok, ms).
fn said(log: &str, what: &str) -> (bool, u64) {
    let line = log.lines().find(|l| l.starts_with(what)).unwrap_or_default();
    let mut w = line.split_whitespace().skip(1);
    (w.next() == Some("ok"), w.next().and_then(|m| m.parse().ok()).unwrap_or(0))
}

/// Rounds per pair: the meeting is a race, so one try says little.
const ROUNDS: u8 = 3;

/// One round of pair `x`-`y`: whether each of TCP and UDP met on both sides,
/// and the slower side's milliseconds.
fn pair(dir: &Path, me: &str, x: &str, y: &str, round: u8) -> io::Result<[(bool, u64); 3]> {
    let tag = format!("{x}-{y}-{round}");
    let (lx, ly) = (dir.join(format!("{tag}.{x}.log")), dir.join(format!("{tag}.{y}.log")));
    let mut cx = netns::spawn(x, &[me, "holes-client", RV, &tag], &lx)?;
    let mut cy = netns::spawn(y, &[me, "holes-client", RV, &tag], &ly)?;
    cx.wait()?;
    cy.wait()?;
    let (tx, ty) = (std::fs::read_to_string(&lx)?, std::fs::read_to_string(&ly)?);
    let both = |what: &str| {
        let ((ok1, m1), (ok2, m2)) = (said(&tx, what), said(&ty, what));
        (ok1 && ok2, m1.max(m2))
    };
    Ok([both("CONNECT "), both("LISTEN "), both("UDP ")])
}

/// The run: two hosts of each kind, every pair of kinds [`ROUNDS`] times.
pub(crate) fn run(dir: &Path) -> io::Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    natlab::internet(dir)?;
    natlab::public("rv", 5)?;
    for (i, k) in (0u8..).zip(KINDS) {
        for side in 1..=2u8 {
            let name = format!("h{i}{side}");
            match k {
                None => drop(natlab::public(&name, 20 + 2 * i + side)?),
                Some(k) => drop(natlab::home(dir, &name, k, 2 * i + side)?),
            }
        }
    }
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    let mut rv = netns::spawn("rv", &[&me, "holes-rv", RV], &dir.join("rv.log"))?;
    std::thread::sleep(Duration::from_millis(300));
    println!("HOLES pair: met/rounds and the slowest meeting, TCP simultaneous open (connect only, and listening too) and UDP");
    for (a, ka) in (0u8..).zip(KINDS) {
        for (b, kb) in (0u8..).zip(KINDS).skip(usize::from(a)) {
            let (x, y) = (format!("h{a}1"), format!("h{b}2"));
            let mut line = format!("HOLES {}-{}", word(ka), word(kb));
            let mut cells = [(0u8, 0u64); 3];
            for round in 0..ROUNDS {
                for (cell, (ok, ms)) in cells.iter_mut().zip(pair(dir, &me, &x, &y, round)?) {
                    if ok {
                        *cell = (cell.0 + 1, cell.1.max(ms));
                    }
                }
            }
            for (what, (n, ms)) in ["tcp-connect", "tcp-listen", "udp"].iter().zip(cells) {
                let _ = write!(line, " {what}={n}/{ROUNDS}");
                if n > 0 {
                    let _ = write!(line, " ({ms} ms)");
                }
            }
            println!("{line}");
        }
    }
    let _ = rv.kill();
    let _ = rv.wait();
    Ok(())
}
