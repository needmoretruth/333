//! The scene of `n333-lab mail` that nothing is made shorter for: rounds of 19,980
//! seconds and the module's own waits, as people have them.
//!
//! The other scenes run with rounds of 20 seconds, where every node soon has every
//! record. A real node has the records of those that came after it hours later, so
//! what works there can fail for everybody who has just come (it did: until
//! 2026-12-24 a letter reached nobody once its writer, who had also invited its
//! reader, was off). Whatever rests on time is to be seen here.

use crate::mail::{Gift, ask, came, check, give, number, wait};
use crate::netns::{self, LAN, open_host};
use crate::run::{Run, pause};
use crate::scene::NO_DEFAULTS;
use std::io;
use std::path::Path;
use std::time::Instant;

/// Turns node `i` off as a computer is: it ends, and then its machine is silent.
fn off(run: &mut Run, i: usize) -> io::Result<()> {
    run.halt(i)?;
    let name = run.name(i).to_string();
    netns::ns(&name, &["ip", "link", "set", &format!("v{name}"), "down"]).map(|_| ())
}

fn on(run: &mut Run, i: usize) -> io::Result<()> {
    let name = run.name(i).to_string();
    netns::ns(&name, &["ip", "link", "set", &format!("v{name}"), "up"])?;
    run.resume(i, &[])
}

/// Of three that have just come, `from`, who invited the others, writes to `to`,
/// which is off, and is off itself when `to` comes back.
fn past(run: &mut Run, [from, to]: [usize; 2], text: &str, wrong: &mut usize) -> io::Result<()> {
    let names = (run.name(from).to_string(), run.name(to).to_string());
    off(run, to)?;
    ask(run, from, &format!("send {} {text}", run.id(to)));
    wait(&format!("a new network: another node carries what {} wrote to {}, which is off", names.0, names.1), 60, wrong, || {
        ask(run, from, "list sent").lines().any(|l| l.ends_with(text) && l.contains(" carried:"))
    });
    off(run, from)?;
    on(run, to)?;
    wait(&format!("a new network: {} comes back while {} is off and has it", names.1, names.0), 240, wrong, || came(run, to, text) == 1);
    on(run, from)?;
    wait(&format!("a new network: {} comes back and sees that it arrived", names.0), 240, wrong, || {
        ask(run, from, "list sent").lines().any(|l| l.ends_with(text) && l.contains(" arrived "))
    });
    Ok(())
}

/// The scene: `k` begins a network of its own, `l`, `m` and `n` join by its
/// invitation, and all but `n` carry.
pub(crate) fn fresh(run: &mut Run, file: &Path, gift: &Gift<'_>, wrong: &mut usize) -> io::Result<()> {
    for (name, last) in [("k", 21), ("l", 22), ("m", 23), ("n", 24)] {
        open_host(name, last)?;
    }
    let listen = |last: u8| format!("{LAN}.{last}:3333");
    let began = Instant::now();
    let k = run.node("k", &[NO_DEFAULTS, "--no-nearby", "--listen", &listen(21), "begin", &file.to_string_lossy()])?;
    let invite = crate::invite::invitation(run, k, false)?;
    pause(5);
    let mut made = vec![k];
    for (name, last) in [("l", 22), ("m", 23), ("n", 24)] {
        made.push(run.node(name, &[NO_DEFAULTS, "--no-nearby", "--listen", &listen(last), "join", &invite])?);
    }
    let &[k, l, m, n] = made.as_slice() else { return Ok(()) };
    for i in [k, l, m] {
        give(run, i, &Gift { wait: None, ..*gift })?;
    }
    let cards = |i: usize| number(&ask(run, i, "status"), "cards", 0);
    wait("a new network: the cards of three names reach k", 60, wrong, || cards(k) >= 3 && ask(run, k, "status").contains("ready 1"));
    ask(run, k, &format!("send {} hello", run.id(l)));
    wait("a new network: a first letter comes", 60, wrong, || came(run, l, "hello") == 1);
    // Those that carry hear of each other in a few seconds. One that goes off before
    // knows its inviter and nobody else, and nobody but that one knows it.
    pause(10);
    println!("MAIL a new network: it was {} s old then", began.elapsed().as_secs());
    past(run, [k, l], "you were off", wrong)?;
    past(run, [k, m], "you too", wrong)?;
    check("a new network: n, which does not carry, was told to nobody", wrong, !made.iter().any(|i| told(run, *i).contains(&run.id(n))));
    for i in made {
        run.halt(i)?;
    }
    Ok(())
}

/// The names of nodes that others told node `i` of.
pub(crate) fn told(run: &Run, i: usize) -> Vec<String> {
    let files = std::fs::read_dir(run.home(i).join("modules/mail/records")).into_iter().flatten().flatten();
    files.map(|f| f.file_name().to_string_lossy().into_owned()).collect()
}
