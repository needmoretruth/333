//! A stand-in pluggable transport for tests in the network namespace: it speaks
//! the client side of the PT protocol (version 1) for every transport tor or arti
//! asks for, and writes down each connection it is asked to make: the transport,
//! the bridge address, and the bridge line's arguments (`url=...`, `cert=...`).
//! That shows the configuration path from a bridge line to the transport program
//! without the real program or any network. Each line of the log is
//! `<transport> <address> <arguments>`; the log is `fake-pt.log` beside the state
//! folder tor or arti gives it.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;

fn log_path() -> PathBuf {
    let state = PathBuf::from(std::env::var("TOR_PT_STATE_LOCATION").unwrap_or_else(|_| ".".into()));
    let base = state.parent().map(PathBuf::from).unwrap_or(state);
    base.join("fake-pt.log")
}

/// One SOCKS5 request with the PT arguments in the user name and password.
fn serve(transport: &str, mut s: TcpStream) -> Option<()> {
    let mut head = [0u8; 2];
    s.read_exact(&mut head).ok()?;
    let mut methods = vec![0u8; usize::from(head[1])];
    s.read_exact(&mut methods).ok()?;
    let auth = methods.contains(&2);
    s.write_all(&[5, if auth { 2 } else { 0 }]).ok()?;
    let mut args = Vec::new();
    if auth {
        let mut v = [0u8; 2];
        s.read_exact(&mut v).ok()?;
        let mut user = vec![0u8; usize::from(v[1])];
        s.read_exact(&mut user).ok()?;
        let mut plen = [0u8; 1];
        s.read_exact(&mut plen).ok()?;
        let mut pass = vec![0u8; usize::from(plen[0])];
        s.read_exact(&mut pass).ok()?;
        args.extend_from_slice(&user);
        if pass != [0] {
            args.extend_from_slice(&pass);
        }
        s.write_all(&[1, 0]).ok()?;
    }
    let mut req = [0u8; 4];
    s.read_exact(&mut req).ok()?;
    let addr = match req[3] {
        1 => {
            let mut b = [0u8; 6];
            s.read_exact(&mut b).ok()?;
            format!("{}.{}.{}.{}:{}", b[0], b[1], b[2], b[3], u16::from_be_bytes([b[4], b[5]]))
        }
        4 => {
            let mut b = [0u8; 18];
            s.read_exact(&mut b).ok()?;
            let ip = std::net::Ipv6Addr::from(<[u8; 16]>::try_from(&b[..16]).ok()?);
            format!("[{ip}]:{}", u16::from_be_bytes([b[16], b[17]]))
        }
        3 => {
            let mut n = [0u8; 1];
            s.read_exact(&mut n).ok()?;
            let mut b = vec![0u8; usize::from(n[0]) + 2];
            s.read_exact(&mut b).ok()?;
            let port = u16::from_be_bytes([b[b.len() - 2], b[b.len() - 1]]);
            format!("{}:{port}", String::from_utf8_lossy(&b[..b.len() - 2]))
        }
        _ => return None,
    };
    let line = format!("{transport} {addr} {}\n", String::from_utf8_lossy(&args));
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log_path()).ok()?;
    f.write_all(line.as_bytes()).ok()?;
    // Refuse: there is no bridge behind this stand-in.
    s.write_all(&[5, 1, 0, 1, 0, 0, 0, 0, 0, 0]).ok()
}

fn main() {
    let transports = std::env::var("TOR_PT_CLIENT_TRANSPORTS").unwrap_or_default();
    println!("VERSION 1");
    for t in transports.split(',').filter(|t| !t.is_empty()) {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        println!("CMETHOD {t} socks5 {}", l.local_addr().expect("addr"));
        let name = t.to_string();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let n = name.clone();
                std::thread::spawn(move || serve(&n, s));
            }
        });
    }
    println!("CMETHODS DONE");
    std::io::stdout().flush().expect("flush");
    // Until tor or arti closes stdin (TOR_PT_EXIT_ON_STDIN_CLOSE) or ends us.
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    if std::env::var("TOR_PT_EXIT_ON_STDIN_CLOSE").as_deref() != Ok("1") {
        loop {
            std::thread::park();
        }
    }
}
