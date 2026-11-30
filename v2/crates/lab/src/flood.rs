//! Askers of recent records for the archive run:
//! `n333-lab ask ADDR NET GENESIS COUNT [HOME]` connects COUNT times to the node
//! at ADDR, asks for one page with documents, and prints what came back:
//! `ASK served=<n> bytes=<n> refused=<code>:<n>,... epoch=<first>-<last>`.
//! Without HOME each connection shows a new identity: from one host it is a
//! flood of fresh identities, and with COUNT 1 from another host the honest
//! asker. With HOME it shows that home's first identity and proves it holds it
//! (Prove), as an archive beside that node does.
//!
//! `n333-lab relay LISTEN TARGET` passes every connection on LISTEN to TARGET:
//! beside a node that listens on loopback only it stands in for an onion
//! service, where every asker reaches the node from 127.0.0.1.

use n333_crypto::{domain, sign};
use n333_engine::Local;
use n333_msg::{Ask, Bye, Find, Hello, Observed, Prove, RECENT_PAGE, Recent, SERVED, Symbols, VERSION, bound, prove_body};
use n333_run_std::Home;
use n333_wire::{Caps, Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn read_frame(s: &mut TcpStream) -> io::Result<Frame> {
    let mut prefix = [0u8; LENGTH_LEN];
    s.read_exact(&mut prefix)?;
    let mut body = vec![0u8; frame_length(prefix).ok_or_else(|| io::Error::other("frame too long"))?];
    s.read_exact(&mut body)?;
    Frame::from_bytes(body).ok_or_else(|| io::Error::other("bad frame"))
}

fn next_of(s: &mut TcpStream, kind: Kind) -> io::Result<Frame> {
    loop {
        let f = read_frame(s)?;
        if f.kind == kind.number() {
            return Ok(f);
        }
    }
}

/// One asker, as `who` (proving it) or as a new identity: (refusal code,
/// bytes of the answer).
fn ask_once(addr: &str, net: u32, genesis: Identity, epoch: u64, who: Option<&Local>) -> io::Result<(u8, usize)> {
    let mut s = TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut me = [0u8; 32];
    getrandom::fill(&mut me).map_err(|e| io::Error::other(e.to_string()))?;
    let identity = who.map_or(Identity(me), |l| l.id);
    let hello = Hello { net, genesis: Some(genesis), version: VERSION, caps: Caps::ours(1), identity: Some(identity), epoch };
    s.write_all(&Frame::of(Kind::Hello.number(), &hello).to_bytes())?;
    if let Some(l) = who {
        let theirs: Hello = next_of(&mut s, Kind::Hello)?.read().map_err(|_| io::Error::other("bad hello"))?;
        let server = theirs.identity.ok_or_else(|| io::Error::other("no identity"))?;
        let mut r = [0u8; 32];
        getrandom::fill(&mut r).map_err(|e| io::Error::other(e.to_string()))?;
        let sig = sign(l.key(), &bound(domain::SERVE_PROVE, &genesis), &prove_body(&server, epoch), r).map_err(|_| io::Error::other("sign"))?;
        s.write_all(&Frame::of(Kind::Prove.number(), &Prove { epoch, scheme: 1, signature: sig.0.to_vec() }).to_bytes())?;
    }
    s.write_all(&Frame::of(Kind::Recent.number(), &Recent { after: None, most: RECENT_PAGE, documents: true }).to_bytes())?;
    let f = next_of(&mut s, Kind::Observed)?;
    let o: Observed = f.read().map_err(|_| io::Error::other("bad answer"))?;
    let _ = s.write_all(&Frame::of(Kind::Bye.number(), &Bye).to_bytes());
    Ok((o.refused, f.to_bytes().len()))
}

/// One greedy stranger: a new identity that says Hello and asks for everything a
/// stranger can ask for (ages and the file, a reconciliation from nothing, the
/// genesis's records by Find), reading until the node falls quiet. The bytes
/// it was sent.
fn greedy_once(addr: &str, net: u32, genesis: Identity, epoch: u64) -> io::Result<usize> {
    let mut s = TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_millis(400)))?;
    let mut me = [0u8; 32];
    getrandom::fill(&mut me).map_err(|e| io::Error::other(e.to_string()))?;
    let hello = Hello { net, genesis: Some(genesis), version: VERSION, caps: Caps::ours(1), identity: Some(Identity(me)), epoch };
    let asks = [
        Frame::of(Kind::Hello.number(), &hello),
        Frame::of(Kind::Ask.number(), &Ask { ages: true, file: true }),
        Frame::of(Kind::Symbols.number(), &Symbols { start: 0, symbols: n333_roll::symbols(&[], 0, 32) }),
        Frame::of(Kind::Find.number(), &Find { target: genesis.0 }),
    ];
    for f in &asks {
        s.write_all(&f.to_bytes())?;
    }
    let mut got = 0;
    while let Ok(f) = read_frame(&mut s) {
        got += f.to_bytes().len();
    }
    Ok(got)
}

/// `n333-lab greedy ADDR NET GENESIS COUNT`: COUNT greedy strangers from this
/// host, eight at a time; prints `GREEDY conns=<n> bytes=<n> failed=<n>`.
///
/// # Errors
/// When the arguments are wrong.
pub(crate) fn greedy(args: &[&str]) -> io::Result<()> {
    let [addr, net, genesis, count] = args else {
        return Err(io::Error::other("usage: n333-lab greedy ADDR NET GENESIS COUNT"));
    };
    let net: u32 = net.parse().map_err(|_| io::Error::other("NET is seconds"))?;
    let genesis = Identity::parse(genesis).ok_or_else(|| io::Error::other("GENESIS is an identity"))?;
    let count: usize = count.parse().map_err(|_| io::Error::other("COUNT is a number"))?;
    let workers: Vec<_> = (0..8)
        .map(|w| {
            let addr = (*addr).to_string();
            std::thread::spawn(move || {
                let (mut bytes, mut failed) = (0usize, 0usize);
                for _ in (w..count).step_by(8) {
                    match greedy_once(&addr, net, genesis, epoch_now(net)) {
                        Ok(n) => bytes += n,
                        Err(_) => failed += 1,
                    }
                }
                (bytes, failed)
            })
        })
        .collect();
    let (bytes, failed) = workers.into_iter().filter_map(|w| w.join().ok()).fold((0, 0), |(b, f), (x, y)| (b + x, f + y));
    println!("GREEDY conns={count} bytes={bytes} failed={failed}");
    Ok(())
}

fn epoch_now(net: u32) -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    n333_rules::epoch_at(now, net)
}

/// The run.
///
/// # Errors
/// When the arguments are wrong.
pub(crate) fn run(args: &[&str]) -> io::Result<()> {
    let (addr, net, genesis, count, home) = match args {
        [a, n, g, c] => (a, n, g, c, None),
        [a, n, g, c, h] => (a, n, g, c, Some(h)),
        _ => return Err(io::Error::other("usage: n333-lab ask ADDR NET GENESIS COUNT [HOME]")),
    };
    let net: u32 = net.parse().map_err(|_| io::Error::other("NET is seconds"))?;
    let genesis = Identity::parse(genesis).ok_or_else(|| io::Error::other("GENESIS is an identity"))?;
    let count: usize = count.parse().map_err(|_| io::Error::other("COUNT is a number"))?;
    let who = match home {
        Some(h) => {
            let (seed, inc) = Home::new((*h).into()).identities()?.into_iter().next().ok_or_else(|| io::Error::other("HOME has no identity"))?;
            Some(Local::open(seed, inc).ok_or_else(|| io::Error::other("HOME's identity does not open"))?)
        }
        None => None,
    };
    let first = epoch_now(net);
    let (mut served, mut bytes, mut refused, mut failed) = (0usize, 0usize, BTreeMap::<u8, usize>::new(), 0usize);
    for _ in 0..count {
        match ask_once(addr, net, genesis, epoch_now(net), who.as_ref()) {
            Ok((SERVED, n)) => {
                served += 1;
                bytes += n;
            }
            Ok((code, _)) => *refused.entry(code).or_default() += 1,
            Err(_) => failed += 1,
        }
    }
    let refused: Vec<String> = refused.iter().map(|(c, n)| format!("{c}:{n}")).collect();
    println!("ASK served={served} bytes={bytes} refused={} failed={failed} epoch={first}-{}", refused.join(","), epoch_now(net));
    Ok(())
}

/// Passes every connection on `listen` to `target`, both ways.
///
/// # Errors
/// When `listen` cannot be bound.
pub(crate) fn relay(listen: &str, target: &str) -> io::Result<()> {
    let l = TcpListener::bind(listen)?;
    for inbound in l.incoming().flatten() {
        let Ok(outbound) = TcpStream::connect(target) else { continue };
        for (mut from, mut to) in [(inbound.try_clone()?, outbound.try_clone()?), (outbound, inbound)] {
            std::thread::spawn(move || {
                let _ = io::copy(&mut from, &mut to);
                let _ = to.shutdown(std::net::Shutdown::Both);
            });
        }
    }
    Ok(())
}
