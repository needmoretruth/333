//! `333-nano mail`: the module as a command, whose words are for people
//! (spec/messages.md 10.1). It asks the running module.

use crate::api::{ago, hides};
use n333_run_std::control::request;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: 333-nano mail                      new letters, and what this node carries
       333-nano mail send NAME TEXT       write to a name (- reads the text from standard input)
       333-nano mail send NAME --file PATH
       333-nano mail read [NAME]          your letters, oldest first
       333-nano mail post TEXT            write to everybody
       333-nano mail posts                what was written to everybody
       333-nano mail call NAME WORD       use WORD for that name from now on
       333-nano mail names                the names you decided about
       333-nano mail accept|block|unblock NAME
       333-nano mail save N PATH          write letter N, or the file in it, to PATH
       333-nano mail delete N
       333-nano mail set show all|believers       whose letters you see
       333-nano mail set receipts on|off          tell writers that their letters came
       333-nano mail set work N                   the least work asked of strangers: 0 to 20, each step doubles it (11, about a second, is usual)
       333-nano mail set room|traffic MB          disk for what you carry; megabytes a day
       333-nano mail export|import FILE           carry letters on a stick";

/// Said once a letter is on its way.
const SENT: &str = "sent. `333-nano mail read` shows where it is: once another node carries it, you can turn this computer off.\n";

/// What a running module is not there for.
const OFF: &str = "messages are not on: 333-nano module add mail, then 333-nano start\nif they are, the node is still starting: try again in a moment";

async fn ask(socket: &Path, what: &str) -> Result<String, String> {
    let said = request(socket, what).await.ok_or(OFF)?;
    said.strip_prefix("error ").map_or(Ok(said.clone()), |e| Err(e.trim_end().to_string()))
}

fn value<'a>(text: &'a str, key: &str) -> &'a str {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).unwrap_or("0")
}

/// Bytes, as people say them.
fn size(bytes: &str) -> String {
    match bytes.parse::<u64>().unwrap_or(0) {
        b @ 0..1_000_000 => format!("{} KB", b.div_ceil(1000)),
        b @ 1_000_000..1_000_000_000 => format!("{} MB", b / 1_000_000),
        b => format!("{}.{} GB", b / 1_000_000_000, b / 100_000_000 % 10),
    }
}

fn plural(n: &str, one: &str) -> String {
    if n == "1" { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// The text of a line, with its new lines back and indented.
fn text(line: &str) -> String {
    let mut out = String::new();
    let mut it = line.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('n') => out.push_str("\n    "),
                Some(o) => out.push(o),
                None => {}
            },
            c if hides(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// The name `name` goes by now, by the `moved` lines of `names`.
fn now<'a>(names: &'a str, name: &'a str) -> &'a str {
    let mut at = name;
    for _ in 0..=names.lines().count() {
        let Some(next) = names.lines().find_map(|l| l.strip_prefix("moved ")?.strip_prefix(at)?.strip_prefix(' ')) else { break };
        at = next;
    }
    at
}

/// Whether the `letter` line `l` is one with `of`, under whatever name it had then.
fn with(names: &str, l: &str, of: Option<&str>) -> bool {
    of.is_none_or(|n| l.split(' ').nth(4).is_some_and(|name| now(names, name) == now(names, n)))
}

/// What the user calls a name, or the whole of it: it is what an answer needs.
fn called(names: &str, name: &str) -> String {
    let name = now(names, name);
    let word = names.lines().find_map(|l| l.strip_prefix("name ")?.strip_prefix(name)?.trim_start().split_once(' ').map(|(_, w)| w));
    word.filter(|w| *w != "-").unwrap_or(name).to_string()
}

const fn believer(word: &str) -> &'static str {
    match word.as_bytes() {
        b"believer" => "believer",
        b"other" => "not a believer",
        _ => "not known here",
    }
}

/// What a letter's state says to people.
fn stands(state: &str) -> String {
    match state.split_once(':') {
        Some((_, n)) => format!("carried by {}", plural(n, "other node")),
        None => match state {
            "sending" => "going out".into(),
            "waiting" => "waiting: that name's node was not seen with messages on yet".into(),
            "arrived" => "arrived".into(),
            "gave-up" => "did not arrive in half a year".into(),
            "new" => "first letters from this name".into(),
            "unchecked" => "who wrote it is not checked yet".into(),
            "unread" => "new".into(),
            _ => String::new(),
        },
    }
}

/// One `letter` line for people.
fn letter(names: &str, line: &str) -> Option<String> {
    let w: Vec<&str> = line.splitn(10, ' ').collect();
    let [_, n, _, way, name, who, state, at, kind, said] = w.as_slice() else { return None };
    let head = if *way == "out" { format!("to {}", called(names, name)) } else { format!("from {}, {}", called(names, name), believer(who)) };
    let stands = stands(state);
    let stands = if stands.is_empty() { stands } else { format!(", {stands}") };
    let said = match *kind {
        "file" => {
            let (bytes, name) = said.split_once(' ').unwrap_or(("0", said));
            format!("a file: {}, {} (333-nano mail save {n} PATH)", text(name), size(bytes))
        }
        "text" => text(said),
        k => format!("[{k}] {}", text(said)),
    };
    Some(format!("{n}. {head}, {}{stands}\n    {said}\n", ago(at.parse().unwrap_or(0))))
}

fn letters(names: &str, lines: &str, of: Option<&str>) -> String {
    lines.lines().filter(|l| with(names, l, of)).filter_map(|l| letter(names, l)).collect()
}

async fn overview(socket: &Path) -> Result<String, String> {
    let status = ask(socket, "status").await?;
    let names = ask(socket, "names").await?;
    let lines = ask(socket, "list").await?;
    let fresh: String = lines
        .lines()
        .filter(|l| l.split(' ').nth(3) == Some("in") && matches!(l.split(' ').nth(6), Some("unread" | "new" | "unchecked")))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut out = if fresh.is_empty() { "no new letters\n".to_string() } else { letters(&names, &fresh, None) };
    if fresh.lines().any(|l| l.split(' ').nth(6) == Some("new")) {
        out.push_str("\nanswer with 333-nano mail send NAME TEXT, or keep a name out with 333-nano mail block NAME\n");
    }
    let of = |key: &str| {
        let mut w = value(&status, key).split(' ').map(str::to_string);
        (w.next().unwrap_or_default(), w.next().unwrap_or_default())
    };
    let ((letters, bytes), (posts, more)) = (of("letters"), of("posts"));
    let total = bytes.parse::<u64>().unwrap_or(0) + more.parse::<u64>().unwrap_or(0) + of("cards").1.parse::<u64>().unwrap_or(0);
    out.push_str(&format!(
        "\nyour name  {}\ncarrying   {} and {} for everybody, {} of {}\nconnected  to {} for letters\n",
        value(&status, "name"),
        plural(&letters, "locked letter"),
        plural(&posts, "post"),
        size(&total.to_string()),
        size(value(&status, "room")),
        plural(value(&status, "links"), "node")
    ));
    if value(&status, "ready") == "0" {
        out.push_str("others cannot write to you yet: this name's keys are being made\n");
    }
    Ok(out)
}

/// A path as the module, which runs elsewhere, finds it.
fn whole(path: &str) -> String {
    std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path)).display().to_string()
}

/// The words of a text as one line of a request.
fn line(words: &[String]) -> Result<String, String> {
    let said = if words.len() == 1 && words.first().is_some_and(|w| w == "-") {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).map_err(|e| e.to_string())?;
        s.trim_end().to_string()
    } else {
        words.join(" ")
    };
    if said.is_empty() { Err(USAGE.into()) } else { Ok(said.replace('\\', "\\\\").replace("\r\n", "\\n").replace(['\n', '\r'], "\\n")) }
}

/// The letters, all or those with `who`; what came is read from then on.
async fn read(socket: &Path, who: Option<&str>) -> Result<String, String> {
    let names = ask(socket, "names").await?;
    let lines = ask(socket, "list").await?;
    let of = who.map(|n| {
        names.lines().find(|l| l.splitn(4, ' ').nth(3).is_some_and(|w| w == n || w.replace(' ', "_") == n)).and_then(|l| l.split(' ').nth(1)).unwrap_or(n)
    });
    for l in lines.lines().filter(|l| with(&names, l, of) && l.split(' ').nth(3) == Some("in")) {
        if let Some(n) = l.split(' ').nth(1) {
            ask(socket, &format!("read {n}")).await?;
        }
    }
    let out = letters(&names, &lines, of);
    Ok(if out.is_empty() { "no letters\n".into() } else { out })
}

/// The posts to everyone.
async fn posts(socket: &Path) -> Result<String, String> {
    let names = ask(socket, "names").await?;
    let out: String = ask(socket, "posts")
        .await?
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.splitn(8, ' ').collect();
            let [_, n, _, name, who, at, _, said] = w.as_slice() else { return None };
            Some(format!("{n}. {}, {}, {}\n    {}\n", called(&names, name), believer(who), ago(at.parse().unwrap_or(0)), text(said)))
        })
        .collect();
    Ok(if out.is_empty() { "nobody wrote to everybody yet\n".into() } else { out })
}

/// Runs the command of `args` against the module whose socket is `socket`; what to print.
pub(crate) async fn run(socket: &Path, args: &[String]) -> Result<String, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let ok = |said: String| said;
    match words.as_slice() {
        [] => overview(socket).await,
        ["send", name, "--file", path] => {
            ask(socket, &format!("send-file {name} {}", whole(path))).await?;
            Ok(SENT.into())
        }
        ["send", name, _, ..] => {
            ask(socket, &format!("send {name} {}", line(args.get(2..).unwrap_or_default())?)).await?;
            Ok(SENT.into())
        }
        ["post", _, ..] => ask(socket, &format!("post {}", line(args.get(1..).unwrap_or_default())?)).await.map(|_| "written to everybody\n".into()),
        ["read"] | ["read", _] => read(socket, words.get(1).copied()).await,
        ["posts"] => posts(socket).await,
        ["names"] => {
            let said = ask(socket, "names").await?;
            Ok(said.lines().filter_map(|l| l.strip_prefix("name ")).map(|l| format!("{l}\n")).collect())
        }
        ["save", n, path] => ask(socket, &format!("save {n} {}", whole(path))).await.map(ok),
        ["export" | "import", path] => ask(socket, &format!("{} {}", words.first().unwrap_or(&""), whole(path))).await.map(ok),
        ["call", name] => ask(socket, &words.join(" ")).await.map(|_| format!("{name} is called by its name from now on\n")),
        ["call", name, word @ ..] => ask(socket, &words.join(" ")).await.map(|_| format!("{} is {name} from now on\n", word.join(" "))),
        ["accept" | "block" | "unblock" | "delete", _] | ["set", _, _] => ask(socket, &words.join(" ")).await.map(ok),
        _ => Err(USAGE.into()),
    }
}
