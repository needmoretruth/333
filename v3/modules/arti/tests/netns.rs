//! The module inside a network namespace with no way out: arti starts, the
//! module reports its SOCKS port and its onion address, never says ready, and
//! hands the bridges to their transport program (a stand-in that writes down
//! what it was asked; `crates/mod-tor/examples/fake_pt.rs` of the main
//! workspace). Each of the four bridge types runs alone; that a webtunnel bridge
//! reaches lyrebird with its `url=` and `ver=` is the proof that arti's
//! webtunnel configuration works.
//!
//! Runs only where the namespace has nothing but loopback and `N333_FAKE_PT`
//! names the stand-in; anywhere else it returns at once:
//! `N333_FAKE_PT=<main target>/debug/examples/fake_pt unshare -rn <this test binary>`.

#![allow(clippy::print_stdout, clippy::print_stderr, reason = "a tool of this repository, not a program people run")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

use n333_modkit::Message;
use n333_modkit::frame::{HELLO, SETUP, STATE, STOP};

/// The test's side of the module's pipes: frames to it, frames from it.
type Node = (tokio::sync::mpsc::UnboundedSender<Message>, tokio::sync::mpsc::UnboundedReceiver<Message>);
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn isolated() -> bool {
    // /proc/net is this process's namespace (/sys/class/net is the namespace sysfs was mounted in).
    std::fs::read_to_string("/proc/net/dev").is_ok_and(|t| t.lines().skip(2).all(|l| l.trim_start().starts_with("lo:")))
}

const FP: &str = "0123456789ABCDEF0123456789ABCDEF01234567";

/// The four bridge types, and what the transport program must be asked for each.
const BRIDGES: [(&str, &str); 4] = [
    ("webtunnel 192.0.2.5:443 FP url=https://wt.example/path ver=0.0.1", "webtunnel 192.0.2.5:443 url=https://wt.example/path;ver=0.0.1"),
    ("obfs4 192.0.2.3:443 FP cert=CERT iat-mode=0", "obfs4 192.0.2.3:443 cert=CERT;iat-mode=0"),
    ("meek 192.0.2.4:80 FP url=https://meek.example/ front=cdn.example", "meek_lite 192.0.2.4:80 url=https://meek.example/;front=cdn.example"),
    ("snowflake 192.0.2.6:80 FP fingerprint=FP url=https://sf.example/", "snowflake 192.0.2.6:80 fingerprint="),
];

fn start(dir: &Path) -> (Child, Node) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_333-mod-arti"))
        .current_dir(dir)
        // Inside `unshare -r` the folders above the test's own (/, /tmp) belong
        // to an owner this namespace cannot name, which arti's permission check
        // refuses; on a real machine they belong to root and the check stays on.
        .env("ARTI_FS_DISABLE_PERMISSION_CHECKS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(std::fs::File::create(dir.join("module.log")).unwrap())
        .spawn()
        .unwrap();
    let link = n333_modkit::link::attach(child.stdout.take().unwrap(), child.stdin.take().unwrap());
    (child, link)
}

/// Every `fake-pt.log` under `dir`, joined.
fn pt_log(dir: &Path) -> String {
    let mut out = String::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().is_some_and(|n| n == "fake-pt.log") {
                out.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }
    out
}

/// States until the module names an onion address and the transport program
/// was asked for `asked`.
async fn until_onion_and(asked: &str, s: &mut Node, dir: &Path) -> Message {
    let t = Instant::now();
    let mut last = Message::new(STATE);
    loop {
        if last.get("onion").is_some() && pt_log(dir).contains(asked) {
            return last;
        }
        assert!(last.get("problem").is_none(), "the module gave up: {last:?}");
        assert!(t.elapsed() < Duration::from_secs(150), "no onion address and {asked:?} within 150 s: {last:?}, pt log {:?}", pt_log(dir));
        if let Ok(Some(m)) = tokio::time::timeout(Duration::from_secs(2), s.1.recv()).await {
            assert_eq!(m.kind, STATE);
            last = m;
        }
    }
}

/// One run of the module with one bridge, until the transport program is asked for it.
async fn one_bridge(pt: &Path, line: &str, asked: &str) {
    let dir = std::env::temp_dir().join(format!("n333-mod-arti-{}-{}", std::process::id(), asked.split(' ').next().unwrap_or("")));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (mut child, mut s) = start(&dir);
    let hello = s.1.recv().await.unwrap();
    assert_eq!((hello.kind, hello.get("module")), (HELLO, Some("arti")));
    let setup = Message::new(SETUP)
        .with("home", dir.to_str().unwrap())
        .with("forward", "3333 127.0.0.1:45679")
        .with("bridge", &line.replace("FP", FP))
        .with("lyrebird", pt.to_str().unwrap())
        .with("snowflake", pt.to_str().unwrap());
    s.0.send(setup.clone()).unwrap();
    let last = until_onion_and(asked, &mut s, &dir).await;
    eprintln!("{asked}: the transport program was asked for it");
    assert_eq!(last.get("ready"), Some("0"), "no network: never ready");
    let onion = last.get("onion").unwrap();
    assert!(onion.ends_with(".onion:3333") && onion.len() == 56 + ".onion:3333".len(), "{onion}");
    let socks: std::net::SocketAddr = last.get("socks").unwrap().parse().unwrap();
    assert!(std::net::TcpStream::connect(socks).is_ok(), "the module listens on its SOCKS port");
    s.0.send(Message::new(STOP).clone()).unwrap();
    let t = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(t.elapsed() < Duration::from_secs(10), "the module ends on Stop");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "current_thread")]
async fn arti_runs_offline_with_the_bridges_and_stops() {
    let pt = std::env::var_os("N333_FAKE_PT").map(PathBuf::from);
    let Some(pt) = pt.filter(|p| p.is_file()).filter(|_| isolated()) else {
        eprintln!("skipped: needs a network namespace with only loopback, and N333_FAKE_PT");
        return;
    };
    let _ = Command::new("ip").args(["link", "set", "lo", "up"]).status();
    // arti asks a transport only for the bridges it picks, so each type runs alone.
    for (line, asked) in BRIDGES {
        one_bridge(&pt, line, asked).await;
    }
}
