//! Sealing as the engine sees it (spec/stable.md 5.1): a node states its static key
//! only next to an address others can dial, every dial asks for the key the
//! dialled identity's record names, and a node in "sealed only" mode never dials a
//! node that does not seal, yet still counts it through the nodes that do.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_engine::{Event, Journal, Log, Seal};
use n333_msg::{Address, open_signed};
use n333_wire::Kind;
use sim::Net;

const NET: u32 = 64;

/// The address record machine `at` holds of machine `of`.
fn record(net: &Net, at: usize, of: usize) -> Option<Address> {
    let (_, m) = net.node(at).watch().find(&net.id(of))?;
    let bytes = net.node(at).journal().read(Log::Address, m.address_at)?;
    open_signed::<Address>(&bytes).ok().map(|o| o.body)
}

fn key(b: u8) -> Option<[u8; 32]> {
    Some([b; 32])
}

/// A node nobody can dial publishes no address and no key: the only thing it
/// shows about where it runs is the connections it opens itself.
#[test]
fn a_node_that_takes_no_connections_states_no_address_and_no_key() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("a:1"), |c| c.key = key(1));
    net.genesis(a);
    let b = net.add_with(None, |c| c.key = key(2));
    net.join(b, a);
    net.run(3);
    let held = record(&net, a, b).expect("a holds b's record");
    assert_eq!((held.addr, held.key), (None, None), "b states neither");
    let own = record(&net, b, b).unwrap();
    assert_eq!((own.addr, own.key), (None, None));
    assert!(net.node(b).own_address_record().is_none(), "nothing for a meeting point either");
    let of_a = record(&net, b, a).unwrap();
    assert_eq!((of_a.addr.as_deref(), of_a.key), (Some("a:1"), key(1)), "a dialable node names its key");
    assert_eq!(net.machines[b].plain + net.machines[a].plain, 0, "sealed throughout");
}

/// The first dial (an invitation) knows no key; every later dial asks for the
/// key the record names, or plain for a node whose record names none.
#[test]
fn dials_ask_for_the_key_the_record_names() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("a:1"), |c| c.key = key(1));
    net.genesis(a);
    let p = net.add(Some("p:1"));
    net.join(p, a);
    let b = net.add_with(Some("b:1"), |c| c.key = key(2));
    net.join(b, a);
    net.run(4);
    let seals = &net.machines[b].seals;
    assert_eq!(seals[0], ("a:1".into(), Seal::Unknown), "the invitation names no key");
    assert!(seals.iter().skip(1).filter(|(to, _)| to == "a:1").all(|(_, s)| *s == Seal::Key([1; 32])));
    assert!(seals.iter().filter(|(to, _)| to == "p:1").all(|(_, s)| *s == Seal::Plain));
    assert!(seals.iter().any(|(to, _)| to == "p:1"), "b dials p in plain");
    assert!(net.absent_anywhere(&[a, p, b]).is_empty(), "{:?}", net.absent_anywhere(&[a, p, b]));
}

/// A node in "sealed only" mode next to plain ones: it opens no plain connection,
/// never dials them, and counts them all the same.
#[test]
fn a_sealed_only_node_never_talks_plain_and_still_counts_the_plain_ones() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("a:1"), |c| c.key = key(1));
    net.genesis(a);
    let plain: Vec<usize> = (0..2).map(|k| net.add(Some(&format!("p{k}:1")))).collect();
    let only: Vec<usize> = (0..2).map(|k| net.add_with(Some(&format!("o{k}:1")), |c| (c.key, c.plain) = (key(10 + k), false))).collect();
    for &m in plain.iter().chain(&only) {
        net.join(m, a);
    }
    net.run(6);
    for &o in &only {
        assert_eq!(net.machines[o].plain, 0, "only-node {o} opened or took a plain connection");
        assert!(net.machines[o].seals.iter().all(|(_, s)| *s != Seal::Plain), "no plain dial asked");
        assert!(!net.machines[o].dialled.iter().any(|d| d.starts_with('p')), "plain nodes are never dialled");
    }
    let all: Vec<usize> = [a].into_iter().chain(plain.iter().copied()).chain(only.iter().copied()).collect();
    for at in &all {
        for of in &all {
            assert!(net.attendance(*at, *of).is_some_and(|(present, _)| present > 0), "{at} does not count {of}");
        }
    }
    let late: Vec<_> = net.absent_anywhere(&all).into_iter().filter(|(_, _, n)| *n > 1).collect();
    assert!(late.is_empty(), "{late:?}");
}

/// Whether machine `at` holds machine `of`'s leaf of the current epoch.
fn holds_now(net: &Net, at: usize, of: usize) -> bool {
    let w = net.node(at).watch();
    w.find(&net.id(of)).is_some_and(|(_, e)| e.present.get(w.base(), net.epoch()))
}

/// A node that does not seal cannot take a sealed-only newcomer's pushes: it
/// hears of the newcomer when it reconciles with a node that took them. That
/// node reconciles with it at once rather than up to a quarter epoch later, so
/// wherever in the epoch the newcomer starts, the plain node counts it within a
/// round or two of the others.
#[test]
fn a_plain_node_hears_of_a_sealed_only_newcomer_at_once() {
    let round = u64::from(NET / 16);
    for offset in 1..8 {
        let mut net = Net::new(NET, 5);
        let a = net.add_with(Some("a:1"), |c| c.key = key(1));
        net.genesis(a);
        let p = net.add(Some("p:1"));
        net.join(p, a);
        net.run(2);
        let start = n333_rules::epoch_start(net.epoch() + 1, NET);
        net.step(start - net.now + offset * round);
        let o = net.add_with(Some("o:1"), |c| (c.key, c.plain) = (key(10), false));
        net.join(o, a);
        let mut steps = 0;
        while !holds_now(&net, a, o) && steps < 4 {
            net.step(round);
            steps += 1;
        }
        assert!(holds_now(&net, a, o), "offset {offset}: a never counted o");
        let mut later = 0;
        while !holds_now(&net, p, o) && later < 8 {
            net.step(round);
            later += 1;
        }
        assert!(later <= 2, "offset {offset}: p counted o {later} rounds after a");
    }
}

/// A node never dials its own address: each such dial would cost it a sealed
/// handshake with itself and tell it nothing.
#[test]
fn a_node_never_dials_itself() {
    for others in [1, 4] {
        never_dials_itself(others);
    }
}

fn never_dials_itself(others: u8) {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("10.0.0.1:3333"), |c| c.key = key(1));
    net.genesis(a);
    let others: Vec<usize> = (0..others).map(|k| net.add_with(Some(&format!("10.0.1.{k}:3333")), |c| c.key = key(20 + k))).collect();
    for &m in &others {
        net.join(m, a);
    }
    net.run(6);
    for m in [a].into_iter().chain(others) {
        let own = net.machines[m].cfg.listen.clone().unwrap();
        let selfish = net.machines[m].dialled.iter().filter(|d| **d == own).count();
        assert_eq!(selfish, 0, "machine {m} dialled itself {selfish} times of {}", net.machines[m].dialled.len());
    }
}

const WRONG_KEY: &str = "the node did not show the key its record names";

/// A man on the path at an invitation's address answers in the inviter's place
/// and relays the inviter's frames, so the PIN passes: sealed with his own key
/// to a node that seals only, sealed or plain to one in mode on. The inviter's
/// own record, asked for at once, names another key: the newcomer drops the
/// connection before it tells him which identities it watches, and never reaches
/// the inviter through him afterwards. With nobody between them the same join
/// goes through.
#[test]
fn a_node_that_follows_an_invitation_drops_a_man_in_the_middle() {
    for (only, man) in [(true, Some(key(99))), (false, Some(key(99))), (false, Some(None)), (true, None), (false, None)] {
        let mut net = Net::new(NET, 5);
        let a = net.add_with(Some("a:1"), |c| c.key = key(1));
        net.genesis(a);
        if let Some(k) = man {
            net.path.insert(a, k);
        }
        let b = net.add_with(Some("b:1"), |c| (c.key, c.plain) = (key(2), !only));
        net.join(b, a);
        net.run(3);
        let dropped = net.machines[b].events.iter().filter(|e| matches!(e, Event::Dropped { reason } if *reason == WRONG_KEY)).count();
        let pulls = net.machines[b].sent.get(&Kind::Pull.number()).copied().unwrap_or(0);
        let case = format!("only {only}, man {man:?}");
        if man.is_some() {
            assert_eq!(dropped, 1, "{case}");
            assert_eq!(pulls, 0, "{case}: the man heard what b watches");
            assert!(net.attendance(a, b).is_none_or(|(present, _)| present == 0), "{case}");
        } else {
            assert_eq!(dropped, 0, "{case}");
            assert!(net.absent_anywhere(&[a, b]).is_empty(), "{case}: {:?}", net.absent_anywhere(&[a, b]));
        }
    }
}

/// A node dials one it does not watch by the address record another node gave it,
/// and by nothing else: not by one of another identity, one that was changed, or one
/// of a node it does not get through to. Nobody is watched for it.
#[test]
fn a_record_another_node_told_is_dialled_by_and_nothing_else() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(Some("a:1"), |c| c.key = key(1));
    net.genesis(a);
    net.run(1);
    let (other, third) = (net.stranger(1), net.stranger(2));
    let told = |local: &n333_engine::Local, addr: &str, key: Option<[u8; 32]>| {
        let mut body: Address = open_signed(&net.address_record(local, net.id(a), Some(addr.into()))).unwrap().body;
        body.key = key;
        let dom = n333_msg::bound(n333_crypto::domain::REC_ADDR, &net.id(a));
        n333_wire::encode(&n333_msg::seal(&body, |b| (1, sim::fake_sign(&local.inception.key, &dom, b))))
    };
    let good = told(&other, "o:1", key(2));
    let mut changed = good.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    let none = [
        (third.id, good.clone()),
        (other.id, changed),
        (other.id, Vec::new()),
        (other.id, told(&other, "o:1", None)),
        (other.id, told(&other, "o.onion:1", key(2))),
        (other.id, told(&other, "a:1", key(2))),
        (net.id(a), told(&other, "o:1", key(2))),
    ];
    let node = net.node_mut(a);
    assert_eq!((node.way_to(&other.id), node.address_record(&other.id)), (None, None));
    assert_eq!(node.way_by(&other.id, &good), Some(("o:1".into(), Seal::Key([2; 32]), None)));
    for (n, (id, record)) in none.iter().enumerate() {
        assert_eq!(node.way_by(id, record), None, "{n}");
    }
    assert_eq!((node.way_to(&other.id), node.watch().len()), (None, 1), "told of, not watched");
}
