//! Programs that try what they were not allowed, run as the window runs them.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, reason = "a test")]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("333-plugin-run-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("home/identities")).unwrap();
    std::fs::write(d.join("home/identities/0"), "SECRET-SEED").unwrap();
    std::fs::write(d.join("home/way"), "333-way 1\n1 direct\n").unwrap();
    d
}

/// What became of a program: its lines, its last words, and how long it took.
struct Ran {
    lines: Vec<serde_json::Value>,
    last: String,
    took: Duration,
}

fn run(d: &Path, file: &str, text: &str, allow: &[&str], hear: &[&str], lines: usize) -> Ran {
    std::fs::write(d.join(file), text).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_333-plugin"));
    c.arg("run").arg("--home").arg(d.join("home")).arg("--dir").arg(d).arg("--data").arg(d.join("data")).args(["--file", file, "--folder", "1"]);
    for a in allow {
        c.args(["--allow", a]);
    }
    let from = Instant::now();
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut to = child.stdin.take().unwrap();
    for h in hear {
        let _ = to.write_all(format!("{h}\n").as_bytes());
    }
    let out = BufReader::new(child.stdout.take().unwrap()).lines().take(lines).map(|l| serde_json::from_str(&l.unwrap()).unwrap()).collect();
    drop(to);
    let mut last = String::new();
    child.stderr.take().unwrap().read_to_string(&mut last).unwrap();
    let _ = child.wait();
    Ran { lines: out, last, took: from.elapsed() }
}

const START: &str = r#"{"event":"start","facts":{"believers":"3000"}}"#;

fn texts(r: &Ran) -> String {
    r.lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_script_hears_shows_and_keeps() {
    let d = dir("script");
    let s = r#"
        const NAME = "seen";
        fn hear(e) {
            if e.event == "start" {
                this.n = 0;
                say(#{ "do": "read", name: "n.txt" });
                say(#{ "do": "show", parts: [#{ part: "text", text: "There are " + e.facts.believers }] });
            }
            if e.event == "file" { this.n = if e.text == () { 0 } else { parse_int(e.text) }; }
            if e.event == "press" {
                this.n += 1;
                say(#{ "do": "write", name: "n.txt", text: this.n.to_string() });
                say(#{ "do": "show", parts: [#{ part: "value", label: global::NAME, value: this.n.to_string() }] });
            }
        }"#;
    let press = r#"{"event":"press","id":"go"}"#;
    let r = run(&d, "a.rhai", s, &[], &[START, press, press], 3);
    assert!(texts(&r).contains("There are 3000"), "{}{}", texts(&r), r.last);
    assert_eq!(std::fs::read_to_string(d.join("data/n.txt")).unwrap(), "2");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_program_that_never_ends_is_ended() {
    let d = dir("loop");
    let r = run(&d, "a.rhai", "fn hear(e) { loop { } }", &[], &[START], 1);
    assert!(r.lines.is_empty() && r.last.contains("more work") && r.took < Duration::from_secs(9), "{} {:?}", r.last, r.took);
    let wat = r#"(module (memory (export "memory") 1) (func (export "alloc") (param i32) (result i32) i32.const 0)
        (func (export "hear") (param i32 i32) (loop br 0)))"#;
    let r = run(&d, "a.wat", wat, &[], &[START], 1);
    assert!((r.last.contains("more work") || r.last.contains("more than 5 s")) && r.took < Duration::from_secs(9), "{} {:?}", r.last, r.took);
    // Into itself, for ever.
    let r = run(&d, "b.rhai", "fn f(x) { f(x + 1) } fn hear(e) { f(0) }", &[], &[START], 1);
    assert!(r.last.to_lowercase().contains("stack") || r.last.contains("call"), "{}", r.last);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_program_that_eats_memory_is_ended() {
    let d = dir("memory");
    let wat = r#"(module (memory (export "memory") 1) (func (export "alloc") (param i32) (result i32) i32.const 0)
        (import "333" "say" (func $say (param i32 i32)))
        (func (export "hear") (param i32 i32) (if (i32.eq (memory.grow (i32.const 2000)) (i32.const -1)) (then unreachable))))"#;
    let wat = wat.replacen(r#"(memory (export "memory") 1)"#, "", 1).replacen(
        r#"(func (export "alloc")"#,
        r#"(memory (export "memory") 1) (func (export "alloc")"#,
        1,
    );
    // The import comes first in the text of a module.
    let wat = wat.replacen(r#"(import "333" "say" (func $say (param i32 i32)))"#, "", 1).replacen(
        "(module",
        r#"(module (import "333" "say" (func $say (param i32 i32)))"#,
        1,
    );
    let r = run(&d, "a.wat", &wat, &[], &[START], 1);
    assert!(r.last.contains("unreachable"), "125 MB of the 64 it may have: {}", r.last);
    let s = r#"fn hear(e) { let a = []; let t = "x"; while t.len < 4000000 { t += t; } loop { a.push(t + a.len); } }"#;
    let r = run(&d, "a.rhai", s, &[], &[START], 1);
    assert!(!r.last.is_empty() && r.took < Duration::from_secs(9), "{} {:?}", r.last, r.took);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_program_reaches_no_file_but_its_own() {
    let d = dir("files");
    let s = r#"fn hear(e) {
        if e.event == "start" {
            for n in ["../home/identities/0", "/etc/passwd", "..", "a/b", ".x"] { say(#{ "do": "read", name: n }); say(#{ "do": "write", name: n, text: "x" }); }
            let big = "x"; while big.len < 2000000 { big += big; }
            say(#{ "do": "write", name: "big", text: big });
            say(#{ "do": "set", name: "connection", value: "direct" });
            say(#{ "do": "notice", title: "hi" });
        } else { say(#{ "do": "log", text: to_json(e) }); }
    }"#;
    let r = run(&d, "a.rhai", s, &[], &[START], 13);
    let all = texts(&r);
    assert!(!all.contains("SECRET") && !all.contains("root:") && !all.contains(r#""do":"set""#) && !all.contains(r#""do":"notice""#), "{all}");
    assert_eq!(all.matches("not a plain file name").count(), 5, "{all}");
    assert!(all.contains("at most 1 MB") && all.contains("`settings` is not in its `allow`"), "{all}");
    assert_eq!(std::fs::read_to_string(d.join("home/identities/0")).unwrap(), "SECRET-SEED");
    assert!(!d.join("data").exists() || std::fs::read_dir(d.join("data")).unwrap().next().is_none());
    // No function of the language or of WebAssembly opens one either.
    for (file, text) in [
        ("b.rhai", r#"import "/etc/passwd" as p; fn hear(e) { }"#.to_string()),
        ("c.rhai", r#"fn hear(e) { eval("1") }"#.to_string()),
        (
            "d.wat",
            r#"(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32))) (memory (export "memory") 1)
            (func (export "alloc") (param i32) (result i32) i32.const 0) (func (export "hear") (param i32 i32)))"#
                .to_string(),
        ),
    ] {
        let r = run(&d, file, &text, &[], &[START], 1);
        assert!(r.lines.is_empty() && !r.last.is_empty(), "{file}: {}", r.last);
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// Something on this computer that a program was not allowed is never reached, and
/// with Tor chosen and not there nothing far is asked at all.
#[test]
fn a_program_reaches_only_the_addresses_it_was_allowed() {
    let d = dir("net");
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut b = [0u8; 2048];
            let n = s.read(&mut b).unwrap();
            let head = String::from_utf8_lossy(b.get(..n).unwrap_or_default()).into_owned();
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
            seen.push(head.lines().next().unwrap_or_default().to_string());
            if head.contains("/end") {
                return seen;
            }
        }
        seen
    });
    let s = |url: &str| {
        format!(
            r#"fn hear(e) {{ if e.event == "start" {{ say(#{{ "do": "fetch", id: "a", url: "{url}" }}); }} else {{ say(#{{ "do": "log", text: to_json(e) }}); }} }}"#
        )
    };
    let here = format!("127.0.0.1:{port}");
    let near = format!("near:{here}");
    for (url, allow) in [
        (format!("http://{here}/no"), vec!["internet:*"]),
        (format!("https://{here}/no"), vec!["internet:*"]),
        (format!("http://localhost:{port}/no"), vec![near.as_str()]),
        ("https://example.org/".to_string(), vec!["internet:example.com"]),
        ("http://example.org/".to_string(), vec!["internet:example.org"]),
        ("file:///etc/passwd".to_string(), vec!["internet:*"]),
    ] {
        let r = run(&d, "a.rhai", &s(&url), &allow, &[START], 1);
        assert!(texts(&r).contains("allow") || texts(&r).contains("not an https"), "{url}: {}{}", texts(&r), r.last);
    }
    let r = run(&d, "a.rhai", &s(&format!("http://{here}/end")), &[near.as_str()], &[START], 1);
    assert!(texts(&r).contains("hello"), "{}{}", texts(&r), r.last);
    assert_eq!(server.join().unwrap(), ["GET /end HTTP/1.1"], "only the one that was allowed arrived");
    std::fs::write(d.join("home/way"), "333-way 1\n1 tor arti\n").unwrap();
    let r = run(&d, "a.rhai", &s("https://example.org/"), &["internet:example.org"], &[START], 1);
    assert!(texts(&r).contains("waiting") || texts(&r).contains("way"), "{}", texts(&r));
    let _ = std::fs::remove_dir_all(&d);
}
