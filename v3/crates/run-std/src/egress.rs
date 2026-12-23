//! Where this process's connections may go: anywhere, only through the user's
//! VPN while it is up, or nowhere while it is down (the VPN lock, `vpn` in the
//! settings). Nowhere, too, for a node that runs through Tor (its Tor module is
//! a program of its own, reached on loopback) and for one held back because its
//! Tor is off (`crate::hold`). Every socket the runtime opens toward another machine is made here,
//! and every name it looks up is looked up here, so no path goes around the lock
//! (`n333-check` holds the rest of the crate to that). A socket to this machine's
//! own loopback is free: nothing of it leaves the machine.
//!
//! One way goes round a VPN or Tor that is gone: the bare one, for the door of
//! `crate::fallback`, open only while the user has the kill switch off and shut
//! otherwise. What the node itself opens stays bound as above even then.
//!
//! Through the VPN a socket is bound to the VPN's interface and leaves from its
//! address. On Linux the binding is `SO_BINDTOIFINDEX` and on macOS `IP_BOUND_IF`:
//! the system then sends the socket's packets out of that interface only,
//! whatever its routes say, so a VPN whose interface is there while the routes
//! lead outside it carries 333 or nothing. Windows has no such option a program
//! can set without native code; there the source address does it, since Windows
//! sends a packet only out of the interface that holds its source address (the
//! strong host model, its default on every interface).
//!
//! Names are not given to the machine's resolver through the VPN: it may ask a
//! server outside it. They go as DNS questions over the VPN, from a socket bound
//! like the others, to the resolvers of [`VPN_RESOLVERS`] or the user's.

use crate::vpn::Tunnel;
use socket2::{Domain, Socket, Type};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::net::{TcpListener, TcpSocket, TcpStream, UdpSocket};

/// Where connections may go now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Egress {
    /// No VPN chosen and no Tor: anywhere, as the machine's routes say.
    Open,
    /// Only through this VPN.
    Vpn(Tunnel),
    /// A VPN is chosen and it is down, or the node keeps to Tor: nowhere.
    Shut,
}

static NOW: RwLock<Egress> = RwLock::new(Egress::Open);
static RESOLVERS: RwLock<Vec<SocketAddr>> = RwLock::new(Vec::new());

/// The resolvers names are asked of through the VPN (program default): Quad9's
/// and Cloudflare's, over IPv4 and IPv6. They see the VPN's address asking for
/// a meeting point's or a bootstrap node's name, nothing of this machine.
pub const VPN_RESOLVERS: [&str; 4] = ["9.9.9.9:53", "1.1.1.1:53", "[2620:fe::fe]:53", "[2606:4700:4700::1111]:53"];

/// Whether the bare way is open; shut unless `crate::fallback` opened it.
static BARE: AtomicBool = AtomicBool::new(false);

/// How long the resolvers may take to answer.
const RESOLVE: Duration = Duration::from_secs(3);

/// Sets where connections may go from now on. Sockets made before keep their
/// binding: a socket bound to a VPN that went down sends nothing anywhere else.
pub fn set(e: Egress) {
    if let Ok(mut now) = NOW.write() {
        *now = e;
    }
}

/// Where connections may go now.
#[must_use]
pub fn now() -> Egress {
    NOW.read().map_or(Egress::Shut, |e| *e)
}

/// Opens or shuts the bare way.
pub(crate) fn open_bare(open: bool) {
    BARE.store(open, Ordering::SeqCst);
}

/// A socket of the bare way, bound to nothing: refused while it is shut.
fn bare(ty: Type, v4: bool) -> io::Result<Socket> {
    if !BARE.load(Ordering::SeqCst) {
        return Err(shut());
    }
    let s = Socket::new(if v4 { Domain::IPV4 } else { Domain::IPV6 }, ty, None)?;
    s.set_nonblocking(true)?;
    Ok(s)
}

/// Opens a TCP connection to `to` by the bare way. Closing it ends it at once:
/// what was not sent yet is dropped, so nothing of it is sent again later.
///
/// # Errors
/// While the bare way is shut, or when the connection fails.
pub(crate) async fn connect_bare(to: SocketAddr) -> io::Result<TcpStream> {
    let s = bare(Type::STREAM, to.is_ipv4())?;
    s.set_linger(Some(Duration::ZERO))?;
    TcpSocket::from_std_stream(std::net::TcpStream::from(s)).connect(to).await
}

/// Resolves `HOST:PORT` by the bare way. It asks as through the VPN, not the
/// machine's resolver: a question given to that one is asked again for seconds
/// after the way is shut. An onion address is asked of nobody.
pub(crate) async fn resolve_bare(name: &str) -> Vec<SocketAddr> {
    if let Ok(a) = name.parse::<SocketAddr>() {
        return vec![a];
    }
    let Some((host, port)) = host_port(name).filter(|_| !n333_modkit::way::is_onion(name)) else { return Vec::new() };
    let own: Vec<SocketAddr> = VPN_RESOLVERS.iter().filter_map(|r| r.parse().ok()).collect();
    let sock = |v4| UdpSocket::from_std(std::net::UdpSocket::from(bare(Type::DGRAM, v4)?));
    ask((true, true), sock, host, &own).await.into_iter().map(|ip| SocketAddr::new(ip, port)).collect()
}

/// Sets the resolvers asked through the VPN; none means [`VPN_RESOLVERS`].
pub fn set_resolvers(list: Vec<SocketAddr>) {
    if let Ok(mut r) = RESOLVERS.write() {
        *r = list;
    }
}

fn resolvers() -> Vec<SocketAddr> {
    let set = RESOLVERS.read().map(|r| r.clone()).unwrap_or_default();
    if set.is_empty() { VPN_RESOLVERS.iter().filter_map(|r| r.parse().ok()).collect() } else { set }
}

fn shut() -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, "the VPN or Tor is off: nothing leaves")
}

/// The VPN's own address of `local`'s family, with `local`'s port.
fn through(t: &Tunnel, local: SocketAddr) -> io::Result<SocketAddr> {
    let ip = if local.is_ipv4() { t.v4.map(IpAddr::V4) } else { t.v6.map(IpAddr::V6) };
    let ip = ip.ok_or_else(|| io::Error::new(io::ErrorKind::AddrNotAvailable, "the VPN has no address of this family"))?;
    Ok(SocketAddr::new(ip, local.port()))
}

/// Binds `s` to the VPN's interface (Linux, macOS); see the module text for Windows.
#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos", target_os = "ios"))]
fn pin(s: &Socket, t: &Tunnel, v4: bool) -> io::Result<()> {
    if v4 { s.bind_device_by_index_v4(Some(t.index)) } else { s.bind_device_by_index_v6(Some(t.index)) }
}

#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos", target_os = "ios")))]
#[allow(clippy::unnecessary_wraps, reason = "the same signature as where binding to an interface can fail")]
fn pin(_: &Socket, _: &Tunnel, _: bool) -> io::Result<()> {
    Ok(())
}

/// How a socket shares its port.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Share {
    /// Not at all.
    No,
    /// As the runtime's own listeners: a port a stopped node left in TIME_WAIT
    /// is free again at once (on Windows the option would let others take it).
    Listen,
    /// With other sockets of the port (the simultaneous open of `crate::punch`).
    Port,
}

/// A socket of `ty` at `local` for traffic with `peer`: bound as [`now`] says
/// unless `peer` is this machine's loopback.
fn make(ty: Type, local: SocketAddr, peer_loopback: bool, share: Share) -> io::Result<Socket> {
    let v4 = local.is_ipv4();
    let reuse = share == Share::Port;
    let s = Socket::new(if v4 { Domain::IPV4 } else { Domain::IPV6 }, ty, None)?;
    if reuse || (cfg!(unix) && share == Share::Listen) {
        s.set_reuse_address(true)?;
    }
    if reuse {
        #[cfg(all(unix, not(any(target_os = "solaris", target_os = "illumos", target_os = "cygwin"))))]
        s.set_reuse_port(true)?;
    }
    s.set_nonblocking(true)?;
    let at = match now() {
        _ if peer_loopback || local.ip().is_loopback() => Some(local),
        // A dial from any port binds nothing: the system picks as it always did.
        Egress::Open => Some(local).filter(|l| share != Share::No || ty == Type::DGRAM || l.port() != 0 || !l.ip().is_unspecified()),
        Egress::Shut => return Err(shut()),
        Egress::Vpn(t) => {
            let at = through(&t, local)?;
            if !v4 {
                s.set_only_v6(true)?;
            }
            pin(&s, &t, v4)?;
            Some(at)
        }
    };
    if let Some(at) = at {
        s.bind(&at.into())?;
    }
    Ok(s)
}

fn any(v4: bool, port: u16) -> SocketAddr {
    SocketAddr::new(if v4 { IpAddr::V4(Ipv4Addr::UNSPECIFIED) } else { IpAddr::V6(Ipv6Addr::UNSPECIFIED) }, port)
}

/// A TCP socket to dial `to` with, from port `port` (0: any), shared with
/// other sockets of that port when `reuse`.
///
/// # Errors
/// While the VPN is down, when it has no address of `to`'s family, or when the
/// system refuses the socket.
pub fn tcp(to: SocketAddr, port: u16, reuse: bool) -> io::Result<TcpSocket> {
    let s = make(Type::STREAM, any(to.is_ipv4(), port), to.ip().is_loopback(), if reuse { Share::Port } else { Share::No })?;
    Ok(TcpSocket::from_std_stream(std::net::TcpStream::from(s)))
}

/// A TCP socket to dial from `local` (a port of 0: any), bound before it
/// dials so its address is known first (as `crate::gateway` needs).
///
/// # Errors
/// As [`tcp`].
pub fn tcp_from(local: SocketAddr) -> io::Result<TcpSocket> {
    let s = make(Type::STREAM, local, false, Share::No)?;
    Ok(TcpSocket::from_std_stream(std::net::TcpStream::from(s)))
}

/// A TCP socket listening at `local` and shared with dials from its port (as
/// `crate::punch` needs), bound as [`tcp`] binds.
///
/// # Errors
/// As [`tcp`].
pub fn tcp_shared(local: SocketAddr) -> io::Result<TcpSocket> {
    let s = make(Type::STREAM, local, false, Share::Port)?;
    Ok(TcpSocket::from_std_stream(std::net::TcpStream::from(s)))
}

/// Opens a TCP connection to `to`.
///
/// # Errors
/// As [`tcp`], or when the connection fails.
pub async fn connect(to: SocketAddr) -> io::Result<TcpStream> {
    tcp(to, 0, false)?.connect(to).await
}

/// A listening TCP socket at `local`: through the VPN at its address with
/// `local`'s port, so connections arriving any other way never reach the node.
///
/// # Errors
/// As [`tcp`], or when the address is taken.
pub fn listen(local: SocketAddr) -> io::Result<TcpListener> {
    let s = make(Type::STREAM, local, false, Share::Listen)?;
    s.listen(1024)?;
    TcpListener::from_std(std::net::TcpListener::from(s))
}

/// A UDP socket at `local` (a port of 0: any).
///
/// # Errors
/// As [`tcp`].
pub fn udp_std(local: SocketAddr) -> io::Result<std::net::UdpSocket> {
    Ok(std::net::UdpSocket::from(make(Type::DGRAM, local, false, Share::No)?))
}

/// A UDP socket of the runtime at `local`.
///
/// # Errors
/// As [`tcp`].
pub fn udp(local: SocketAddr) -> io::Result<UdpSocket> {
    UdpSocket::from_std(udp_std(local)?)
}

/// Splits `HOST:PORT` (or `[v6]:PORT`).
fn host_port(name: &str) -> Option<(&str, u16)> {
    let (host, port) = name.rsplit_once(':')?;
    let host = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    Some((host, port.parse().ok()?))
}

/// Resolves `HOST:PORT` (or reads `IP:PORT`): with no VPN by the machine's
/// resolver, through the VPN by DNS over it, while it is down not at all.
pub async fn resolve(name: &str) -> Vec<SocketAddr> {
    if let Ok(a) = name.parse::<SocketAddr>() {
        return vec![a];
    }
    match now() {
        Egress::Open => match tokio::time::timeout(RESOLVE, tokio::net::lookup_host(name)).await {
            Ok(Ok(found)) => found.collect(),
            _ => Vec::new(),
        },
        Egress::Shut => Vec::new(),
        Egress::Vpn(t) => match host_port(name) {
            Some((host, port)) => {
                ask((t.v4.is_some(), t.v6.is_some()), |v4| udp(any(v4, 0)), host, &resolvers()).await.into_iter().map(|ip| SocketAddr::new(ip, port)).collect()
            }
            None => Vec::new(),
        },
    }
}

/// The question for `host` of `kind` with id `id`.
fn question(host: &str, kind: simple_dns::TYPE, id: u16) -> Option<Vec<u8>> {
    let mut p = simple_dns::Packet::new_query(id);
    p.set_flags(simple_dns::PacketFlag::RECURSION_DESIRED);
    let name = simple_dns::Name::new(host).ok()?;
    p.questions.push(simple_dns::Question::new(name, kind.into(), simple_dns::CLASS::IN.into(), false));
    p.build_bytes_vec().ok()
}

/// The addresses an answer with one of `ids` gives.
fn answers(bytes: &[u8], ids: &[u16]) -> Option<Vec<IpAddr>> {
    let p = simple_dns::Packet::parse(bytes).ok()?;
    ids.contains(&p.id()).then(|| {
        p.answers
            .iter()
            .filter_map(|r| match &r.rdata {
                simple_dns::rdata::RData::A(a) => Some(IpAddr::V4(Ipv4Addr::from(a.address))),
                simple_dns::rdata::RData::AAAA(a) => Some(IpAddr::V6(Ipv6Addr::from(a.address))),
                _ => None,
            })
            .collect()
    })
}

/// Asks `resolvers` for `host`'s addresses, each in turn until one answers, from
/// a socket `open` makes (true: IPv4). A way with no address of a family
/// (`v4`, `v6`) neither asks over it nor, without IPv6, for addresses of it.
async fn ask((v4, v6): (bool, bool), open: impl Fn(bool) -> io::Result<UdpSocket>, host: &str, resolvers: &[SocketAddr]) -> Vec<IpAddr> {
    let reachable = resolvers.iter().filter(|r| if r.is_ipv4() { v4 } else { v6 });
    for server in reachable {
        let Ok(sock) = open(server.is_ipv4()) else { continue };
        let mut kinds = vec![simple_dns::TYPE::A];
        if v6 {
            kinds.push(simple_dns::TYPE::AAAA);
        }
        let mut ids = Vec::new();
        for kind in kinds {
            let mut b = [0u8; 2];
            let _ = getrandom::fill(&mut b);
            let id = u16::from_le_bytes(b);
            if let Some(q) = question(host, kind, id)
                && sock.send_to(&q, server).await.is_ok()
            {
                ids.push(id);
            }
        }
        let (mut found, mut heard) = (Vec::new(), 0);
        let deadline = tokio::time::Instant::now() + RESOLVE;
        let mut buf = [0u8; 1500];
        while heard < ids.len() {
            let Ok(Ok((n, from))) = tokio::time::timeout_at(deadline, sock.recv_from(&mut buf)).await else { break };
            if from != *server {
                continue;
            }
            if let Some(a) = buf.get(..n).and_then(|b| answers(b, &ids)) {
                heard += 1;
                found.extend(a);
            }
        }
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::num::NonZeroU32;

    /// The loopback interface standing in for a VPN: index and address.
    fn lo() -> Tunnel {
        let index = if_addrs::get_if_addrs().unwrap().into_iter().find(|i| i.is_loopback() && i.ip().is_ipv4()).and_then(|i| i.index).unwrap();
        Tunnel { index: NonZeroU32::new(index).unwrap(), v4: Some(Ipv4Addr::LOCALHOST), v6: None }
    }

    /// A resolver that answers every A question with 10.33.0.9.
    async fn resolver(sock: UdpSocket) {
        let mut buf = [0u8; 512];
        while let Ok((n, from)) = sock.recv_from(&mut buf).await {
            let q = simple_dns::Packet::parse(&buf[..n]).unwrap();
            let mut r = simple_dns::Packet::new_reply(q.id());
            for question in &q.questions {
                if question.qtype == simple_dns::TYPE::A.into() {
                    let a = simple_dns::rdata::RData::A(simple_dns::rdata::A { address: u32::from(Ipv4Addr::new(10, 33, 0, 9)) });
                    r.answers.push(simple_dns::ResourceRecord::new(question.qname.clone(), simple_dns::CLASS::IN, 60, a));
                }
            }
            sock.send_to(&r.build_bytes_vec().unwrap(), from).await.unwrap();
        }
    }

    #[test]
    fn names_go_as_dns_questions_over_the_vpn() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            let at = server.local_addr().unwrap();
            tokio::spawn(resolver(server));
            let from = |v4| udp(any(v4, 0));
            let found = ask((true, false), from, "meet.example", &[at]).await;
            assert_eq!(found, vec![IpAddr::V4(Ipv4Addr::new(10, 33, 0, 9))]);
            assert!(ask((false, false), from, "meet.example", &[at]).await.is_empty(), "a VPN without IPv4 does not ask an IPv4 resolver");
        });
    }

    #[test]
    fn a_socket_through_the_vpn_is_bound_to_it_and_none_is_made_while_it_is_down() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let t = lo();
            let to: SocketAddr = "192.0.2.1:3333".parse().unwrap();
            // `make` reads the process's egress; the tests of this crate run in
            // one process, so this one builds what `Vpn` builds without setting it.
            let s = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
            pin(&s, &t, true).unwrap();
            s.bind(&through(&t, any(true, 0)).unwrap().into()).unwrap();
            #[cfg(target_os = "linux")]
            assert_eq!(s.device_index_v4().unwrap(), Some(t.index));
            assert_eq!(s.local_addr().unwrap().as_socket().unwrap().ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
            assert!(through(&Tunnel { v4: None, ..t }, to).is_err(), "no IPv4 through a VPN without one");
            assert_eq!(host_port("[::1]:53"), Some(("::1", 53)));
            assert_eq!(host_port("meet.the333.dev:3330"), Some(("meet.the333.dev", 3330)));
        });
    }
}
