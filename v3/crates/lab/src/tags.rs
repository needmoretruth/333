//! The tags run (`n333-lab tags BIN DIR`): five nodes, `a` begins and `b` to
//! `e` join. With nobody tagged it checks that no tag byte is sent; then four
//! nodes set tags with `333-nano affiliation` and `message`, and the run times
//! how long until `a` and `e` show the distribution the tags make; then two
//! nodes change theirs and it times the change. It reports the bytes of Tag and
//! Tags frames (kinds 28 and 29) each node sent per epoch, and what that is per
//! node per month at the real epoch length.

use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use n333_wire::Kind;
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

/// Epoch length of the lab network, in seconds.
const EPOCH: u64 = 20;

/// The longest a step waits, in seconds.
const LIMIT: u64 = 300;

/// Epochs of the main network in a month, as plan 2.10 counts them.
const MONTH_EPOCHS: f64 = 129.7;

/// The epochs the traffic is averaged over once every tag is shown.
const MEASURED: u64 = 4;

/// What a node's API says of the tags: `(kind, code) -> count`, `kind` being
/// `affiliation`, `place` or `message` and `none` a code.
type Shown = BTreeMap<(String, String), u32>;

/// The run; `Err` only for a broken lab or a step that never happened.
///
/// # Errors
/// When the namespaces or the processes cannot be set up.
pub(crate) fn tags_run(bin: &str, dir: &Path) -> io::Result<()> {
    let mut run = Run::new(bin, dir)?;
    let result = scene(&mut run);
    run.stop();
    result
}

/// The answer of node `home`'s local API to `what`.
pub(crate) fn api(home: &Path, what: &str) -> Option<String> {
    let mut s = std::os::unix::net::UnixStream::connect(home.join("control.sock")).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    s.write_all(format!("{what}\n").as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}

/// The rankings node `i` shows, with the `tags` line's `counted` under
/// `("counted", "")`.
fn shown(run: &Run, i: usize) -> Shown {
    let answer = api(&run.home(i), "tags").unwrap_or_default();
    let mut out = Shown::new();
    for line in answer.lines() {
        let mut w = line.split_whitespace();
        let (Some(key), Some(code)) = (w.next(), w.next()) else { continue };
        let value = |k: &str| line.split_whitespace().find_map(|x| x.strip_prefix(k)?.strip_prefix('=')?.parse().ok());
        if key == "tags" {
            out.insert(("counted".into(), String::new()), value("counted").unwrap_or(0));
        } else if let Some(kind) = key.strip_prefix("tag-")
            && let Some(n) = value("count").filter(|n| *n > 0)
        {
            out.insert((kind.into(), code.into()), n);
        }
    }
    out
}

/// The rankings `tags` make over `counted` identities, the rest untagged.
fn expected(counted: u32, tags: &[(&str, &str, &str)]) -> Shown {
    let mut out = Shown::new();
    out.insert(("counted".into(), String::new()), counted);
    let mut add = |kind: &str, code: &str| *out.entry((kind.into(), code.into())).or_insert(0) += 1;
    for (affiliation, place, message) in tags {
        add("affiliation", if affiliation.is_empty() { "none" } else { affiliation });
        add("place", if place.is_empty() { "none" } else { place });
        add("message", if message.is_empty() { "none" } else { message });
    }
    let untagged = counted - u32::try_from(tags.len()).unwrap_or(0);
    for kind in ["affiliation", "place", "message"] {
        if untagged > 0 {
            *out.entry((kind.into(), "none".into())).or_insert(0) += untagged;
        }
    }
    out
}

/// Seconds until every one of `observers` shows `want`.
fn until_shown(run: &Run, observers: &[usize], want: &Shown) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(LIMIT) {
        if observers.iter().all(|&o| shown(run, o) == *want) {
            return Some(t.elapsed().as_secs_f64());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    for &o in observers {
        println!("TAGS {} shows {:?}", run.name(o), shown(run, o));
    }
    None
}

/// What a node sent in some epochs: bytes of Tag frames (pushed), of Tags
/// frames (answering pulls), of every frame, and the leaves its Leaves frames
/// answered.
#[derive(Clone, Copy, Default)]
struct Sent {
    pushed: f64,
    told: f64,
    all: f64,
    answers: f64,
}

/// Node `i`'s last `epochs` logged epochs, per epoch.
fn sent(run: &Run, i: usize, epochs: u64) -> Sent {
    let log = std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default();
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("wire sent:")).collect();
    let from = lines.len().saturating_sub(usize::try_from(epochs).unwrap_or(0));
    let mut out = Sent::default();
    for line in lines.get(from..).unwrap_or_default() {
        let mut words = line.split_whitespace();
        while let Some(w) = words.next() {
            if w == "answers" {
                out.answers += words.next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
                continue;
            }
            let Some((kind, rest)) = w.strip_prefix('k').and_then(|r| r.split_once('=')) else { continue };
            let (Ok(kind), Some(Ok(bytes))) = (kind.parse::<u16>(), rest.split_once('/').map(|(_, b)| b.parse::<f64>())) else { continue };
            out.all += bytes;
            if kind == Kind::Tag.number() {
                out.pushed += bytes;
            } else if kind == Kind::Tags.number() {
                out.told += bytes;
            }
        }
    }
    #[allow(clippy::cast_precision_loss, reason = "a few epochs")]
    let n = epochs.max(1) as f64;
    Sent { pushed: out.pushed / n, told: out.told / n, all: out.all / n, answers: out.answers / n }
}

/// Prints each node's sending per epoch over its last `epochs`, and returns
/// the sum over all nodes.
fn traffic(run: &Run, epochs: u64, what: &str) -> Sent {
    let mut sum = Sent::default();
    for i in 0..run.nodes.len() {
        let s = sent(run, i, epochs);
        println!("TAGS {what} {} per_epoch tag_pushed={:.0} tags_told={:.0} all={:.0} leaves_answered={:.1}", run.name(i), s.pushed, s.told, s.all, s.answers);
        (sum.pushed, sum.told, sum.all, sum.answers) = (sum.pushed + s.pushed, sum.told + s.told, sum.all + s.all, sum.answers + s.answers);
    }
    sum
}

/// What tags cost a node on the main network, from the lab's sending:
/// `tagged` of the `counted` identities said a tag, each pushed on `links`
/// connections. A watched identity's leaf comes about once an epoch in a
/// Leaves answer (plan 2.10's watching line), and its tag with it; the own tag
/// is pushed to 16 places, as the leaf.
fn monthly(sum: Sent, tagged: f64, counted: f64, links: f64) {
    let per_told = sum.told / (sum.answers * tagged / counted).max(1.0);
    let per_push = sum.pushed / (tagged * links).max(1.0);
    println!("TAGS measured: {per_told:.1} bytes of Tags per answered leaf of a tagged identity, {per_push:.1} bytes per pushed Tag frame");
    for (k, leaves_total) in [(300.0, 8.5), (3000.0, 36.3)] {
        let mb = (per_told * k + per_push * 16.0) * MONTH_EPOCHS / 1e6;
        println!(
            "TAGS K={k}: every watched identity tagged adds {mb:.2} MB per node per month to {leaves_total} MB (plan 2.10), {:.0}%",
            mb * 100.0 / leaves_total
        );
    }
}

/// The network: `a` begins, `b` to `e` join by `a`'s invitation.
fn network(run: &mut Run) -> io::Result<Vec<usize>> {
    netns::router(&run.dir)?;
    netns::names(&run.dir, &[])?;
    let hosts = [("a", 11), ("b", 12), ("c", 13), ("d", 14), ("e", 15)];
    for (name, last) in hosts {
        open_host(name, last)?;
    }
    let file = run.dir.join("333.txt");
    std::fs::write(&file, b"333")?;
    let epoch = EPOCH.to_string();
    let base = ["--epoch-seconds", &epoch, NO_DEFAULTS, "--no-nearby"];
    let a = run.node("a", &[&base[..], &["--listen", &format!("{LAN}.11:3333"), "begin", &file.to_string_lossy()]].concat())?;
    let invite = crate::invite::invitation(run, a, false)?;
    let mut all = vec![a];
    for (name, last) in hosts.into_iter().skip(1) {
        all.push(run.node(name, &[&base[..], &["--listen", &format!("{LAN}.{last}:3333"), "join", &invite]].concat())?);
    }
    Ok(all)
}

/// Node `i` sets `what` (`affiliation` or `message`) to `text`, as a user types it.
fn set(run: &Run, i: usize, what: &str, text: &str) -> io::Result<()> {
    run.nano(None, &run.home(i), &[what, text]).map(|_| ())
}

fn took(t: Option<f64>) -> String {
    t.map_or_else(|| format!("not within {LIMIT} s"), |s| format!("{s:.1} s"))
}

fn scene(run: &mut Run) -> io::Result<()> {
    let all = network(run)?;
    let observers = [all.first().copied().unwrap_or(0), all.last().copied().unwrap_or(0)];
    let none = expected(5, &[]);
    println!("TAGS all five counted, none tagged, at a and e after {}", took(until_shown(run, &observers, &none)));
    pause(EPOCH * 2);
    let untagged = traffic(run, 2, "untagged");
    println!("TAGS untagged network: {:.0} tag bytes per epoch in all (0 expected)", untagged.pushed + untagged.told);

    // As users type them, in either language.
    let (b, c, d, e) = (1, 2, 3, 4);
    for (i, what, text) in [(b, "affiliation", "China3"), (b, "message", "자유"), (c, "affiliation", "중국 3"), (c, "message", "Truth")] {
        set(run, i, what, text)?;
    }
    for (i, what, text) in [(d, "affiliation", "Earth"), (d, "message", "투쟁하다"), (e, "affiliation", "7")] {
        set(run, i, what, text)?;
    }
    let first = [("CN-3", "CN", "FREEDOM"), ("CN-3", "CN", "TRUTH"), ("EARTH", "EARTH", "STRUGGLE"), ("7", "", "")];
    let started = Instant::now();
    let want = expected(5, &first);
    println!("TAGS set: a and e show the distribution after {}", took(until_shown(run, &observers, &want)));
    println!("TAGS ... {:.1} s after the first was typed", started.elapsed().as_secs_f64());
    pause(EPOCH * MEASURED);
    // Four of five tagged, each pushed to the four others.
    monthly(traffic(run, MEASURED, "tagged"), 4.0, 5.0, 4.0);
    for i in observers {
        run.nano(None, &run.home(i), &["status"])?;
    }

    // c says another word and d clears its affiliation.
    set(run, c, "message", "A")?;
    set(run, d, "affiliation", "none")?;
    let changed = [("CN-3", "CN", "FREEDOM"), ("CN-3", "CN", "A"), ("", "", "STRUGGLE"), ("7", "", "")];
    let want = expected(5, &changed);
    println!("TAGS changed: a and e show the change after {}", took(until_shown(run, &observers, &want)));
    run.nano(None, &run.home(all.first().copied().unwrap_or(0)), &["status"])?;
    Ok(())
}
