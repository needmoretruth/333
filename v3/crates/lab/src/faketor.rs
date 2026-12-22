//! A stand-in for the `tor` program inside the lab, so the real `333-mod-tor`
//! (and the node behind it) runs its whole path without a public network:
//! `n333-lab fake-tor LABDIR IP --defaults-torrc FILE -f TORRC`.
//!
//! It reads the torrc `333-mod-tor` wrote, gives the onion service a name (kept in
//! `HiddenServiceDir/hostname` like tor), listens for it on the host's lab address
//! and records `LABDIR/onions/<name>.onion` = that address. Its SOCKS5 port maps
//! lab onion names to those addresses and, like a Tor exit, connects to any plain
//! address directly. It logs tor's bootstrap lines, which the module reads.
//! Unlike Tor it reaches no onion service behind NAT: lab Tor scenes use open hosts.

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the stand-in takes from the torrc.
#[derive(Debug, Default, PartialEq, Eq)]
struct Torrc {
    socks: Option<SocketAddr>,
    onion_dir: Option<PathBuf>,
    forward: Option<SocketAddr>,
}

/// A torrc value without its quotes and C escapes.
fn unquote(v: &str) -> String {
    let inner = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(v);
    inner.replace("\\\"", "\"").replace("\\\\", "\\")
}

fn parse(text: &str) -> Torrc {
    let mut t = Torrc::default();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once(' ') else { continue };
        let first = value.split_whitespace().next().unwrap_or_default();
        match key {
            "SocksPort" => t.socks = first.parse().ok(),
            "HiddenServiceDir" => t.onion_dir = Some(PathBuf::from(unquote(value.trim()))),
            "HiddenServicePort" => t.forward = value.split_whitespace().nth(1).and_then(|f| f.parse().ok()),
            _ => {}
        }
    }
    t
}

/// A new onion name: 56 base32 letters ending in `d`, as a v3 address.
fn new_name() -> io::Result<String> {
    let mut b = [0u8; 56];
    getrandom::fill(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    let alphabet = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut name: String = b.iter().take(55).map(|x| char::from(alphabet.get(usize::from(x % 32)).copied().unwrap_or(b'a'))).collect();
    name.push('d');
    Ok(format!("{name}.onion"))
}

/// Copies both ways until either side closes.
fn splice(a: TcpStream, b: TcpStream) {
    let (Ok(mut a2), Ok(mut b2)) = (a.try_clone(), b.try_clone()) else { return };
    let (mut a, mut b) = (a, b);
    std::thread::spawn(move || {
        let _ = io::copy(&mut a2, &mut b2);
        let _ = b2.shutdown(Shutdown::Write);
    });
    let _ = io::copy(&mut b, &mut a);
    let _ = a.shutdown(Shutdown::Write);
}

/// The mark on every connection the stand-in opens as an exit, so a scene that
/// counts what a node sends by itself tells the two apart (`crate::toroff`).
pub(crate) const EXIT_MARK: u32 = 333;

/// Opens a connection as the exit does.
fn exit_to(to: &SocketAddr) -> io::Result<TcpStream> {
    use socket2::{Domain, Socket, Type};
    let s = Socket::new(Domain::for_address(*to), Type::STREAM, None)?;
    #[cfg(target_os = "linux")]
    s.set_mark(EXIT_MARK)?;
    s.connect_timeout(&(*to).into(), Duration::from_secs(10))?;
    Ok(s.into())
}

/// Where a SOCKS5 CONNECT goes, or the SOCKS reply code for why not.
fn target(lab: &Path, atyp: u8, s: &mut TcpStream) -> io::Result<Result<SocketAddr, u8>> {
    let mut port = [0u8; 2];
    let host = match atyp {
        1 => {
            let mut ip = [0u8; 4];
            s.read_exact(&mut ip)?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len)?;
            let mut name = vec![0u8; usize::from(len[0])];
            s.read_exact(&mut name)?;
            String::from_utf8_lossy(&name).into_owned()
        }
        _ => return Ok(Err(8)),
    };
    s.read_exact(&mut port)?;
    let port = u16::from_be_bytes(port);
    if host.ends_with(".onion") {
        // Tor's code for an onion service it cannot reach.
        let mapped = std::fs::read_to_string(lab.join("onions").join(&host)).ok().and_then(|a| a.trim().parse().ok());
        return Ok(mapped.ok_or(4));
    }
    Ok((host.as_str(), port).to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or(4))
}

/// One SOCKS5 client: user name authentication (as `IsolateSOCKSAuth` takes it)
/// or none, then CONNECT.
fn socks_client(lab: &Path, mut s: TcpStream) -> io::Result<()> {
    let mut head = [0u8; 2];
    s.read_exact(&mut head)?;
    let mut methods = vec![0u8; usize::from(head[1])];
    s.read_exact(&mut methods)?;
    if methods.contains(&2) {
        s.write_all(&[5, 2])?;
        let mut v = [0u8; 2];
        s.read_exact(&mut v)?;
        let mut user = vec![0u8; usize::from(v[1])];
        s.read_exact(&mut user)?;
        let mut plen = [0u8; 1];
        s.read_exact(&mut plen)?;
        let mut pass = vec![0u8; usize::from(plen[0])];
        s.read_exact(&mut pass)?;
        s.write_all(&[1, 0])?;
    } else {
        s.write_all(&[5, 0])?;
    }
    let mut req = [0u8; 4];
    s.read_exact(&mut req)?;
    let reply = |code: u8| [5, code, 0, 1, 0, 0, 0, 0, 0, 0];
    let to = match target(lab, req[3], &mut s)? {
        Ok(to) => to,
        Err(code) => return s.write_all(&reply(code)),
    };
    match exit_to(&to) {
        Ok(out) => {
            s.write_all(&reply(0))?;
            splice(s, out);
            Ok(())
        }
        Err(_) => s.write_all(&reply(5)),
    }
}

fn serve(listener: TcpListener, each: impl Fn(TcpStream) + Send + Copy + 'static) {
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            std::thread::spawn(move || each(s));
        }
    });
}

/// The parent's process id, from `/proc/self/stat`.
fn parent() -> Option<u32> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

fn log(line: &str) {
    println!("Nov 30 00:00:00.000 [notice] {line}");
}

/// Runs the stand-in until the module that started it ends.
///
/// # Errors
/// When the torrc cannot be read or a port cannot be opened.
pub(crate) fn run(lab: &str, ip: &str, args: &[&str]) -> io::Result<()> {
    let rc = args.windows(2).find(|w| w.first() == Some(&"-f")).and_then(|w| w.get(1)).ok_or_else(|| io::Error::other("no -f TORRC"))?;
    let t = parse(&std::fs::read_to_string(rc)?);
    let lab: &'static Path = Box::leak(PathBuf::from(lab).into_boxed_path());
    log("Bootstrapped 0% (starting): Starting");
    if let (Some(dir), Some(forward)) = (&t.onion_dir, t.forward) {
        let hostname = dir.join("hostname");
        let name = match std::fs::read_to_string(&hostname) {
            Ok(n) if n.trim().ends_with(".onion") => n.trim().to_string(),
            _ => new_name()?,
        };
        std::fs::write(&hostname, format!("{name}\n"))?;
        let onion = TcpListener::bind((ip, 0))?;
        std::fs::create_dir_all(lab.join("onions"))?;
        std::fs::write(lab.join("onions").join(&name), onion.local_addr()?.to_string())?;
        serve(onion, move |s| {
            if let Ok(to) = TcpStream::connect(forward) {
                splice(s, to);
            }
        });
    }
    let socks = TcpListener::bind(t.socks.ok_or_else(|| io::Error::other("no SocksPort"))?)?;
    serve(socks, move |s| {
        let _ = socks_client(lab, s);
    });
    std::thread::sleep(Duration::from_secs(2));
    log("Bootstrapped 50% (loading_descriptors): Loading relay descriptors");
    std::thread::sleep(Duration::from_secs(1));
    log("Bootstrapped 100% (done): Done");
    let owner = parent();
    while parent() == owner {
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_module_writes() {
        let rc = "DataDirectory \"/h/tor\"\nSocksPort 127.0.0.1:40001 IsolateSOCKSAuth\nHiddenServiceDir \"/h/my \\\"onion\\\"\"\nHiddenServicePort 3333 127.0.0.1:40002\n";
        let t = parse(rc);
        assert_eq!(t.socks, Some("127.0.0.1:40001".parse().unwrap()));
        assert_eq!(t.onion_dir, Some(PathBuf::from("/h/my \"onion\"")));
        assert_eq!(t.forward, Some("127.0.0.1:40002".parse().unwrap()));
        let n = new_name().unwrap();
        assert!(n.len() == 62 && n.ends_with("d.onion"), "{n}");
    }
}
