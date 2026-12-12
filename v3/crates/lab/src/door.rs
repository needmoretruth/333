//! The lab's one way in from the local network, for a board on Wi-Fi, and the
//! clock it reads there.
//!
//! The lab runs in its own network namespaces with no link out (`netns`), so a
//! board on the home Wi-Fi cannot reach it, and nothing in it can reach the
//! home network or beyond. A door is two halves joined by a Unix socket in the
//! run's folder, which both namespaces see:
//!
//! - the outer half ([`outer`]) runs on this machine's own network, listens on
//!   its LAN address and takes connections only from local addresses; it never
//!   dials anything;
//! - the inner half ([`inner`]) runs in a lab host and dials one lab node.
//!
//! So the board reaches a lab node, and the lab nodes still reach nothing but
//! each other: no lab process holds a socket on the outside network.
//! [`time`] answers SNTP with this machine's clock, which the lab nodes share,
//! so the board counts epochs as they do.

use std::io;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Whether `ip` is on a local network: private, loopback or link-local.
fn local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_private() || v.is_loopback() || v.is_link_local(),
        IpAddr::V6(_) => false,
    }
}

/// The Unix socket of the door to port `port`, in `dir`.
#[must_use]
pub(crate) fn socket(dir: &Path, port: u16) -> PathBuf {
    dir.join(format!("door-{port}"))
}

/// Copies both ways until either side ends.
fn splice(a: TcpStream, b: UnixStream) {
    let (Ok(mut a2), Ok(mut b2)) = (a.try_clone(), b.try_clone()) else { return };
    let (mut a, mut b) = (a, b);
    let up = std::thread::spawn(move || {
        let _ = io::copy(&mut a2, &mut b2);
        let _ = b2.shutdown(std::net::Shutdown::Write);
    });
    let _ = io::copy(&mut b, &mut a);
    let _ = a.shutdown(std::net::Shutdown::Write);
    let _ = up.join();
}

/// The outer half: takes connections on `listen` from local addresses and
/// hands each to the inner half through the socket of `listen`'s port in `dir`.
/// Runs until the process ends.
///
/// # Errors
/// When it cannot listen.
pub(crate) fn outer(listen: SocketAddr, dir: &Path) -> io::Result<()> {
    let server = TcpListener::bind(listen)?;
    let path = socket(dir, listen.port());
    std::thread::spawn(move || {
        for conn in server.incoming().flatten() {
            let from = conn.peer_addr().ok().map(|a| a.ip());
            if !from.is_some_and(local) {
                println!("DOOR {listen}: refused {from:?}, not a local address");
                continue;
            }
            println!("DOOR {listen}: {} came in", from.map_or_else(|| String::from("-"), |a| a.to_string()));
            let path = path.clone();
            std::thread::spawn(move || match UnixStream::connect(&path) {
                Ok(inside) => splice(conn, inside),
                Err(e) => println!("DOOR {listen}: no inner half ({e})"),
            });
        }
    });
    Ok(())
}

/// The inner half: for each connection on the socket of `port` in `dir`, dials
/// `to` (a lab node) and joins them. Runs until the process ends.
///
/// # Errors
/// When it cannot listen.
pub(crate) fn inner(dir: &Path, port: u16, to: SocketAddr) -> io::Result<()> {
    let path = socket(dir, port);
    let _ = std::fs::remove_file(&path);
    let server = UnixListener::bind(&path)?;
    for conn in server.incoming().flatten() {
        std::thread::spawn(move || match TcpStream::connect(to) {
            Ok(node) => {
                println!("DOOR in {port}: joined {to}");
                splice(node, conn);
            }
            Err(e) => println!("DOOR in {port}: could not reach {to} ({e})"),
        });
    }
    Ok(())
}

/// Seconds between the NTP era and the Unix one.
const NTP_UNIX: u64 = 2_208_988_800;

/// This machine's time as an NTP timestamp.
fn ntp_now() -> u64 {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let fraction = (u64::from(t.subsec_nanos()) << 32) / 1_000_000_000;
    ((t.as_secs() + NTP_UNIX) << 32) | fraction
}

/// An SNTP server on `listen` (RFC 4330, server mode, stratum 2) with this
/// machine's clock, answering local addresses only.
///
/// # Errors
/// When it cannot listen.
pub(crate) fn time(listen: SocketAddr) -> io::Result<()> {
    let socket = UdpSocket::bind(listen)?;
    std::thread::spawn(move || {
        let mut buf = [0u8; 128];
        while let Ok((n, from)) = socket.recv_from(&mut buf) {
            if n < 48 || !local(from.ip()) {
                continue;
            }
            let received = ntp_now();
            let mut out = [0u8; 48];
            // Leap 0, version as asked, mode 4 (server); stratum 2; poll as asked; precision 2^-20.
            out[0] = (buf[0] & 0x38) | 4;
            out[1] = 2;
            out[2] = buf[2];
            out[3] = 0xEC;
            out[12..16].copy_from_slice(b"LOCL");
            out[16..24].copy_from_slice(&received.to_be_bytes());
            out[24..32].copy_from_slice(&buf[40..48]);
            out[32..40].copy_from_slice(&received.to_be_bytes());
            out[40..48].copy_from_slice(&ntp_now().to_be_bytes());
            let _ = socket.send_to(&out, from);
            println!("TIME asked by {from}");
        }
    });
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn a_door_joins_a_local_dialler_to_the_node_behind_it() {
        let dir = std::env::temp_dir().join(format!("n333-door-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let node = TcpListener::bind("127.0.0.1:0").unwrap();
        let to = node.local_addr().unwrap();
        let listen: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let probe = TcpListener::bind(listen).unwrap();
        let listen = probe.local_addr().unwrap();
        drop(probe);
        let d = dir.clone();
        std::thread::spawn(move || inner(&d, listen.port(), to));
        while !socket(&dir, listen.port()).exists() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        outer(listen, &dir).unwrap();
        let mut board = TcpStream::connect(listen).unwrap();
        let (mut at_node, _) = node.accept().unwrap();
        board.write_all(b"hello").unwrap();
        let mut got = [0u8; 5];
        at_node.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"hello");
        at_node.write_all(b"back").unwrap();
        let mut back = [0u8; 4];
        board.read_exact(&mut back).unwrap();
        assert_eq!(&back, b"back");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_time_answers_with_this_machines_clock() {
        let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = probe.local_addr().unwrap();
        drop(probe);
        time(at).unwrap();
        let ask = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut req = [0u8; 48];
        req[0] = 0x23;
        req[40..48].copy_from_slice(&7u64.to_be_bytes());
        ask.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        ask.send_to(&req, at).unwrap();
        let mut out = [0u8; 48];
        ask.recv_from(&mut out).unwrap();
        assert_eq!(out[0] & 7, 4, "server mode");
        assert_eq!(&out[24..32], &7u64.to_be_bytes(), "the request's time comes back");
        let secs = u64::from_be_bytes(out[40..48].try_into().unwrap()) >> 32;
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert!((secs - NTP_UNIX).abs_diff(unix) <= 1);
    }
}
