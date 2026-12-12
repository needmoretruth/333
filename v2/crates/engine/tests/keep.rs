//! Keeping past windows (spec/archive.md): what a node observed stays on disk
//! after it leaves the attendance window, is served by History, survives a
//! restart, and the oldest window goes past what the node keeps.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::{Command, ConnId};
use n333_msg::{Hello, History, Observed, REFUSED_NO_WINDOW, Recent, SERVED, VERSION, WINDOW, epochs_of, window_end};
use n333_wire::{CAP_HISTORY, Caps, Frame, Identity, Kind};
use sim::{Net, Node};
use std::collections::BTreeSet;

const NET: u32 = 64;

/// The frames `node` sent on `conn` since the last drain.
fn sent(node: &mut Node, conn: ConnId) -> Vec<Frame> {
    let mut out = Vec::new();
    for c in node.drain() {
        if let Command::Send { conn: k, bytes, .. } = c
            && k == conn
        {
            let mut rest = &bytes[..];
            while rest.len() >= 4 {
                let n = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
                out.push(Frame::from_bytes(rest[4..4 + n].to_vec()).unwrap());
                rest = &rest[4 + n..];
            }
        }
    }
    out
}

/// Asks machine `at` once, as a fresh archive would, with `frame`; the answer.
fn ask(net: &mut Net, at: usize, frame: &Frame) -> Observed {
    let (n, genesis, epoch) = (net.net, Some(net.id(0)), net.epoch());
    let node = net.node_mut(at);
    let conn = node.accept_from(7);
    let hello = Hello { net: n, genesis, version: VERSION, caps: Caps::ours(0), identity: Some(Identity([5; 32])), epoch };
    node.received(conn, &Frame::of(Kind::Hello.number(), &hello));
    node.received(conn, frame);
    let answer = sent(node, conn).into_iter().find(|f| f.kind == Kind::Observed.number()).expect("an Observed");
    node.closed(conn);
    answer.read().unwrap()
}

fn history(net: &mut Net, at: usize, window: u64) -> Observed {
    ask(net, at, &Frame::of(Kind::History.number(), &History { window, after: None, most: 100, documents: true }))
}

/// The epochs of `of` an answer counted present, and the epochs it ran.
fn marks(o: &Observed, of: Identity) -> (BTreeSet<u64>, BTreeSet<u64>) {
    let s = o.seen.iter().find(|s| s.identity == of).expect("observed");
    (epochs_of(&s.present, o.closed).unwrap().into_iter().collect(), epochs_of(&o.ran, o.closed).unwrap().into_iter().collect())
}

#[test]
fn a_node_keeps_its_past_windows_serves_them_and_drops_the_oldest() {
    let mut net = Net::new(NET, 6);
    net.add_with(Some("a:1"), |c| c.history = 3);
    net.add(Some("b:1"));
    net.add_with(Some("c:1"), |c| c.history = 1);
    net.genesis(0);
    net.join(1, 0);
    net.join(2, 0);
    // Run into the last epochs of a window, and take what the node holds of
    // it while those epochs are still in its attendance window.
    let w = net.epoch() / WINDOW + 1;
    net.run(window_end(w) + 5 - net.epoch());
    let recent = ask(&mut net, 0, &Frame::of(Kind::Recent.number(), &Recent { after: None, most: 100, documents: false }));
    let (b_then, ran_then) = marks(&recent, net.id(1));
    assert!(recent.closed > window_end(w) && b_then.len() > 300, "b present then: {}", b_then.len());
    // A night off in the next window, then on until most of it has left the
    // attendance window.
    net.run(100);
    let down = net.epoch();
    net.down(0);
    net.run(20);
    let up = net.epoch();
    net.restart(0);
    net.run(window_end(w + 1) + 300 - net.epoch());
    assert!(net.node(0).servers(CAP_HISTORY).iter().all(|(id, _, _)| *id != net.id(0)));

    // Window w left the attendance window; its marks are what the node held
    // of it before, and the document comes along.
    let kept = history(&mut net, 0, w);
    assert_eq!((kept.refused, kept.closed), (SERVED, window_end(w)));
    let (b_kept, ran_kept) = marks(&kept, net.id(1));
    // (The answer then said "not run" for the two oldest epochs of its window,
    // which had already left the watch table's 333; the kept file has them.)
    let then = |s: &BTreeSet<u64>| s.iter().copied().filter(|e| ran_then.contains(e) && *e <= window_end(w)).collect::<BTreeSet<_>>();
    assert_eq!(then(&b_kept), then(&b_then));
    assert_eq!(then(&ran_kept), then(&ran_then));
    assert!(ran_then.iter().filter(|e| **e <= window_end(w)).count() > 300);
    assert!(kept.seen.iter().all(|s| s.document.as_ref().is_some_and(|d| n333_wire::Inception::from_bytes(d).is_some()) && s.value.is_none()));

    // Window w+1 holds the night off as epochs the node did not run.
    let next = history(&mut net, 0, w + 1);
    let (b_next, ran_next) = marks(&next, net.id(1));
    let left = net.epoch() - (WINDOW - 1);
    assert!((down + 2..up - 1).all(|e| !ran_next.contains(&e) && !b_next.contains(&e)), "the night off is not run");
    assert!(ran_next.iter().all(|e| *e < left) && ran_next.contains(&(left - 1)), "kept up to the window: {left}");
    assert!(ran_next.len() > 260 && b_next.len() > 250, "ran {} present {}", ran_next.len(), b_next.len());

    // What it does not keep is refused with a reason; a node that keeps
    // nothing offers nothing; one that keeps one window kept only the newest.
    assert_eq!(history(&mut net, 0, w + 3).refused, REFUSED_NO_WINDOW);
    assert_eq!(history(&mut net, 1, w).refused, REFUSED_NO_WINDOW);
    assert_eq!(history(&mut net, 2, w).refused, REFUSED_NO_WINDOW);
    assert_eq!(history(&mut net, 2, w + 1).refused, SERVED);
    assert_eq!(history(&mut net, 0, w - 1).refused, SERVED, "a keeps three windows");

    // The others list a as reaching back to its oldest window.
    let servers = net.node(1).servers(CAP_HISTORY);
    let a = servers.iter().find(|(id, _, _)| *id == net.id(0)).expect("b lists a as keeping history");
    let back = net.epoch() - (w - 1) * WINDOW;
    assert!(u64::from(a.2).abs_diff(back) <= 2, "a reaches back {} of {back}", a.2);
    assert!(servers.iter().all(|(id, _, _)| *id != net.id(1)), "b keeps none and offers none");

    // Its user gives it room for one window only: the older ones go at its
    // next start, not at the next window.
    net.machines[0].cfg.history = 1;
    net.restart(0);
    assert_eq!(history(&mut net, 0, w).refused, REFUSED_NO_WINDOW);
    assert_eq!(history(&mut net, 0, w + 1).refused, SERVED);
}
