//! What the nodes of a run sent per epoch by frame kind, from the `wire sent`
//! lines they log (`N333_LOG_WIRE`, which every lab command sets), and what one
//! pulled leaf costs on the wire: its share of the pull that named it and of the
//! Leaves frame that answered it.

use crate::run::Run;
use n333_wire::Kind;

/// The sealed connections of node `i` in its last `epochs` logged epochs: by full
/// handshake and by resumption.
pub(crate) fn handshakes(run: &Run, i: usize, epochs: usize) -> (u64, u64) {
    let log = std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default();
    let counts: Vec<(u64, u64)> = log
        .lines()
        .filter_map(|l| {
            let (_, rest) = l.split_once(" handshakes full ")?;
            let (full, resumed) = rest.split_once(" resumed ")?;
            Some((full.trim().parse().ok()?, resumed.trim().parse().ok()?))
        })
        .collect();
    let last = counts.get(counts.len().saturating_sub(epochs)..).unwrap_or_default();
    last.iter().fold((0, 0), |(f, r), (a, b)| (f + a, r + b))
}

/// One node's average epoch.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sent {
    pub named: f64,
    pub answers: f64,
    pub pull: f64,
    pub leaves: f64,
    pub leaf: f64,
    pub total: f64,
}

/// Reads `field` (`named 12`, `k2=3/456`) from a `wire sent` line.
fn parse(line: &str) -> Option<Sent> {
    let mut s = Sent::default();
    let mut words = line.split_once("wire sent:")?.1.split_whitespace();
    while let Some(w) = words.next() {
        match w {
            "named" => s.named = words.next()?.parse().ok()?,
            "answers" => s.answers = words.next()?.parse().ok()?,
            // Handshakes of sealed connections (`handshakes`).
            "handshakes" => {}
            "full" | "resumed" => {
                words.next()?;
            }
            // Records inside Items and Found frames (`crate::rotate` reads them).
            w if w.starts_with('r') => {}
            _ => {
                let (kind, rest) = w.strip_prefix('k')?.split_once('=')?;
                let bytes: f64 = rest.split_once('/')?.1.parse().ok()?;
                let kind: u16 = kind.parse().ok()?;
                s.total += bytes;
                if kind == Kind::Pull.number() {
                    s.pull = bytes;
                } else if kind == Kind::Leaves.number() {
                    s.leaves = bytes;
                } else if kind == Kind::Leaf.number() {
                    s.leaf = bytes;
                }
            }
        }
    }
    Some(s)
}

/// The average of node `i`'s last `epochs` logged epochs (none before its
/// first epoch ended).
fn average(run: &Run, i: usize, epochs: usize) -> Option<Sent> {
    let log = std::fs::read_to_string(run.home(i).join("log")).unwrap_or_default();
    let lines: Vec<Sent> = log.lines().filter_map(parse).collect();
    let last = lines.get(lines.len().saturating_sub(epochs)..).unwrap_or_default();
    let n = f64::from(u32::try_from(last.len()).ok().filter(|n| *n > 0)?);
    let sum = |f: fn(&Sent) -> f64| last.iter().map(f).sum::<f64>() / n;
    Some(Sent {
        named: sum(|s| s.named),
        answers: sum(|s| s.answers),
        pull: sum(|s| s.pull),
        leaves: sum(|s| s.leaves),
        leaf: sum(|s| s.leaf),
        total: sum(|s| s.total),
    })
}

/// Prints the sending of every node from index `from` on over its last `epochs`
/// epochs, and the cost of one pulled leaf over all of them.
pub(crate) fn report(run: &Run, from: usize, epochs: usize) {
    let all: Vec<(usize, Sent)> = (from..run.nodes.len()).filter_map(|i| Some((i, average(run, i, epochs)?))).collect();
    for (i, s) in &all {
        println!(
            "WIRE {} per_epoch total={:.0} pull={:.0} named={:.0} leaves={:.0} answers={:.0} leaf={:.0}",
            run.name(*i),
            s.total,
            s.pull,
            s.named,
            s.leaves,
            s.answers,
            s.leaf
        );
    }
    let total = |f: fn(&Sent) -> f64| all.iter().map(|(_, s)| f(s)).sum::<f64>();
    let (named, answers) = (total(|s| s.named), total(|s| s.answers));
    if named > 0.0 && answers > 0.0 {
        let (pull, leaves) = (total(|s| s.pull) / named, total(|s| s.leaves) / answers);
        println!("WIRE per pulled leaf {:.1} bytes: {pull:.1} in the pull, {leaves:.1} in the answer", pull + leaves);
    }
}
