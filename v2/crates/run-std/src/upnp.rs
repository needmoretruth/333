//! Asking a home router over UPnP IGD to send a TCP port to this machine: SSDP
//! to find it, its device description to find the WAN connection service, and
//! three SOAP calls (AddPortMapping, GetExternalIPAddress, DeletePortMapping).
//!
//! Written here rather than taken from `igd-next`: that crate always pulls
//! `attohttpc` (MPL-2.0, outside the licences this project takes) and an HTTP/2
//! stack, for four requests of a few hundred bytes to a box one hop away. Only
//! the router of the machine's own network is ever asked: the SSDP search leaves
//! with a TTL of 1, so it never crosses a router.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};

/// The SSDP multicast group and port (UPnP Device Architecture).
const SSDP: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900);

/// How long the search waits for routers to answer (its MX is 1 second).
const SEARCH: Duration = Duration::from_millis(1500);

/// How long one HTTP exchange with the router may take.
const HTTP: Duration = Duration::from_secs(3);

/// The most bytes read of one answer: a device description is a few KB.
const MAX_ANSWER: u64 = 64 * 1024;

/// What the device types searched for are.
const SEARCHED: [&str; 2] = ["urn:schemas-upnp-org:device:InternetGatewayDevice:1", "urn:schemas-upnp-org:device:InternetGatewayDevice:2"];

/// A router's WAN connection service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Gateway {
    /// Where its control URL is.
    pub at: SocketAddr,
    /// The control URL's path.
    pub path: String,
    /// The service type (WANIPConnection or WANPPPConnection, version 1 or 2).
    pub service: String,
    /// This machine's address on the router's network.
    pub local: Ipv4Addr,
}

/// What a SOAP call came back with.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// Done; the answer's body.
    Ok(String),
    /// A UPnP error code (725: the router takes permanent mappings only).
    Error(u16),
    /// No answer, or one that does not read.
    Nothing,
}

/// Finds the router's WAN connection service, if a router answers the search.
pub(crate) async fn find() -> Option<Gateway> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    sock.set_multicast_ttl_v4(1).ok()?;
    for st in SEARCHED {
        let ask = format!("M-SEARCH * HTTP/1.1\r\nHOST: {SSDP}\r\nST: {st}\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\n\r\n");
        sock.send_to(ask.as_bytes(), SSDP).await.ok()?;
    }
    let until = tokio::time::Instant::now() + SEARCH;
    let mut buf = [0u8; 2048];
    while let Ok(Ok((n, from))) = tokio::time::timeout_at(until, sock.recv_from(&mut buf)).await {
        let text = String::from_utf8_lossy(buf.get(..n)?);
        let Some(location) = header(&text, "location") else { continue };
        if let Some(g) = describe(location, from).await {
            return Some(g);
        }
    }
    None
}

/// Reads the device description at `location` (from a router at `from`) for its
/// WAN connection service.
async fn describe(location: &str, from: SocketAddr) -> Option<Gateway> {
    let (at, path) = url(location)?;
    // A description elsewhere than the router that answered is not followed.
    if at.ip() != from.ip() {
        return None;
    }
    let req = format!("GET {path} HTTP/1.1\r\nHost: {at}\r\nConnection: close\r\n\r\n");
    let (code, body) = exchange(at, req.as_bytes()).await?;
    if code != 200 {
        return None;
    }
    let (service, control) = body.split("<service>").skip(1).find_map(|s| {
        let t = tag(s, "serviceType")?;
        (t.contains(":WANIPConnection:") || t.contains(":WANPPPConnection:")).then(|| Some((t.to_string(), tag(s, "controlURL")?.to_string())))?
    })?;
    let (at, path) = if control.starts_with("http://") { url(&control)? } else { (at, if control.starts_with('/') { control } else { format!("/{control}") }) };
    let local = local_toward(at).await?;
    Some(Gateway { at, path, service, local })
}

/// This machine's address on the way to `to` (no packet is sent).
async fn local_toward(to: SocketAddr) -> Option<Ipv4Addr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    s.connect(to).await.ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) => Some(ip),
        std::net::IpAddr::V6(_) => None,
    }
}

impl Gateway {
    /// Calls `action` with `args` (already XML elements).
    async fn call(&self, action: &str, args: &str) -> Said {
        let body = format!(
            "<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{}\">{args}</u:{action}></s:Body></s:Envelope>\r\n",
            self.service
        );
        let req = format!(
            "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{}#{action}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.path,
            self.at,
            self.service,
            body.len()
        );
        match exchange(self.at, req.as_bytes()).await {
            Some((200, body)) => Said::Ok(body),
            Some((_, body)) => tag(&body, "errorCode").and_then(|c| c.trim().parse().ok()).map_or(Said::Nothing, Said::Error),
            None => Said::Nothing,
        }
    }

    /// Asks for TCP `external` on the router to reach `internal` here for `lease`
    /// seconds (0: until removed).
    pub(crate) async fn add(&self, external: u16, internal: u16, lease: u32) -> Said {
        let args = format!(
            "<NewRemoteHost></NewRemoteHost><NewExternalPort>{external}</NewExternalPort><NewProtocol>TCP</NewProtocol><NewInternalPort>{internal}</NewInternalPort><NewInternalClient>{}</NewInternalClient><NewEnabled>1</NewEnabled><NewPortMappingDescription>333</NewPortMappingDescription><NewLeaseDuration>{lease}</NewLeaseDuration>",
            self.local
        );
        self.call("AddPortMapping", &args).await
    }

    /// The address the router says it has outside.
    pub(crate) async fn external(&self) -> Option<Ipv4Addr> {
        match self.call("GetExternalIPAddress", "").await {
            Said::Ok(body) => tag(&body, "NewExternalIPAddress")?.trim().parse().ok(),
            _ => None,
        }
    }

    /// Gives back TCP `external`.
    pub(crate) async fn delete(&self, external: u16) -> Said {
        self.call("DeletePortMapping", &format!("<NewRemoteHost></NewRemoteHost><NewExternalPort>{external}</NewExternalPort><NewProtocol>TCP</NewProtocol>"))
            .await
    }
}

/// One HTTP/1.1 exchange: the status code and the body (chunked or not).
async fn exchange(at: SocketAddr, req: &[u8]) -> Option<(u16, String)> {
    let go = async {
        let mut s = TcpStream::connect(at).await.ok()?;
        s.write_all(req).await.ok()?;
        let mut raw = Vec::new();
        s.take(MAX_ANSWER).read_to_end(&mut raw).await.ok()?;
        Some(raw)
    };
    let raw = tokio::time::timeout(HTTP, go).await.ok()??;
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let code = head.split_whitespace().nth(1)?.parse().ok()?;
    let chunked = header(head, "transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
    Some((code, if chunked { unchunk(body)? } else { body.to_string() }))
}

/// The body of a chunked answer.
fn unchunk(mut rest: &str) -> Option<String> {
    let mut out = String::new();
    loop {
        let (size, after) = rest.split_once("\r\n")?;
        let n = usize::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
        if n == 0 {
            return Some(out);
        }
        out.push_str(after.get(..n)?);
        rest = after.get(n..)?.strip_prefix("\r\n")?;
    }
}

/// The value of header `name` (any case) in an HTTP head.
fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

/// The text of the first element `name` in `xml`, with or without a namespace prefix.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let close = format!("{name}>");
    let mut from = 0;
    while let Some(i) = xml.get(from..)?.find(&close).map(|i| i + from) {
        let before = xml.get(..i)?;
        let opening = before.ends_with('<')
            || before.rfind('<').is_some_and(|o| before.get(o + 1..).is_some_and(|p| !p.starts_with('/') && p.ends_with(':') && !p.contains(['>', ' '])));
        if opening {
            let value = xml.get(i + close.len()..)?;
            return value.split('<').next();
        }
        from = i + close.len();
    }
    None
}

/// The address and path of an `http://host:port/path` URL with a numeric host.
fn url(u: &str) -> Option<(SocketAddr, String)> {
    let rest = u.trim().strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').map_or((rest, "/".to_string()), |(h, p)| (h, format!("/{p}")));
    let at = host.parse().ok().or_else(|| host.parse::<Ipv4Addr>().ok().map(|ip| SocketAddr::from((ip, 80))))?;
    Some((at, path))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_routers_send() {
        let desc = "<root><device><serviceList><service><serviceType>urn:schemas-upnp-org:service:Layer3Forwarding:1</serviceType><controlURL>/l3f</controlURL></service>\
                    <service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType><controlURL>/ctl/IPConn</controlURL></service></serviceList></device></root>";
        let found =
            desc.split("<service>").skip(1).find_map(|s| tag(s, "serviceType").filter(|t| t.contains(":WANIPConnection:")).map(|_| tag(s, "controlURL")));
        assert_eq!(found, Some(Some("/ctl/IPConn")));
        let soap = "<s:Envelope><s:Body><u:GetExternalIPAddressResponse xmlns:u=\"x\"><NewExternalIPAddress>203.0.113.7</NewExternalIPAddress></u:GetExternalIPAddressResponse></s:Body></s:Envelope>";
        assert_eq!(tag(soap, "NewExternalIPAddress"), Some("203.0.113.7"));
        assert_eq!(tag("<a:errorCode>725</a:errorCode>", "errorCode"), Some("725"));
        assert_eq!(tag("</errorCode>", "errorCode"), None);
        assert_eq!(header("HTTP/1.1 200 OK\r\nLocation: http://192.168.1.1:5000/d.xml\r\n", "LOCATION"), Some("http://192.168.1.1:5000/d.xml"));
        assert_eq!(url("http://192.168.1.1:5000/d.xml"), Some(("192.168.1.1:5000".parse().unwrap(), "/d.xml".into())));
        assert_eq!(url("http://192.168.1.1/"), Some(("192.168.1.1:80".parse().unwrap(), "/".into())));
        assert_eq!(unchunk("5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"), Some("hello world".into()));
    }
}
