//! The module with the machine's real tor, inside a network namespace with no
//! way out: it writes its configuration, starts tor, reports the SOCKS port and
//! the onion address, sends each of the four bridge types to its transport
//! program (a stand-in that writes down what it was asked), and stops tor when
//! told. Without network tor never finishes connecting, so the module stays
//! `ready 0`; that is also what the node relies on: no direct fallback.
//!
//! Runs only where the namespace has nothing but loopback (and `tor` is
//! installed); anywhere else it returns at once, so tor never reaches a real
//! network from a test:
//! `unshare -rn cargo test -p n333-mod-tor --test netns` (or run the built test
//! binary under `unshare -rn`).

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

use n333_modkit::Message;
use n333_modkit::frame::{HELLO, SETUP, STATE, STOP};

/// The test's side of the module's pipes: frames to it, frames from it.
type Node = (tokio::sync::mpsc::UnboundedSender<Message>, tokio::sync::mpsc::UnboundedReceiver<Message>);
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Whether this process sees only loopback (a fresh network namespace).
fn isolated() -> bool {
    // /proc/net is this process's namespace (/sys/class/net is the namespace sysfs was mounted in).
    std::fs::read_to_string("/proc/net/dev").is_ok_and(|t| t.lines().skip(2).all(|l| l.trim_start().starts_with("lo:")))
}

fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}

fn fake_pt() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    exe.parent().and_then(|d| d.parent()).unwrap().join("examples/fake_pt")
}

/// The four bridge types, and what the transport program must be asked for each.
const BRIDGES: [(&str, &str); 4] = [
    ("obfs4 192.0.2.3:443 FP cert=CERT iat-mode=0", "obfs4 192.0.2.3:443 cert=CERT;iat-mode=0"),
    ("meek 192.0.2.4:80 FP url=https://meek.example/ front=cdn.example", "meek_lite 192.0.2.4:80 url=https://meek.example/;front=cdn.example"),
    ("webtunnel 192.0.2.5:443 FP url=https://wt.example/path ver=0.0.1", "webtunnel 192.0.2.5:443 url=https://wt.example/path;ver=0.0.1"),
    ("snowflake 192.0.2.6:80 FP fingerprint=FP url=https://sf.example/", "snowflake 192.0.2.6:80 fingerprint="),
];

/// Starts the module the way the node does: one end of a socket as its stdin.
fn start(dir: &Path) -> (Child, Node) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_333-mod-tor"))
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(std::fs::File::create(dir.join("module.log")).unwrap())
        .spawn()
        .unwrap();
    let link = n333_modkit::link::attach(child.stdout.take().unwrap(), child.stdin.take().unwrap());
    (child, link)
}

fn setup(dir: &Path, pt: &Path) -> Message {
    let fp = "0123456789ABCDEF0123456789ABCDEF01234567";
    let mut m = Message::new(SETUP).with("home", dir.to_str().unwrap()).with("forward", "3333 127.0.0.1:45678");
    for (line, _) in BRIDGES {
        m.push("bridge", &line.replace("FP", fp));
    }
    m.with("lyrebird", pt.to_str().unwrap()).with("snowflake", pt.to_str().unwrap())
}

/// The module's states until it names an onion address and the transport
/// program was asked for all four bridges; the last state.
async fn until_onion_and_bridges(s: &mut Node, log: &Path) -> Message {
    let t = Instant::now();
    let mut last = Message::new(STATE);
    loop {
        let pt_log = std::fs::read_to_string(log).unwrap_or_default();
        assert!(t.elapsed() < Duration::from_secs(60), "no onion address and four transports within a minute: {last:?}, pt log {pt_log:?}");
        if let Ok(Some(m)) = tokio::time::timeout(Duration::from_secs(2), s.1.recv()).await {
            assert_eq!(m.kind, STATE);
            last = m;
        }
        if last.get("onion").is_some() && BRIDGES.iter().all(|(_, asked)| pt_log.contains(asked)) {
            return last;
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn tor_runs_offline_with_all_four_bridge_types_and_stops() {
    if !isolated() || !on_path("tor") {
        eprintln!("skipped: needs a network namespace with only loopback, and tor");
        return;
    }
    let _ = Command::new("ip").args(["link", "set", "lo", "up"]).status();
    let pt = fake_pt();
    assert!(pt.is_file(), "build the stand-in first: cargo test builds examples ({})", pt.display());
    let dir = std::env::temp_dir().join(format!("n333-mod-tor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (mut child, mut s) = start(&dir);
    let hello = s.1.recv().await.unwrap();
    assert_eq!((hello.kind, hello.get("module")), (HELLO, Some("tor")));
    s.0.send(setup(&dir, &pt).clone()).unwrap();
    let last = until_onion_and_bridges(&mut s, &dir.join("tor/fake-pt.log")).await;
    assert_eq!(last.get("ready"), Some("0"), "no network: never ready");
    let onion = last.get("onion").unwrap();
    assert!(onion.ends_with(".onion:3333") && onion.len() == 56 + ".onion:3333".len(), "{onion}");
    let socks: std::net::SocketAddr = last.get("socks").unwrap().parse().unwrap();
    assert!(std::net::TcpStream::connect(socks).is_ok(), "tor listens on its SOCKS port");
    let rc = std::fs::read_to_string(dir.join("torrc")).unwrap();
    assert!(rc.contains("HiddenServicePort 3333 127.0.0.1:45678"));
    s.0.send(Message::new(STOP).clone()).unwrap();
    let t = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(t.elapsed() < Duration::from_secs(10), "the module ends on Stop");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Tor ended with it: its SOCKS port is closed.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(std::net::TcpStream::connect(socks).is_err(), "tor ended with the module");
    let _ = std::fs::remove_dir_all(&dir);
}
