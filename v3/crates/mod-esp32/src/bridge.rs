//! The computer as the board's way to the network: the connections the board
//! asks for over the cable, opened from this machine.
//!
//! This is how a board reaches the isolated lab (run inside the lab's network
//! namespace, it opens only what the lab holds), and a board with no Wi-Fi a
//! network at all. Only addresses of a local network are opened, whatever the
//! board asks: the bridge never gives a board a path to the internet. Under
//! the node's VPN lock it opens nothing: the local network is outside the VPN.

use crate::cable::{Cable, Writer};
use crate::setup::unix_now;
use n333_zero::cable::{CHUNK, Line};
use std::collections::BTreeMap;
use std::io::{self, Read as _, Write as _};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long one connection may take to open.
const CONNECT: Duration = Duration::from_secs(5);

/// How long the board may say nothing before it is asked for a Hello, and how
/// long until it is taken as hung. A board with older firmware answers nothing
/// while its node works, 21 seconds at a time on a full watch.
const QUIET: Duration = Duration::from_secs(20);
const HUNG: Duration = Duration::from_secs(90);

/// How often the board is told the time: it also tells it that this computer's
/// 333 is there, which its screen shows.
const BEAT: Duration = Duration::from_secs(5);

/// How often the board is asked how much memory and storage it uses.
const ASK: Duration = Duration::from_secs(60);

/// Whether the node's VPN lock is on (`n333_modkit::VPN_PROXY` in the Setup).
static LOCKED: AtomicBool = AtomicBool::new(false);

/// Sets whether the node's VPN lock is on: then no connection opens.
pub(crate) fn lock(on: bool) {
    LOCKED.store(on, Ordering::Relaxed);
}

/// Whether the bridge opens `addr`: an IP address of a local network only,
/// and nothing under the VPN lock.
#[must_use]
pub(crate) fn allowed(addr: &str) -> Option<SocketAddr> {
    if LOCKED.load(Ordering::Relaxed) {
        return None;
    }
    let a: SocketAddr = addr.parse().ok()?;
    n333_zero::lab::local(a.ip()).then_some(a)
}

/// Opens `addr` for the board's connection `conn` and carries its bytes back
/// as `#d` lines until it closes.
fn open(conn: u64, addr: &str, cable: &Writer) -> Option<TcpStream> {
    let stream = allowed(addr).and_then(|a| TcpStream::connect_timeout(&a, CONNECT).ok());
    let Some(stream) = stream else {
        let _ = cable.send(&Line::Failed(conn));
        return None;
    };
    let _ = stream.set_nodelay(true);
    let (mut reader, cable) = (stream.try_clone().ok()?, cable.clone());
    let _ = cable.send(&Line::Opened(conn));
    std::thread::spawn(move || {
        let mut buf = vec![0u8; CHUNK];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || cable.send(&Line::Data { conn, bytes: buf.get(..n).unwrap_or_default().to_vec() }).is_err() {
                break;
            }
        }
        let _ = cable.send(&Line::Close(conn));
    });
    Some(stream)
}

/// Given the lines, key and value, of each `status` answer of the board.
type Has<'a> = &'a dyn Fn(&[(String, String)]);

/// Runs the bridge until the cable fails or the board hangs. Prints the board's log with the
/// time, and its status every `every` (none for zero), and gives `has` the lines of each
/// of the board's `status` answers, one a minute at least.
///
/// # Errors
/// When the cable fails or the board says nothing for [`HUNG`].
pub(crate) fn run(mut cable: Cable, every: Duration, has: Has<'_>) -> io::Result<()> {
    let ended = carry(&mut cable, every, has);
    cable.drop_unread();
    ended
}

/// Does what the board says of one of its connections.
fn relay(line: Line, conns: &mut BTreeMap<u64, TcpStream>, writer: &crate::cable::Writer) -> io::Result<()> {
    match line {
        Line::Open { conn, addr } => {
            if let Some(s) = open(conn, &addr, writer) {
                conns.insert(conn, s);
            }
        }
        Line::Data { conn, bytes } => {
            let failed = conns.get_mut(&conn).is_some_and(|s| s.write_all(&bytes).is_err());
            if failed {
                conns.remove(&conn);
                writer.send(&Line::Close(conn))?;
            }
        }
        Line::Close(conn) => {
            if let Some(s) = conns.remove(&conn) {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Asks the board for its status every `every`, on a thread of its own; not at all for zero.
fn ask_every(writer: &crate::cable::Writer, every: Duration) {
    if every.is_zero() {
        return;
    }
    let w = writer.clone();
    std::thread::spawn(move || {
        while w.send(&Line::Do("status".into())).is_ok() {
            std::thread::sleep(every);
        }
    });
}

fn carry(cable: &mut Cable, every: Duration, has: Has<'_>) -> io::Result<()> {
    let writer = cable.writer();
    writer.send(&Line::Time(unix_now()))?;
    writer.send(&Line::Do("status".into()))?;
    let mut said = Vec::new();
    ask_every(&writer, every);
    let mut conns: BTreeMap<u64, TcpStream> = BTreeMap::new();
    let (mut heard, mut asked, mut beat, mut status) = (Instant::now(), Instant::now(), Instant::now(), Instant::now());
    loop {
        if beat.elapsed() > BEAT {
            beat = Instant::now();
            writer.send(&Line::Time(unix_now()))?;
        }
        if status.elapsed() > ASK {
            status = Instant::now();
            writer.send(&Line::Do("status".into()))?;
        }
        let Some(text) = cable.line(Instant::now() + Duration::from_secs(1))? else {
            if heard.elapsed() > HUNG {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "the board says nothing"));
            }
            if heard.elapsed() > QUIET && asked.elapsed() > QUIET {
                asked = Instant::now();
                writer.send(&Line::Do("hello".into()))?;
            }
            continue;
        };
        heard = Instant::now();
        match crate::cable::parse(&text) {
            Some(l @ (Line::Open { .. } | Line::Data { .. } | Line::Close(_))) => relay(l, &mut conns, &writer)?,
            Some(Line::Reply { key, value }) => {
                if key == "end" {
                    has(&std::mem::take(&mut said));
                }
                if !every.is_zero() {
                    n333_modkit::errln!("{} status {key} {value}", unix_now());
                }
                said.push((key, value));
            }
            Some(Line::Hello { build, identity }) => {
                n333_modkit::errln!("{} board: build {build}, identity {}", unix_now(), identity.as_deref().unwrap_or("-"));
                writer.send(&Line::Time(unix_now()))?;
            }
            Some(_) => {}
            None => n333_modkit::errln!("{} board: {text}", unix_now()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_addresses_are_opened() {
        assert!(allowed("10.33.0.11:3333").is_some());
        assert!(allowed("192.168.1.5:3333").is_some());
        assert!(allowed("8.8.8.8:53").is_none());
        assert!(allowed("example.org:3333").is_none());
    }
}
