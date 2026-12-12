//! A tapping TCP relay for the sealing run: `n333-lab tap LISTEN TARGET DIR`.
//!
//! Every connection to LISTEN goes on to TARGET, and the bytes of each direction
//! land in `DIR/<mode>-<port>-<n>-up.bin` (towards TARGET) and `-down.bin`. The
//! mode is read from `DIR/mode` at each new connection: in mode `flip` the relay
//! changes one byte towards TARGET at [`FLIP_AT`], the first sealed chunk after
//! the handshake, and logs how long the connection lasts after that. One line per
//! finished connection goes to `DIR/tap.log`.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The byte changed in mode `flip`: past the dialler's handshake messages 1 and 3
/// (32 and 1,216 bytes, each in a 6-byte frame head), ten bytes into its first
/// sealed chunk.
pub(crate) const FLIP_AT: usize = (6 + 32) + (6 + 1216) + 10;

/// How one direction of a connection ended.
struct End {
    up: bool,
    bytes: usize,
    at: Instant,
    flipped: Option<Instant>,
}

/// Copies `from` to `to` and to the file `log`, changing the byte at `flip` if
/// given; sends how it ended.
fn pipe(mut from: TcpStream, mut to: TcpStream, log: &Path, up: bool, flip: Option<usize>, done: &mpsc::Sender<End>) {
    let mut file = std::fs::File::create(log).ok();
    let (mut buf, mut bytes, mut flipped) = ([0u8; 16_384], 0usize, None);
    while let Ok(n) = from.read(&mut buf) {
        if n == 0 {
            break;
        }
        let chunk = buf.get_mut(..n).unwrap_or_default();
        if let Some(at) = flip.filter(|at| (bytes..bytes + n).contains(at))
            && let Some(b) = chunk.get_mut(at - bytes)
        {
            *b ^= 0x01;
            flipped = Some(Instant::now());
        }
        bytes += n;
        if let Some(f) = file.as_mut() {
            let _ = f.write_all(chunk);
        }
        if to.write_all(chunk).is_err() {
            break;
        }
    }
    let _ = to.shutdown(Shutdown::Write);
    let _ = done.send(End { up, bytes, at: Instant::now(), flipped });
}

/// Relays one connection and logs it.
fn relay(client: TcpStream, target: &str, dir: &Path, name: &str, flip: bool) -> io::Result<()> {
    let server = TcpStream::connect(target)?;
    let started = Instant::now();
    let (tx, rx) = mpsc::channel();
    let (c2, s2, tx2) = (client.try_clone()?, server.try_clone()?, tx.clone());
    let (up_log, down_log) = (dir.join(format!("{name}-up.bin")), dir.join(format!("{name}-down.bin")));
    std::thread::spawn(move || pipe(c2, s2, &up_log, true, flip.then_some(FLIP_AT), &tx2));
    std::thread::spawn(move || pipe(server, client, &down_log, false, None, &tx));
    let first = rx.recv().map_err(io::Error::other)?;
    // The other direction ends once its peer sees the half-close; do not wait long.
    let second = rx.recv_timeout(Duration::from_secs(10)).ok();
    let flipped = first.flipped.or_else(|| second.as_ref().and_then(|s| s.flipped));
    let after_flip = flipped.map_or_else(|| "-".to_string(), |f| format!("{:.3}", first.at.saturating_duration_since(f).as_secs_f64()));
    let (up, down) = if first.up { (first.bytes, second.map_or(0, |s| s.bytes)) } else { (second.map_or(0, |s| s.bytes), first.bytes) };
    let line = format!(
        "{name} up={up} down={down} lasted={:.1} ended_first={} flipped={} ended_after_flip={after_flip}\n",
        started.elapsed().as_secs_f64(),
        if first.up { "dialler" } else { "answerer" },
        flipped.is_some(),
    );
    std::fs::OpenOptions::new().create(true).append(true).open(dir.join("tap.log"))?.write_all(line.as_bytes())
}

/// The relay; runs until killed.
///
/// # Errors
/// When it cannot listen.
pub(crate) fn run(listen: &str, target: &str, dir: &str) -> io::Result<()> {
    let l = TcpListener::bind(listen)?;
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir)?;
    let port = listen.rsplit(':').next().unwrap_or("0").to_string();
    for (n, stream) in l.incoming().enumerate() {
        let Ok(client) = stream else { continue };
        let mode = std::fs::read_to_string(dir.join("mode")).unwrap_or_default().trim().to_string();
        let name = format!("{mode}-{port}-{n}");
        let (target, dir) = (target.to_string(), dir.clone());
        std::thread::spawn(move || relay(client, &target, &dir, &name, mode == "flip"));
    }
    Ok(())
}
