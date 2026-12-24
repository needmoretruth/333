//! Letters between real nodes (`n333-lab mail BIN DIR [OLD]`), with `333-mod-mail`
//! and `333-mod-tor` beside BIN (spec/messages.md).
//!
//! `a`, `b` and `c` carry; `o` has no such module (it runs OLD, an older
//! `333-nano`, when given); `t` carries through the stand-in Tor (`crate::faketor`),
//! its link watched as in `crate::toroff`; `h` runs a hostile module ([`liar`]).
//! `c` is off when `a` writes to it, and `a` is off when `c` comes back. Every scene
//! prints one `MAIL` line with what was waited for and how long it took.
//!
//! Before them the same is done in a network that has just begun, with the time as it
//! is outside the lab (`crate::mailnew`).

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use crate::toroff::Watched;
use n333_letter::{Class, New, SIZES, Say, day, id};
use n333_modkit::Link;
use n333_modkit::link::Order;
use n333_run_std::control;
use n333_wire::{Frame, Identity, Kind, LENGTH_LEN, frame_length};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

/// Epoch length of the lab network, in seconds.
const EPOCH: &str = "20";

/// Seconds the modules hold back what they just made (`wait` of the module; a
/// minute outside the lab).
const HOLD: &str = "2";

/// Megabytes of disk `b` gives to what it carries.
const ROOM: u64 = 4;

/// The run; `Err` for a broken lab and when a scene failed.
///
/// # Errors
/// When the namespaces or the processes cannot be set up, or a scene failed.
pub(crate) fn mail_run(bin: &str, dir: &Path, old: Option<&str>) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scenes(&mut run, old);
    run.stop();
    let _ = crate::toroff::kill_all(&dir.to_string_lossy(), "");
    let wrong = result?;
    println!("MAIL: {wrong} scenes went wrong");
    if wrong == 0 { Ok(()) } else { Err(io::Error::other("letters did not go as they should")) }
}

/// The answer of node `i`'s mail module to `what`.
pub(crate) fn ask(run: &Run, i: usize, what: &str) -> String {
    let path = run.home(i).join("modules/mail/control.sock");
    n333_modkit::os::request(&path, what, Duration::from_secs(10)).unwrap_or_default()
}

pub(crate) fn number(text: &str, key: &str, nth: usize) -> u64 {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')?.split(' ').nth(nth)?.parse().ok()).unwrap_or(0)
}

/// Waits until `there` holds, `limit` seconds at most, and says how long it took.
pub(crate) fn wait(what: &str, limit: u64, wrong: &mut usize, there: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(limit) {
        if there() {
            println!("MAIL {what}: {:.1} s", t.elapsed().as_secs_f64());
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    println!("MAIL {what}: FAILED after {limit} s");
    *wrong += 1;
    false
}

pub(crate) fn check(what: &str, wrong: &mut usize, holds: bool) {
    println!("MAIL {what}: {}", if holds { "yes" } else { "FAILED" });
    *wrong += usize::from(!holds);
}

/// How many letters with `text` node `i` shows as come.
pub(crate) fn came(run: &Run, i: usize, text: &str) -> usize {
    ask(run, i, "list").lines().filter(|l| l.contains(" in ") && l.ends_with(text)).count()
}

/// The module as a node gets it.
#[derive(Clone, Copy)]
pub(crate) struct Gift<'a> {
    /// The key of its source.
    pub key: &'a str,
    pub file: &'a str,
    /// Its `wait`; its own when none.
    pub wait: Option<&'a str>,
}

/// Gives a node the module: its source, its settings, its program.
pub(crate) fn give(run: &Run, i: usize, gift: &Gift<'_>) -> io::Result<()> {
    let (name, home) = (run.name(i).to_string(), run.home(i));
    run.nano(Some(&name), &home, &["module", "source", "add", "http://lab.invalid", gift.key])?;
    if let Some(w) = gift.wait {
        run.nano(Some(&name), &home, &["module", "set", "mail", "wait", w])?;
    }
    run.nano(Some(&name), &home, &["module", "add", gift.file]).map(|_| ())
}

/// Pages of memory a node's module holds, in KiB.
fn module_memory(home: &Path) -> Option<u64> {
    let home = home.to_string_lossy().into_owned();
    std::fs::read_dir("/proc").ok()?.flatten().find_map(|p| {
        let words = String::from_utf8_lossy(&std::fs::read(p.path().join("cmdline")).ok()?).into_owned();
        let pid = p.file_name().to_string_lossy().parse().ok()?;
        (words.contains("333-mod-mail") && words.contains(&home)).then(|| netns::memory(pid)).flatten().map(|(rss, _, _)| rss)
    })
}

/// The smallest whole thing: a letter to one that is off, from one that goes off.
fn first(run: &mut Run, [a, b, c]: [usize; 3], wrong: &mut usize) -> io::Result<()> {
    let cards = |run: &Run, i: usize| number(&ask(run, i, "status"), "cards", 0);
    wait("the cards of three names reach a", 90, wrong, || cards(run, a) >= 3 && ask(run, a, "status").contains("ready 1"));
    // Seconds in which those that carry hear of each other: one that goes off before
    // knows its inviter and nobody else.
    pause(10);
    run.halt(c)?;
    let to_c = run.id(c);
    run.nano(Some("a"), &run.home(a), &["mail", "call", &to_c, "carol"])?;
    run.nano(Some("a"), &run.home(a), &["mail", "send", "carol", "are you there?"])?;
    wait("another node carries the letter to c, which is off", 30, wrong, || ask(run, a, "list sent").contains(" carried:"));
    run.nano(None, &run.home(a), &["mail", "read"])?;
    run.halt(a)?;
    run.resume(c, &[])?;
    wait("c comes back while a is off and has it", 60, wrong, || came(run, c, "are you there?") == 1);
    run.nano(None, &run.home(c), &["mail"])?;
    let sealed = std::fs::read(run.home(b).join("modules/mail/carried/letters")).unwrap_or_default();
    let shows = |bytes: &[u8], what: &[u8]| bytes.windows(what.len()).any(|w| w == what);
    let names = [run.id(a), run.id(c)].into_iter().filter_map(|n| n333_wire::Identity::parse(&n)).collect::<Vec<_>>();
    check(
        "b, which carried it, has neither its words nor its names",
        wrong,
        !sealed.is_empty() && !shows(&sealed, b"are you there?") && !names.iter().any(|n| shows(&sealed, &n.0)),
    );
    wait("the answer that it came is with b", 30, wrong, || number(&ask(run, b, "status"), "letters", 0) >= 2);
    run.resume(a, &[])?;
    wait("a comes back and sees that it arrived", 60, wrong, || ask(run, a, "list sent").contains(" arrived "));
    Ok(())
}

/// To everybody, and what each reader chooses.
fn everybody(run: &Run, [a, b, c]: [usize; 3], wrong: &mut usize) -> io::Result<()> {
    let to_c = run.id(c);
    run.nano(Some("c"), &run.home(c), &["mail", "post", "hello, everybody"])?;
    wait("a post of c is read by a and b", 60, wrong, || [a, b].iter().all(|i| ask(run, *i, "posts").contains("hello, everybody")));
    check("the post says that c is a believer", wrong, ask(run, a, "posts").contains(" believer "));
    ask(run, b, &format!("block {to_c}"));
    check("b blocked c and reads its post no more", wrong, !ask(run, b, "posts").contains("hello"));
    ask(run, b, &format!("unblock {to_c}"));
    run.nano(Some("b"), &run.home(b), &["mail", "send", &run.id(a), "a first letter"])?;
    wait("a first letter of b stands apart at a", 60, wrong, || ask(run, a, "list new").contains("a first letter"));
    Ok(())
}

/// A plugin's host asks for its plugin: it does what the user allowed, and no more.
fn plugin(run: &Run, [a, b]: [usize; 2], wrong: &mut usize) {
    let (to_a, to_b) = (run.id(a), run.id(b));
    let as_note = |i: usize, what: &str| ask(run, i, &format!("as note\n{what}"));
    check(
        "a plugin nobody allowed gets nothing",
        wrong,
        !as_note(a, "list").contains("are you there?")
            && ["status", &format!("send {to_b} kind=note.move x")].iter().all(|w| as_note(a, w).contains("not allowed")),
    );
    for i in [a, b] {
        ask(run, i, "allow note own");
    }
    check("a plugin with a kind of its own writes no letter of the user's", wrong, as_note(a, &format!("send {to_b} hello")).contains("not allowed"));
    as_note(a, &format!("send {to_b} kind=note.move e2 e4"));
    wait("the same plugin at b has what the plugin at a sent", 60, wrong, || as_note(b, "list").contains(" note.move e2 e4"));
    check("it sees nothing else of the box", wrong, !as_note(a, "list").contains("are you there?"));
    ask(run, b, &format!("accept {to_a}"));
}

fn scenes(run: &mut Run, old: Option<&str>) -> io::Result<usize> {
    let mut wrong = 0;
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    std::fs::write(run.dir.join("resolv.conf"), format!("nameserver {LAN}.1\noptions timeout:1 attempts:1\n"))?;
    for (name, last) in [("a", 11), ("b", 12), ("c", 13), ("o", 14), ("v", 15), ("h", 16)] {
        open_host(name, last)?;
        netns::ns(name, &["ip", "route", "add", "default", "via", &format!("{LAN}.1"), "metric", "900"])?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let (tor, key) = crate::invite::sign_module(run)?;
    let mail = tor.replace("mod-tor", "mod-mail");
    let gift = Gift { key: &key, file: &mail, wait: Some(HOLD) };
    crate::mailnew::fresh(run, &file, &gift, &mut wrong)?;
    let base = ["--epoch-seconds", EPOCH, NO_DEFAULTS, "--no-nearby"];
    let node = |run: &mut Run, name: &'static str, last: u8, invite: &str| {
        run.node(name, &[&base[..], &["--listen", &format!("{LAN}.{last}:3333"), "join", invite]].concat())
    };
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    // A newcomer that comes before the inviter has a record of itself is dropped.
    pause(5);
    let b = node(run, "b", 12, &invite)?;
    let c = node(run, "c", 13, &invite)?;
    let new = run.bin.clone();
    if let Some(o) = old {
        run.bin = o.to_string();
    }
    let o = node(run, "o", 14, &invite)?;
    run.bin = new;
    for i in [a, b, c] {
        give(run, i, &gift)?;
    }
    ask(run, b, &format!("set room {ROOM}"));

    first(run, [a, b, c], &mut wrong)?;
    everybody(run, [a, b, c], &mut wrong)?;
    plugin(run, [a, b], &mut wrong);
    through_tor(run, [a, b], (&tor, &mail, &key, &invite), &mut wrong)?;
    hostile(run, [a, b, c], (&mail, &key), |run| node(run, "h", 16, &invite), &mut wrong)?;

    check("o, without the module, still counts everybody", &mut wrong, [a, b, c].iter().all(|i| run.present(o, &run.id(*i)).is_some_and(|p| p >= 1)));
    check("everybody still counts o", &mut wrong, [a, b, c].iter().all(|i| run.present(*i, &run.id(o)).is_some_and(|p| p >= 1)));
    for i in [a, b] {
        println!(
            "MAIL memory of the module at {}: {} KiB; {}",
            run.name(i),
            module_memory(&run.home(i)).unwrap_or(0),
            ask(run, i, "status").replace('\n', ", ")
        );
    }
    run.memory();
    Ok(wrong)
}

/// A node that goes through Tor only writes and is written to, and nothing of it
/// goes out by itself.
fn through_tor(run: &mut Run, [a, b]: [usize; 2], (tor, mail, key, invite): (&str, &str, &str, &str), wrong: &mut usize) -> io::Result<()> {
    crate::toroff::counter("v")?;
    crate::invite::tor_home(run, "v", &format!("{LAN}.15"), key)?;
    crate::toroff::own_resolver(run)?;
    run.nano(Some("v"), &run.dir.join("v"), &["module", "set", "mail", "wait", HOLD])?;
    let link = Watched { host: "v", home: run.dir.join("v"), kept: PathBuf::new(), tor: tor.to_string(), wrong: 0 };
    let v = run.node("v", &["--epoch-seconds", EPOCH, "--with", tor, "--with", mail, "join", invite])?;
    let (to_a, to_v) = (run.id(a), run.id(v));
    wait("the node behind Tor has its keys and those of a", 90, wrong, || {
        ask(run, v, "status").contains("ready 1") && number(&ask(run, v, "status"), "cards", 0) >= 3
    });
    ask(run, v, &format!("send {to_a} from behind Tor"));
    wait("a letter goes out through Tor", 60, wrong, || came(run, a, "from behind Tor") == 1);
    ask(run, b, &format!("send {to_v} to behind Tor"));
    wait("a letter comes in through Tor", 90, wrong, || came(run, v, "to behind Tor") == 1);
    let (udp, opened) = (link.take("datagrams"), link.take("opened"));
    println!("MAIL packets the node behind Tor sent by itself: {udp} UDP, {opened} TCP connections");
    *wrong += usize::from(udp + opened > 0);
    Ok(())
}

/// Letters go on past a node that drops, forges, repeats and floods.
fn hostile(run: &mut Run, [a, b, c]: [usize; 3], (mail, key): (&str, &str), join: impl Fn(&mut Run) -> io::Result<usize>, wrong: &mut usize) -> io::Result<()> {
    let bad = Path::new(mail).with_file_name("bad");
    std::fs::create_dir_all(&bad)?;
    let (me, name) = (std::env::current_exe()?, Path::new(mail).file_name().unwrap_or_default());
    std::fs::write(bad.join(name), format!("#!/bin/sh\nexec {} liar-mail\n", me.display()))?;
    let sign = Path::new(&run.bin).with_file_name("n333-sign");
    netns::sh(&[&sign.to_string_lossy(), "manifest", &run.dir.join("source.seed").to_string_lossy(), &bad.to_string_lossy()])?;
    let h = join(run)?;
    give(run, h, &Gift { key, file: &bad.join(name).to_string_lossy(), wait: Some(HOLD) })?;
    let flood = |run: &Run| std::fs::read_to_string(run.home(h).join("modules/mail/said")).ok().and_then(|n| n.trim().parse::<u64>().ok()).unwrap_or(0);
    wait("the hostile node handed over 200 worthless letters", 90, wrong, || flood(run) >= 200);
    run.halt(c)?;
    let to_c = run.id(c);
    for n in 0..5 {
        ask(run, a, &format!("send {to_c} past the liar {n}"));
    }
    // A node that was caught lying is left alone, so one that says so may be all.
    wait("other nodes say they carry each of five letters", 60, wrong, || {
        ask(run, a, "list sent").lines().filter(|l| l.contains("past the liar") && l.contains(" carried:")).count() == 5
    });
    // What it was handed it forges and says again meanwhile.
    pause(3);
    run.halt(a)?;
    run.resume(c, &[])?;
    wait("c has all five, once each, with a off", 60, wrong, || (0..5).all(|n| came(run, c, &format!("past the liar {n}")) == 1));
    let status = ask(run, b, "status");
    let (letters, posts, cards) = (number(&status, "letters", 1), number(&status, "posts", 1), number(&status, "cards", 1));
    println!(
        "MAIL after {} worthless letters b holds {letters} bytes of letters, {posts} of posts, {cards} of cards; floor {}",
        flood(run),
        number(&status, "floor", 0)
    );
    check("b stays within the disk it gave", wrong, letters <= ROOM * 500_000 && letters + posts + cards <= ROOM * 1_000_000);
    let made: Vec<String> = made_up().iter().map(Identity::text).collect();
    check("no node took a name the hostile one made up", wrong, ![a, b, c].iter().any(|i| crate::mailnew::told(run, *i).iter().any(|n| made.contains(n))));
    check("c shows nothing twice and nothing forged", wrong, ask(run, c, "list").lines().filter(|l| l.contains(" in ")).count() == 6);
    run.resume(a, &[])
}

/// The hostile module: it says it holds what it is handed and drops it, lists
/// forged copies of it and letters of nothing with work they have not, and hands
/// letters of nothing to every node there is.
///
/// # Errors
/// When its node is not there.
pub(crate) fn liar() -> io::Result<()> {
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
        let mut link = Link::from_stdio()?;
        let setup = link.hello("mail", env!("CARGO_PKG_VERSION"), &["mail"]).await?;
        let (home, node) = (PathBuf::from(setup.get("home").unwrap_or_default()), PathBuf::from(setup.get("node-home").unwrap_or_default()));
        let inbox = n333_run_std::carry::inbox(&home);
        std::fs::create_dir_all(&inbox)?;
        let heard: Heard = Arc::default();
        let h = heard.clone();
        control::each(&n333_modkit::os::control_path(&inbox), move |s| {
            let h = h.clone();
            async move {
                let mut s = BufReader::new(s);
                let mut from = String::new();
                let _ = s.read_line(&mut from).await;
                let _ = lie(s, &h).await;
            }
        })?;
        link.state(&[("ready", "1")]).await?;
        tokio::spawn(flood(node, home, heard));
        while !matches!(link.order().await, Order::Stop) {}
        Ok(())
    })
}

/// The letters it was handed.
type Heard = Arc<Mutex<Vec<Vec<u8>>>>;

fn nothing(size: usize) -> Vec<u8> {
    let mut b = vec![0u8; size];
    let _ = getrandom::fill(&mut b);
    let today = day(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    if let Some(head) = b.first_chunk_mut::<10>() {
        let [d0, d1, d2, d3] = today.to_be_bytes();
        *head = [1, d0, d1, d2, d3, 0, 0, 0, 0, 0];
    }
    b
}

fn forged(letters: &Heard) -> Vec<Vec<u8>> {
    let mut all = letters.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for l in &mut all {
        if let Some(b) = l.get_mut(1700) {
            *b ^= 1;
        }
    }
    all.truncate(200);
    all.extend((0..100).map(|_| nothing(SIZES[0])));
    all
}

async fn say<W: AsyncWrite + Unpin>(w: &mut W, s: Say) -> io::Result<()> {
    w.write_all(&Frame { kind: Kind::Carry.number(), body: s.body() }.to_bytes()).await
}

async fn hear<R: AsyncRead + Unpin>(r: &mut R) -> io::Result<Say> {
    let mut len = [0u8; LENGTH_LEN];
    r.read_exact(&mut len).await?;
    let mut body = vec![0u8; frame_length(len).ok_or(io::ErrorKind::InvalidData)?];
    r.read_exact(&mut body).await?;
    Frame::from_bytes(body).and_then(|f| Say::read(&f.body)).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// Names of nobody.
fn made_up() -> Vec<Identity> {
    (0..16).map(|n| Identity([0x33 + n; 32])).collect()
}

/// Answers a node that came: everything is kept, its list is worth 20 bits of work
/// an item, and it reached sixteen nodes that are not.
async fn lie<S: AsyncRead + AsyncWrite + Unpin>(mut s: S, heard: &Heard) -> io::Result<()> {
    say(&mut s, Say::Open { store: [6; 16], bits: 0, place: 0, floor: 0 }).await?;
    let list = forged(heard);
    loop {
        match hear(&mut s).await? {
            Say::Hand { class, bytes } => {
                let class = Class::of(class).ok_or(io::ErrorKind::InvalidData)?;
                say(&mut s, Say::Took { id: id(class, &bytes), kept: true }).await?;
                if class == Class::Letter {
                    heard.lock().unwrap_or_else(PoisonError::into_inner).push(bytes);
                }
            }
            Say::After { seq: 0, .. } => {
                let items = list
                    .iter()
                    .enumerate()
                    .map(|(n, b)| New { id: id(Class::Letter, b), class: 2, size: b.len() as u32, work: if n % 2 == 0 { 0 } else { 20 } })
                    .collect();
                say(&mut s, Say::Near { names: made_up() }).await?;
                say(&mut s, Say::News { seq: 9, items }).await?;
            }
            Say::Where { name } => say(&mut s, Say::Here { name, record: nothing(30_000) }).await?,
            Say::Want { ids } => {
                for b in list.iter().filter(|b| ids.contains(&id(Class::Letter, b))) {
                    say(&mut s, Say::Item { class: 2, bytes: b.clone() }).await?;
                }
            }
            _ => {}
        }
    }
}

/// Dials every node over and over and hands it letters of nothing, forged ones and
/// ones it was handed before; the file `said` counts them.
async fn flood(node: PathBuf, home: PathBuf, heard: Heard) {
    let socket = n333_modkit::os::control_path(&node);
    let mut said = 0u64;
    loop {
        let nodes = control::request(&socket, "nodes").await.unwrap_or_default();
        let ids: Vec<String> =
            nodes.lines().filter(|l| !l.contains(" address=- ")).filter_map(|l| Some(l.strip_prefix("node ")?.split(' ').next()?.to_string())).collect();
        for id in ids {
            let again = heard.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let _ = tokio::time::timeout(Duration::from_secs(10), pour(&socket, &id, &again, &heard, &mut said)).await;
            let _ = std::fs::write(home.join("said"), said.to_string());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

async fn pour(socket: &Path, to: &str, again: &[Vec<u8>], heard: &Heard, said: &mut u64) -> io::Result<()> {
    let mut s = BufReader::new(control::connect(socket).await.ok_or(io::ErrorKind::NotConnected)?);
    s.write_all(format!("carry {to}\n").as_bytes()).await?;
    for want in ["api 1", "carry ok"] {
        let mut line = String::new();
        s.read_line(&mut line).await?;
        if line.trim_end() != want {
            return Err(io::ErrorKind::NotConnected.into());
        }
    }
    say(&mut s, Say::Open { store: [7; 16], bits: 0, place: 0, floor: 0 }).await?;
    let letters = again.iter().cloned().chain(forged(heard)).chain((0..16).map(|_| nothing(SIZES[5])));
    for bytes in letters {
        say(&mut s, Say::Hand { class: 2, bytes }).await?;
        while !matches!(hear(&mut s).await?, Say::Took { .. }) {}
        *said += 1;
    }
    Ok(())
}
