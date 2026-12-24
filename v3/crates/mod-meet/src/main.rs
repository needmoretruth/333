//! `333-mod-meet`: a meeting point anyone can run.
//!
//! A meeting point keeps the signed address records its visitors leave and hands
//! them to later visitors of the same network. It can hide records, choose which
//! to hand out, or vanish; it cannot make one, because each is signed by its
//! identity and the node at the address must show that identity. It does learn the
//! address of every visitor: that is what a meeting point is.
//!
//! Most nodes never run one, so it is a module rather than part of `333-nano`:
//! `333-nano module add meet` and `333-nano module set meet listen IP:PORT`, and
//! the node starts it with itself. It also runs alone, without a node:
//! `333-mod-meet --listen IP:PORT`.

#![forbid(unsafe_code)]

use n333_meet::Board;
use n333_modkit::Link;
use n333_modkit::link::Order;
use n333_msg::{Meet, Met};
use n333_wire::{Frame, Kind, LENGTH_LEN, frame_length};
use std::io;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// How long one exchange with a visitor may take.
const EXCHANGE: Duration = Duration::from_secs(10);

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Reads one frame.
async fn read_frame(s: &mut TcpStream) -> Option<Frame> {
    let mut prefix = [0u8; LENGTH_LEN];
    s.read_exact(&mut prefix).await.ok()?;
    let mut body = vec![0u8; frame_length(prefix)?];
    s.read_exact(&mut body).await.ok()?;
    Frame::from_bytes(body)
}

/// Answers one visitor.
async fn answer(mut s: TcpStream, from: SocketAddr, board: Arc<Mutex<Board>>) -> Option<()> {
    let f = read_frame(&mut s).await?;
    let m: Meet = (f.kind == Kind::Meet.number()).then(|| f.read().ok()).flatten()?;
    let met = {
        // A poisoned lock means a visit panicked; the board is still whole records.
        let mut b = board.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(r) = &m.visit {
            let kept = b.visit(&m.genesis, from.ip(), r, &mut |k, d, body, scheme, sig| n333_crypto::verify(k, d, body, scheme, sig).is_ok());
            n333_modkit::errln!("{} visit {}", unix_now(), if kept.is_ok() { "kept" } else { "refused" });
        }
        Met { records: b.answer(&m.genesis) }
    };
    s.write_all(&Frame::of(Kind::Met.number(), &met).to_bytes()).await.ok()?;
    s.shutdown().await.ok()
}

/// Answers visitors on `listener` until the process ends.
async fn serve(listener: TcpListener) -> io::Result<()> {
    let board = Arc::new(Mutex::new(Board::new()));
    loop {
        let (s, from) = listener.accept().await?;
        let board = Arc::clone(&board);
        tokio::spawn(async move { tokio::time::timeout(EXCHANGE, answer(s, from, board)).await });
    }
}

/// Runs as a module of a node: the listening address comes in the Setup.
async fn as_module() -> io::Result<()> {
    let mut link = Link::from_stdio()?;
    let setup = link.hello("meet", env!("CARGO_PKG_VERSION"), &["meet"]).await?;
    // A meeting point answers whoever reaches its address, on whatever network:
    // under the node's VPN lock it does not run, nor while the node is held back
    // because its Tor is off.
    if setup.get(n333_modkit::VPN_PROXY).is_some() {
        link.state(&[("ready", "0"), ("problem", "a meeting point does not run under the VPN lock or while the node waits for Tor")]).await?;
        while !matches!(link.order().await, Order::Stop) {}
        return Ok(());
    }
    let Some(listen) = setup.get("listen").and_then(|l| l.parse::<SocketAddr>().ok()) else {
        link.state(&[("ready", "0"), ("problem", "no listen address: 333-nano module set meet listen IP:PORT")]).await?;
        while !matches!(link.order().await, Order::Stop) {}
        return Ok(());
    };
    let listener = match TcpListener::bind(listen).await {
        Ok(l) => l,
        Err(e) => {
            link.state(&[("ready", "0"), ("problem", &format!("cannot listen on {listen}: {e}"))]).await?;
            while !matches!(link.order().await, Order::Stop) {}
            return Ok(());
        }
    };
    n333_modkit::errln!("{} meeting point on {listen}; it learns the address of every visitor", unix_now());
    let shown = listen.to_string();
    let state = [("ready", "1"), ("listening", shown.as_str())];
    link.state(&state).await?;
    let server = tokio::spawn(serve(listener));
    while let Order::Ask = link.order().await {
        link.state(&state).await?;
    }
    server.abort();
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build() else {
        return ExitCode::FAILURE;
    };
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--listen", addr] => match addr.parse::<SocketAddr>() {
            Ok(a) => rt.block_on(async move {
                let l = TcpListener::bind(a).await?;
                n333_modkit::outln!("{} meeting point on {a}; it learns the address of every visitor", unix_now());
                serve(l).await
            }),
            Err(_) => Err(io::Error::other("--listen takes IP:PORT")),
        },
        [] => rt.block_on(as_module()).map_err(|e| io::Error::other(format!("{e} (started by 333-nano, or run with --listen IP:PORT)"))),
        _ => Err(io::Error::other("usage: 333-mod-meet [--listen IP:PORT]")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{e}");
            ExitCode::FAILURE
        }
    }
}
