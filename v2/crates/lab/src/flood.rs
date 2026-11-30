//! Askers of recent records for the archive run:
//! `n333-lab ask ADDR NET GENESIS COUNT` connects COUNT times to the node at
//! ADDR, each time as a new identity, asks for one page with documents, and
//! prints what came back: `ASK served=<n> bytes=<n> refused=<code>:<n>,...`.
//! From one host it is a flood of fresh identities; with COUNT 1 from another
//! host in the same epoch it is the honest asker.

use n333_msg::{Bye, Hello, Observed, RECENT_PAGE, Recent, SERVED, VERSION};
use n333_wire::{Caps, Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn read_frame(s: &mut TcpStream) -> io::Result<Frame> {
    let mut prefix = [0u8; LENGTH_LEN];
    s.read_exact(&mut prefix)?;
    let mut body = vec![0u8; frame_length(prefix).ok_or_else(|| io::Error::other("frame too long"))?];
    s.read_exact(&mut body)?;
    Frame::from_bytes(body).ok_or_else(|| io::Error::other("bad frame"))
}

/// One asker: (refusal code, bytes of the answer).
fn ask_once(addr: &str, net: u32, genesis: Identity, epoch: u64) -> io::Result<(u8, usize)> {
    let mut s = TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut me = [0u8; 32];
    getrandom::fill(&mut me).map_err(|e| io::Error::other(e.to_string()))?;
    let hello = Hello { net, genesis: Some(genesis), version: VERSION, caps: Caps::ours(1), identity: Some(Identity(me)), epoch };
    s.write_all(&Frame::of(Kind::Hello.number(), &hello).to_bytes())?;
    s.write_all(&Frame::of(Kind::Recent.number(), &Recent { after: None, most: RECENT_PAGE, documents: true }).to_bytes())?;
    loop {
        let f = read_frame(&mut s)?;
        if f.kind == Kind::Observed.number() {
            let o: Observed = f.read().map_err(|_| io::Error::other("bad answer"))?;
            let _ = s.write_all(&Frame::of(Kind::Bye.number(), &Bye).to_bytes());
            return Ok((o.refused, f.to_bytes().len()));
        }
    }
}

/// The run.
///
/// # Errors
/// When the arguments are wrong.
pub(crate) fn run(args: &[&str]) -> io::Result<()> {
    let [addr, net, genesis, count] = args else {
        return Err(io::Error::other("usage: n333-lab ask ADDR NET GENESIS COUNT"));
    };
    let net: u32 = net.parse().map_err(|_| io::Error::other("NET is seconds"))?;
    let genesis = Identity::parse(genesis).ok_or_else(|| io::Error::other("GENESIS is an identity"))?;
    let count: usize = count.parse().map_err(|_| io::Error::other("COUNT is a number"))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let epoch = n333_rules::epoch_at(now, net);
    let (mut served, mut bytes, mut refused, mut failed) = (0usize, 0usize, BTreeMap::<u8, usize>::new(), 0usize);
    for _ in 0..count {
        match ask_once(addr, net, genesis, epoch) {
            Ok((SERVED, n)) => {
                served += 1;
                bytes += n;
            }
            Ok((code, _)) => *refused.entry(code).or_default() += 1,
            Err(_) => failed += 1,
        }
    }
    let refused: Vec<String> = refused.iter().map(|(c, n)| format!("{c}:{n}")).collect();
    println!("ASK served={served} bytes={bytes} refused={} failed={failed} epoch={epoch}", refused.join(","));
    Ok(())
}
