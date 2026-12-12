//! A node behind a Tor transport states only its onion address: it signs no
//! address record before its transport reports the onion, and an identity that
//! already stated another address this epoch switches at the next epoch (one
//! address record an epoch), with status saying so meanwhile. And at the real
//! epoch length an invited newcomer sees its leaf taken within minutes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::print_stdout, missing_docs)]

mod sim;

use sim::Net;

/// Epoch length of the simulated network, seconds.
const NET: u32 = 64;

const ONION: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbd.onion:3333";

/// The transport of machine `i` reports its onion address.
fn onion_ready(net: &mut Net, i: usize) {
    net.machines[i].cfg.listen = Some(ONION.into());
    net.node_mut(i).set_listen(Some(ONION.into()));
}

/// Whether machine `at` holds machine `of` as dialable.
fn dialable(net: &Net, at: usize, of: usize) -> bool {
    let id = net.id(of);
    net.node(at).status().identities.iter().any(|m| m.id == id && m.reachable)
}

#[test]
fn a_tor_node_signs_no_address_before_its_onion() {
    let mut net = Net::new(NET, 5);
    // a dials through Tor too: nothing else reaches an onion address.
    let a = net.add_with(Some("a:1"), |c| c.onion = true);
    net.genesis(a);
    let b = net.add_with(None, |c| (c.address_later, c.onion) = (true, true));
    net.join(b, a);
    net.run(1);
    assert!(net.node(b).own_address_record().is_none(), "no record before the onion");
    assert!(!dialable(&net, a, b), "a holds no address of b");
    // The address record carries the inception, so a does not know b yet: b
    // shows itself only with its onion.
    assert!(!net.node(a).status().identities.iter().any(|m| m.id == net.id(b)), "b is unknown before its first record");
    onion_ready(&mut net, b);
    net.step(1);
    assert!(net.node(b).own_address_record().is_some(), "the first record comes with the onion");
    assert_eq!(net.node(b).status().stated_before, None, "nothing waits for the next epoch");
    net.run(2);
    let dials = net.machines[a].dialled.iter().filter(|d| *d == ONION).count();
    println!("TOR a dialled b's onion {dials} times; b took-leaf before {}", net.node(b).status().took_leaf_before);
    assert!(dialable(&net, a, b), "a can dial b at its onion");
    assert!(dials > 0, "a dials the onion");
    assert!(net.machines[a].dialled.iter().all(|d| d == ONION || !d.starts_with('b')), "a never dials another address of b");
}

#[test]
fn a_tor_founder_begins_before_its_onion_and_holds_its_leaf_once_it_has_one() {
    let mut net = Net::new(NET, 5);
    let a = net.add_with(None, |c| (c.address_later, c.onion) = (true, true));
    net.genesis(a);
    assert!(net.node(a).own_address_record().is_none(), "no record before the onion");
    net.step(1);
    onion_ready(&mut net, a);
    net.step(1);
    let me = net.node(a).status().identities.into_iter().find(|m| m.local).expect("watched from its first record");
    assert!(me.now && me.reachable, "its leaf of this epoch is stored and it states the onion");
    let b = net.add_with(Some("b:1"), |c| c.onion = true);
    net.join(b, a);
    net.run(2);
    assert!(dialable(&net, b, a) && net.node(b).status().took_leaf_before >= 1, "the newcomer reaches the founder at its onion");
}

/// A node without a Tor transport cannot open an onion address: it keeps none, so
/// it never picks an onion-only node as a neighbour or a path and dials it in vain.
#[test]
fn a_node_without_tor_keeps_no_onion_address() {
    let mut net = Net::new(NET, 5);
    let a = net.add(Some("a:1"));
    net.genesis(a);
    let b = net.add_with(None, |c| (c.address_later, c.onion) = (true, true));
    net.join(b, a);
    net.run(1);
    onion_ready(&mut net, b);
    net.run(3);
    assert!(net.node(a).status().identities.iter().any(|m| m.id == net.id(b) && m.now), "a counts b: b comes to a");
    assert!(!dialable(&net, a, b), "a holds no address of b");
    assert_eq!(net.machines[a].dialled.iter().filter(|d| *d == ONION).count(), 0, "a never dials the onion");
}

#[test]
fn at_the_real_epoch_length_the_inviter_takes_the_newcomers_leaf_in_minutes() {
    let mut net = Net::new(19_980, 20);
    net.now += 8000;
    let a = net.add(Some("a:1"));
    net.genesis(a);
    let b = net.add(Some("b:1"));
    net.join(b, a);
    let mut took = None;
    for s in (0..900).step_by(2) {
        net.step(2);
        if took.is_none() && net.node(b).status().took_leaf >= 1 {
            took = Some(s);
        }
    }
    let st = net.node(b).status();
    println!("REAL b took-leaf {} after {took:?} s; neighbours {}", st.took_leaf, st.neighbours.len());
    assert!(took.is_some_and(|s| s < 120), "the push the newcomer makes at once is counted once the inviter shows itself");
    assert!(!st.neighbours.is_empty(), "the newcomer keeps the inviter as a neighbour");
}

#[test]
fn an_identity_that_stated_an_address_takes_the_onion_at_the_next_epoch() {
    let mut net = Net::new(NET, 5);
    // a dials through Tor too: a node without it keeps no onion address.
    let a = net.add_with(Some("a:1"), |c| c.onion = true);
    net.genesis(a);
    let b = net.add(Some("b:1"));
    net.join(b, a);
    net.step(u64::from(NET) / 8);
    assert!(net.node(b).own_address_record().is_some(), "b stated b:1");
    onion_ready(&mut net, b);
    net.step(1);
    assert_eq!(net.node(b).status().stated_before, Some(Some("b:1".into())), "status says the record of this epoch still names b:1");
    let epoch = net.epoch();
    while net.epoch() == epoch {
        net.step(1);
    }
    net.step(1);
    assert_eq!(net.node(b).status().stated_before, None, "the onion took over");
    net.run(1);
    assert!(net.machines[a].dialled.iter().any(|d| d == ONION), "a dials the onion after the switch");
}
