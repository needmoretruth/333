//! `n333-lab gateway MODE LAN WAN`: a home router's port mapping service, run
//! inside a lab router namespace (`crate::natlab`). MODE is `upnp` (SSDP on
//! 239.255.255.250:1900, a device description and SOAP control on LAN:5000),
//! `natpmp` or `pcp` (UDP LAN:5351, RFC 6886 and RFC 6887 MAP). Each mapping it
//! grants becomes an element of the router's `ports` map, so the router really
//! forwards the port; `crate::natlab::forget_ports` takes them away again. It
//! answers only on the router's inside address, as a real router does.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Adds (or with `None` removes) TCP port `ext` going to `to`.
fn map(ext: u16, to: Option<(Ipv4Addr, u16)>) -> bool {
    let element = match to {
        Some((ip, port)) => format!("{{ {ext} : {ip} . {port} }}"),
        None => format!("{{ {ext} }}"),
    };
    let verb = if to.is_some() { "add" } else { "delete" };
    let ok = Command::new("nft").args([verb, "element", "ip", "nat", "ports", &element]).status().is_ok_and(|s| s.success());
    println!("gateway {verb} {element}: {}", if ok { "ok" } else { "failed" });
    ok
}

fn epoch() -> [u8; 4] {
    u32::try_from(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() % 100_000)).unwrap_or(0).to_be_bytes()
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b.get(at).copied().unwrap_or(0), b.get(at + 1).copied().unwrap_or(0)])
}

/// The answer to one NAT-PMP request from `from`, if it reads.
fn natpmp(req: &[u8], from: Ipv4Addr, wan: Ipv4Addr) -> Option<Vec<u8>> {
    let op = *req.get(1)?;
    let mut out = vec![0, 128 + op, 0, 0];
    out.extend_from_slice(&epoch());
    match op {
        0 => out.extend_from_slice(&wan.octets()),
        2 if req.len() >= 12 => {
            let (internal, suggested) = (be16(req, 4), be16(req, 6));
            let life = req.get(8..12)?;
            let ext = if suggested == 0 { internal } else { suggested };
            let granted = if life == [0, 0, 0, 0] { map(ext, None) } else { map(ext, Some((from, internal))) };
            if !granted {
                *out.get_mut(3)? = 3;
            }
            out.extend_from_slice(&internal.to_be_bytes());
            out.extend_from_slice(&ext.to_be_bytes());
            out.extend_from_slice(life);
        }
        _ => *out.get_mut(3)? = 5,
    }
    Some(out)
}

/// The answer to one PCP MAP request from `from`, if it reads (RFC 6887 11.1).
fn pcp(req: &[u8], from: Ipv4Addr, wan: Ipv4Addr) -> Option<Vec<u8>> {
    let op = *req.get(1)? & 0x7f;
    if op != 1 || req.len() < 60 {
        return None;
    }
    let life = req.get(4..8)?;
    let (internal, suggested) = (be16(req, 40), be16(req, 42));
    let ext = if suggested == 0 { internal } else { suggested };
    let granted = if life == [0, 0, 0, 0] { map(ext, None) } else { map(ext, Some((from, internal))) };
    let mut out = vec![2, 0x80 | op, 0, if granted { 0 } else { 8 }];
    out.extend_from_slice(life);
    out.extend_from_slice(&epoch());
    out.extend_from_slice(&[0; 12]);
    out.extend_from_slice(req.get(24..42)?);
    out.extend_from_slice(&ext.to_be_bytes());
    out.extend_from_slice(&wan.to_ipv6_mapped().octets());
    Some(out)
}

/// NAT-PMP or PCP on `lan`:5351.
fn port_control(lan: Ipv4Addr, wan: Ipv4Addr, speaks_pcp: bool) -> io::Result<()> {
    let sock = UdpSocket::bind(SocketAddrV4::new(lan, 5351))?;
    let mut buf = [0u8; 1100];
    loop {
        let (n, from) = sock.recv_from(&mut buf)?;
        let (std::net::SocketAddr::V4(v4), Some(req)) = (from, buf.get(..n)) else { continue };
        let answer = match (req.first(), speaks_pcp) {
            (Some(0), false) => natpmp(req, *v4.ip(), wan),
            (Some(2), true) => pcp(req, *v4.ip(), wan),
            // A NAT-PMP router answers a PCP request: unsupported version (RFC 6887 9).
            (Some(2), false) => Some([vec![0, 0x80 | req.get(1).copied().unwrap_or(0) & 0x7f, 0, 1], epoch().to_vec()].concat()),
            _ => None,
        };
        if let Some(a) = answer {
            sock.send_to(&a, from)?;
        }
    }
}

const DESCRIPTION: &str = "<?xml version=\"1.0\"?><root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device><deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType>\
<deviceList><device><deviceType>urn:schemas-upnp-org:device:WANDevice:1</deviceType><deviceList><device><deviceType>urn:schemas-upnp-org:device:WANConnectionDevice:1</deviceType>\
<serviceList><service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType><serviceId>urn:upnp-org:serviceId:WANIPConn1</serviceId><controlURL>/ctl/IPConn</controlURL></service></serviceList>\
</device></deviceList></device></deviceList></device></root>";

/// The text of element `name` in a SOAP body.
fn arg<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = body.find(&open)? + open.len();
    body.get(start..)?.split('<').next()
}

/// One HTTP exchange on the control port.
fn http(mut s: TcpStream, wan: Ipv4Addr) -> io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?);
    let (mut first, mut head) = (String::new(), Vec::new());
    r.read_line(&mut first)?;
    loop {
        let mut l = String::new();
        if r.read_line(&mut l)? == 0 || l.trim().is_empty() {
            break;
        }
        head.push(l);
    }
    let get = |k: &str| head.iter().find_map(|l| l.split_once(':').filter(|(n, _)| n.trim().eq_ignore_ascii_case(k)).map(|(_, v)| v.trim().to_string()));
    let mut body = vec![0u8; get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0usize).min(65536)];
    r.read_exact(&mut body)?;
    let body = String::from_utf8_lossy(&body);
    let action = get("soapaction").unwrap_or_default();
    let service = "urn:schemas-upnp-org:service:WANIPConnection:1";
    let ok = |inner: &str, name: &str| {
        format!(
            "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><u:{name}Response xmlns:u=\"{service}\">{inner}</u:{name}Response></s:Body></s:Envelope>"
        )
    };
    let (code, out) = if first.starts_with("GET") {
        (200, DESCRIPTION.to_string())
    } else if action.contains("#GetExternalIPAddress") {
        (200, ok(&format!("<NewExternalIPAddress>{wan}</NewExternalIPAddress>"), "GetExternalIPAddress"))
    } else if action.contains("#AddPortMapping") {
        let ext = arg(&body, "NewExternalPort").and_then(|p| p.parse().ok()).unwrap_or(0);
        let int = arg(&body, "NewInternalPort").and_then(|p| p.parse().ok()).unwrap_or(0);
        let client: Option<Ipv4Addr> = arg(&body, "NewInternalClient").and_then(|c| c.parse().ok());
        match client {
            Some(c) if ext != 0 && map(ext, Some((c, int))) => (200, ok("", "AddPortMapping")),
            _ => (
                500,
                "<s:Envelope><s:Body><s:Fault><detail><UPnPError><errorCode>718</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>".to_string(),
            ),
        }
    } else if action.contains("#DeletePortMapping") {
        let ext = arg(&body, "NewExternalPort").and_then(|p| p.parse().ok()).unwrap_or(0);
        map(ext, None);
        (200, ok("", "DeletePortMapping"))
    } else {
        (404, String::new())
    };
    write!(s, "HTTP/1.1 {code} X\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len())
}

/// UPnP: SSDP answers and the control port.
fn upnp(lan: Ipv4Addr, wan: Ipv4Addr) -> io::Result<()> {
    let control = TcpListener::bind(SocketAddrV4::new(lan, 5000))?;
    std::thread::spawn(move || {
        for s in control.incoming().flatten() {
            let _ = http(s, wan);
        }
    });
    let ssdp = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 1900))?;
    ssdp.join_multicast_v4(&Ipv4Addr::new(239, 255, 255, 250), &lan)?;
    let mut buf = [0u8; 2048];
    loop {
        let (n, from) = ssdp.recv_from(&mut buf)?;
        let text = String::from_utf8_lossy(buf.get(..n).unwrap_or_default());
        if text.starts_with("M-SEARCH") && text.contains("InternetGatewayDevice") {
            let answer = format!(
                "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nUSN: uuid:lab-gateway::urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nEXT:\r\nSERVER: lab UPnP/1.1\r\nLOCATION: http://{lan}:5000/desc.xml\r\n\r\n"
            );
            ssdp.send_to(answer.as_bytes(), from)?;
        }
    }
}

/// Runs the service until killed.
pub(crate) fn run(mode: &str, lan: &str, wan: &str) -> io::Result<()> {
    let (lan, wan): (Ipv4Addr, Ipv4Addr) = (lan.parse().map_err(io::Error::other)?, wan.parse().map_err(io::Error::other)?);
    println!("gateway {mode} on {lan}, outside {wan}");
    io::stdout().flush()?;
    match mode {
        "upnp" => upnp(lan, wan),
        "natpmp" => port_control(lan, wan, false),
        "pcp" => port_control(lan, wan, true),
        _ => Err(io::Error::other("mode: upnp, natpmp or pcp")),
    }
}
