use super::*;
use crate::identity::Identity;
use crate::subject::DIGEST;

fn identity(seed: u8) -> Identity {
    Identity::from_seed(&[seed; 32])
}

/// Both halves of one handover, as they would be stored.
fn admission(giver: &Identity, taker: &Identity, epoch: u64) -> Vec<Vec<u8>> {
    let epoch = Epoch(epoch);
    vec![
        transfer::Record::new(giver, taker.public_key(), epoch, DIGEST)
            .seal(Half::Gave, giver)
            .expect("seals"),
        transfer::Record::new(taker, giver.public_key(), epoch, DIGEST)
            .seal(Half::Received, taker)
            .expect("seals"),
    ]
}

#[test]
fn one_key_cannot_retract_a_record_that_took_two_keys_to_make() {
    // The giver signs a second, differently-worded half about the same handover:
    // same counterparty, same epoch, a file that is not the file. If the pairing
    // key ignored that field, whichever frame arrived last would occupy the slot,
    // the good pair would fail to assemble, and one key would have undone a record
    // that takes two. Fed in both orders, the roll must come out the same.
    let (giver, newcomer) = (identity(1), identity(2));
    let good = admission(&giver, &newcomer, 100);
    let poison = transfer::Record::new(&giver, newcomer.public_key(), Epoch(100), [0_u8; 32])
        .seal(Half::Gave, &giver)
        .expect("seals");

    for order in [
        vec![good[0].clone(), good[1].clone(), poison.clone()],
        vec![poison.clone(), good[0].clone(), good[1].clone()],
    ] {
        let (roll, read) = Roll::from_halves(&order);
        assert_eq!(read.admitted, 1, "the good pair still assembles");
        assert!(roll.member(&newcomer.public_key()).is_some());
    }
}

#[test]
fn two_matching_halves_put_somebody_on_the_roll() {
    let (sponsor, newcomer) = (identity(1), identity(2));
    let (roll, read) = Roll::from_halves(&admission(&sponsor, &newcomer, 100));
    assert_eq!(read.admitted, 1);
    assert_eq!(roll.len(), 1);

    let member = roll.member(&newcomer.public_key()).expect("on the roll");
    assert_eq!(member.received_in, Epoch(100));
    assert_eq!(member.sponsor, sponsor.public_key());
    // The wait is what turns a handover into membership.
    assert_eq!(member.counts_from(), Epoch(102));
    // The sponsor is not admitted by giving: their own admission is elsewhere.
    assert!(roll.member(&sponsor.public_key()).is_none());
}

#[test]
fn one_half_alone_admits_nobody() {
    let (sponsor, newcomer) = (identity(1), identity(2));
    let both = admission(&sponsor, &newcomer, 100);
    for half in &both {
        let (roll, read) = Roll::from_halves(std::slice::from_ref(half));
        assert!(roll.is_empty(), "one signature is one node's own claim");
        assert_eq!(read.admitted, 0);
        assert_eq!(read.unpaired, 1);
    }
}

#[test]
fn the_order_records_arrive_in_does_not_matter() {
    let (sponsor, newcomer) = (identity(1), identity(2));
    let mut forwards = admission(&sponsor, &newcomer, 100);
    let backwards: Vec<_> = forwards.iter().rev().cloned().collect();
    forwards.extend(admission(&identity(3), &identity(4), 50));
    let mut shuffled: Vec<_> = forwards.iter().rev().cloned().collect();
    shuffled.extend(backwards);

    let (a, _) = Roll::from_halves(&forwards);
    let (b, _) = Roll::from_halves(&shuffled);
    assert_eq!(a, b);
    assert_eq!(a.len(), 2);
}

#[test]
fn somebody_who_received_the_file_twice_joined_once_and_at_the_earlier_time() {
    let newcomer = identity(9);
    let mut frames = admission(&identity(1), &newcomer, 200);
    frames.extend(admission(&identity(2), &newcomer, 100));
    let (roll, read) = Roll::from_halves(&frames);
    assert_eq!(read.admitted, 2);
    assert_eq!(roll.len(), 1);
    assert_eq!(
        roll.member(&newcomer.public_key())
            .expect("on the roll")
            .received_in,
        Epoch(100),
        "the earlier admission is the one that counts, whatever order they arrived"
    );
}

#[test]
fn rubbish_is_counted_and_left_out() {
    let (sponsor, newcomer) = (identity(1), identity(2));
    let mut frames = admission(&sponsor, &newcomer, 100);
    frames.push(b"not a record at all".to_vec());
    frames.push(Vec::new());
    let (roll, read) = Roll::from_halves(&frames);
    assert_eq!(roll.len(), 1);
    assert_eq!(read.unreadable, 2);
}

#[test]
fn merging_two_rolls_loses_nothing_and_costs_nobody_anything() {
    // The property the whole design leans on: healing a split has to be strictly
    // a gain, or nobody performs it.
    let shared = identity(9);
    let (mut here, _) = Roll::from_halves(&{
        let mut f = admission(&identity(1), &identity(2), 10);
        f.extend(admission(&identity(1), &shared, 20));
        f
    });
    let (there, _) = Roll::from_halves(&{
        let mut f = admission(&identity(3), &identity(4), 30);
        f.extend(admission(&identity(3), &shared, 20));
        f
    });

    let before = here.clone();
    here.merge(&there);
    // Four admissions, three members: one of them is on both rolls already.
    assert_eq!(here.len(), 3);
    for member in before.members() {
        assert_eq!(
            here.member(&member.key),
            Some(member),
            "nobody already known may change"
        );
    }
    for member in there.members() {
        assert!(here.member(&member.key).is_some(), "nobody may be dropped");
    }
}

#[test]
fn merging_is_the_same_whichever_side_does_it() {
    let (a, _) = Roll::from_halves(&admission(&identity(1), &identity(2), 10));
    let (b, _) = Roll::from_halves(&admission(&identity(3), &identity(4), 30));
    let (mut left, mut right) = (a.clone(), b.clone());
    left.merge(&b);
    right.merge(&a);
    assert_eq!(left, right);
}

#[test]
fn two_sponsors_in_one_epoch_are_settled_the_same_way_on_both_sides() {
    // The case the tie-break exists for. Without it the merge is not commutative
    // and one member has two different sponsors depending on who merged whom.
    let shared = identity(9);
    let (a, _) = Roll::from_halves(&admission(&identity(1), &shared, 50));
    let (b, _) = Roll::from_halves(&admission(&identity(2), &shared, 50));
    let (mut left, mut right) = (a.clone(), b.clone());
    left.merge(&b);
    right.merge(&a);
    assert_eq!(left, right);
    assert_eq!(
        left.member(&shared.public_key())
            .expect("on the roll")
            .sponsor,
        right
            .member(&shared.public_key())
            .expect("on the roll")
            .sponsor
    );
}

#[test]
fn merging_keeps_the_earlier_admission_for_a_member_both_sides_know() {
    let shared = identity(9);
    let (mut late, _) = Roll::from_halves(&admission(&identity(1), &shared, 500));
    let (early, _) = Roll::from_halves(&admission(&identity(2), &shared, 100));
    late.merge(&early);
    assert_eq!(
        late.member(&shared.public_key())
            .expect("on the roll")
            .received_in,
        Epoch(100)
    );
}

#[test]
fn the_roll_is_the_shape_the_draw_wants() {
    let (roll, _) = Roll::from_halves(&{
        let mut f = admission(&identity(1), &identity(2), 10);
        f.extend(admission(&identity(1), &identity(3), 10));
        f
    });
    let keys = roll.keys();
    assert_eq!(keys.len(), 2);
    assert!(keys.contains(&identity(2).public_key()));
    assert_eq!(
        crate::draw::verifier_count(Epoch(0), &identity(2).public_key(), &roll.pool()),
        1
    );
}

#[test]
fn the_founder_is_the_giver_nobody_gave_to_whatever_order_the_records_came_in() {
    // Founder 1 hands to 2, 2 hands to 3. Member 2 gave the file on and is still a
    // member; only 1 is a founder. And a node that heard of 2 → 3 before 1 → 2
    // ends up knowing exactly the same.
    let mut frames = admission(&identity(1), &identity(2), 10);
    frames.extend(admission(&identity(2), &identity(3), 11));
    let reversed: Vec<_> = frames.iter().rev().cloned().collect();
    let (a, _) = Roll::from_halves(&frames);
    let (b, _) = Roll::from_halves(&reversed);
    assert_eq!(a, b);
    assert_eq!(
        a.founders(),
        [identity(1).public_key()].into_iter().collect()
    );
    let pool = a.pool();
    assert_eq!(pool.members(), &a.keys());
    assert_eq!(pool.founders(), &a.founders());
}

#[test]
fn a_giver_kept_by_no_members_admission_is_still_known_as_a_giver() {
    // 3 received the file from 1 first and from founder 2 later; the roll keeps the
    // earlier admission, and 2 is a founder all the same. Otherwise two nodes holding
    // the same admissions could disagree about who the founders are.
    let mut frames = admission(&identity(1), &identity(3), 10);
    frames.extend(admission(&identity(2), &identity(3), 20));
    let (roll, _) = Roll::from_halves(&frames);
    assert_eq!(
        roll.founders(),
        [identity(1).public_key(), identity(2).public_key()]
            .into_iter()
            .collect()
    );

    // And merging is still a union, in either direction.
    let (only_late, _) = Roll::from_halves(&admission(&identity(2), &identity(3), 20));
    let (only_early, _) = Roll::from_halves(&admission(&identity(1), &identity(3), 10));
    let (mut left, mut right) = (only_late.clone(), only_early.clone());
    left.merge(&only_early);
    right.merge(&only_late);
    assert_eq!(left, right);
    assert_eq!(left.founders(), roll.founders());
}

#[test]
fn the_same_admission_told_twice_costs_nothing_and_changes_nothing() {
    // Gossip hands a node what it already holds every round, which is the mechanism
    // working. Taking it again must not admit anybody twice, must not leave a half
    // waiting, and must not depend on how many times anybody passed it on.
    let both = admission(&identity(1), &identity(2), 100);
    let mut held = Admissions::new();
    for frame in &both {
        held.add(frame);
    }
    let once = held.read();
    for _ in 0..3 {
        for frame in &both {
            held.add(frame);
        }
    }
    assert_eq!(held.read(), once);
    assert_eq!(once.admitted, 1);
    assert_eq!(
        once.unpaired, 0,
        "a pair that completed is not still waiting"
    );
    let (whole, read) = Roll::from_halves(&both);
    assert_eq!(held.roll(), &whole);
    assert_eq!(once, read);
}

#[test]
fn a_half_that_arrives_long_after_its_other_side_still_pairs() {
    let (sponsor, newcomer) = (identity(1), identity(2));
    let both = admission(&sponsor, &newcomer, 100);
    let mut held = Admissions::new();
    held.add(&both[0]);
    for other in [
        admission(&identity(3), &identity(4), 50),
        admission(&identity(5), &identity(6), 60),
    ] {
        for frame in &other {
            held.add(frame);
        }
    }
    assert!(held.roll().member(&newcomer.public_key()).is_none());
    held.add(&both[1]);
    assert!(held.roll().member(&newcomer.public_key()).is_some());
    assert_eq!(held.read().admitted, 3);
    assert_eq!(held.read().unpaired, 0);
}
