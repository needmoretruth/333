//! Tags (spec/stable.md 11): nodes set and change an affiliation and a message,
//! and another node shows the distribution of the checked ones in its sample,
//! also of an identity it hears only through a relay; a node that does not take
//! tags is sent none and counts as before.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, missing_docs)]

mod sim;

use n333_msg::Tag;
use n333_wire::Kind;
use sim::Net;

const NET: u32 = 64;

fn words(net: &Net, at: usize) -> Vec<(u32, u32)> {
    net.node(at).spread().words
}

#[test]
fn tags_are_set_changed_and_shown_in_the_sample() {
    let mut net = Net::new(NET, 6);
    for listen in [Some("a:1"), Some("b:1"), None, Some("d:1")] {
        net.add(listen);
    }
    net.genesis(0);
    for (i, via) in [(1, 0), (2, 1), (3, 0)] {
        net.join(i, via);
    }
    // Machine 2 never reaches machine 0: it hears 0's tag only through 1 or 3.
    net.blocked.insert((0, 2));
    net.run(3);
    let china3 = Tag { place: 47, number: Some(3), word: 1 };
    net.node_mut(0).set_tag(china3);
    net.node_mut(1).set_tag(Tag { word: 2, ..Tag::NONE });
    net.node_mut(3).set_tag(Tag { place: 0, number: Some(7), word: 0 });
    net.run(3);
    let s = net.node(2).spread();
    assert_eq!(s.counted, 4, "{s:?}");
    assert_eq!(s.tagged, 3, "{s:?}");
    assert_eq!(s.affiliations, [((0, Some(7)), 1), ((47, Some(3)), 1)]);
    assert_eq!(s.places, [(47, 1)]);
    assert_eq!(s.words, [(1, 1), (2, 1)]);
    assert_eq!(s.own, Tag::NONE);
    assert_eq!(net.node(0).spread().own, china3);
    assert_eq!(net.node(0).shown_tag(&net.id(1)), Some(Tag { word: 2, ..Tag::NONE }));

    // A change shows within two epochs; a cleared tag is gone within three.
    net.node_mut(0).set_tag(Tag { word: 5, ..china3 });
    net.node_mut(1).set_tag(Tag::NONE);
    net.run(2);
    assert_eq!(words(&net, 2).first(), Some(&(5, 1)), "{:?}", words(&net, 2));
    net.run(1);
    assert_eq!(words(&net, 2), [(5, 1)]);
    assert_eq!(net.node(2).shown_tag(&net.id(1)), None);
    for at in 0..4 {
        assert_eq!(net.node(at).spread().words, [(5, 1)], "machine {at}");
    }
    assert!(net.absent_anywhere(&[0, 1, 2, 3]).is_empty());
}

#[test]
fn a_node_that_does_not_take_tags_is_sent_none() {
    let mut net = Net::new(NET, 6);
    net.add(Some("a:1"));
    net.add_with(Some("b:1"), |c| c.tags = false);
    net.add(None);
    net.genesis(0);
    net.join(1, 0);
    net.join(2, 0);
    net.run(2);
    net.node_mut(0).set_tag(Tag { word: 1, ..Tag::NONE });
    net.node_mut(2).set_tag(Tag { word: 1, ..Tag::NONE });
    net.run(4);
    assert_eq!(net.node(1).spread().tagged, 0);
    assert_eq!(words(&net, 0), [(1, 2)]);
    for i in 0..3 {
        let to_one = net.machines[i].sent.get(&Kind::Tag.number()).copied().unwrap_or(0);
        if i == 1 {
            assert_eq!(to_one, 0, "machine 1 keeps no tags and sends none");
        }
    }
    assert!(net.absent_anywhere(&[0, 1, 2]).is_empty(), "everybody counts everybody as before");
}

#[test]
fn nobody_tagged_costs_no_byte() {
    let mut net = Net::new(NET, 6);
    net.add(Some("a:1"));
    net.add(Some("b:1"));
    net.add(None);
    net.genesis(0);
    net.join(1, 0);
    net.join(2, 0);
    net.run(5);
    for i in 0..3 {
        let m = &net.machines[i];
        assert_eq!(m.sent.get(&Kind::Tag.number()).copied().unwrap_or(0) + m.sent.get(&Kind::Tags.number()).copied().unwrap_or(0), 0);
    }
}
