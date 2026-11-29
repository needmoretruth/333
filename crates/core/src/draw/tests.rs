use super::*;

/// A key that is nothing but its number, so failures name the member.
fn key(n: u8) -> [u8; 32] {
    let mut k = [0_u8; 32];
    k[0] = n;
    k
}

fn roll_of(n: u8) -> BTreeSet<[u8; 32]> {
    (0..n).map(key).collect()
}

/// The founder in every line below. Not a member of any roll here.
const FOUNDER: u8 = 200;

/// A roll of `n` and its founder, with member 0 having handed the file on as well.
fn line(n: u8) -> Pool {
    Pool::new(roll_of(n), &[key(FOUNDER), key(0)].into_iter().collect())
}

/// The roll of [`line`] with nobody else: what the draw took before the change.
fn roll_alone(n: u8) -> Pool {
    Pool::from(roll_of(n))
}

const A: Epoch = FOUNDERS_DRAWN_FROM;

const fn epoch_after(offset: u64) -> Epoch {
    Epoch(A.0 + offset)
}

const BEFORE: Epoch = Epoch(A.0 - 1);
const LAST_OF_CHANGEOVER: Epoch = epoch_after(CHANGEOVER_EPOCHS - 1);
const AFTER_CHANGEOVER: Epoch = epoch_after(CHANGEOVER_EPOCHS);

#[test]
fn the_frozen_values_are_the_agreed_ones() {
    assert_eq!(VERIFIERS_PER_EPOCH, 3);
    assert_eq!(DOMAIN_TICKET, b"333.v1.draw.tick");
    assert_eq!(DOMAIN_TICKET.len(), DOMAIN_LEN);
    assert_eq!(FOUNDERS_DRAWN_FROM, Epoch(89_888));
    assert_eq!(CHANGEOVER_EPOCHS, 333);
    // The time the documentation gives for it: 2026-11-29 14:24:00 UTC.
    assert_eq!(
        FOUNDERS_DRAWN_FROM.0 * crate::epoch::EPOCH_SECONDS,
        1_795_962_240
    );
}

#[test]
fn a_ticket_is_a_known_answer_and_not_a_recomputation_of_itself() {
    // Written as a literal so that a change to the domain, the field order or the
    // integer encoding fails here rather than silently splitting the network into
    // builds that draw different verifiers. The value was computed by a separate
    // implementation over the documented byte string
    // `"333.v1.draw.tick" || epoch:u64be || prover || candidate`, not read back
    // out of this code — a digest compared only against itself is not a test.
    let t = ticket(Epoch(89_516), &key(1), &key(2));
    assert_eq!(
        t.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "f63684702f67111d13202ee0d7a5617d4237d756298beb74a0453a41702f6444"
    );
}

#[test]
fn the_draw_moves_with_the_epoch_and_with_the_prover() {
    let roll = roll_alone(30);
    let a = verifiers_for(Epoch(1), &key(0), &roll);
    assert_ne!(a, verifiers_for(Epoch(2), &key(0), &roll));
    assert_ne!(a, verifiers_for(Epoch(1), &key(1), &roll));
}

#[test]
fn nobody_witnesses_themselves() {
    let pool = line(30);
    for epoch in [Epoch(7), A, AFTER_CHANGEOVER] {
        for prover in (0..30_u8).chain([FOUNDER]) {
            assert!(!verifiers_for(epoch, &key(prover), &pool).contains(&key(prover)));
        }
    }
}

#[test]
fn the_same_inputs_give_the_same_three_however_the_roll_was_built() {
    // The roll is a set, so insertion order cannot reach the result. Asserted
    // rather than assumed, because it is the property that lets two nodes agree.
    let forwards: BTreeSet<_> = (0..40_u8).map(key).collect();
    let backwards: BTreeSet<_> = (0..40_u8).rev().map(key).collect();
    assert_eq!(
        verifiers_for(Epoch(500), &key(3), &forwards.into()),
        verifiers_for(Epoch(500), &key(3), &backwards.into())
    );
}

#[test]
fn a_pool_that_differs_by_one_key_still_agrees_about_everyone_shared() {
    // The reason the roll is not hashed into the ticket. One node has heard of a
    // newcomer — or of a founder — and the other has not; every ticket they both
    // compute is equal, so their three can differ only by that one key.
    for epoch in [Epoch(11), A, AFTER_CHANGEOVER] {
        let small = roll_alone(20);
        let newcomer = Pool::from({
            let mut r = roll_of(20);
            r.insert(key(99));
            r
        });
        let founder = Pool::new(roll_of(20), &[key(FOUNDER)].into_iter().collect());
        for (larger, extra) in [(newcomer, key(99)), (founder, key(FOUNDER))] {
            for prover in 0..20_u8 {
                let a = verifiers_for(epoch, &key(prover), &small);
                let b = verifiers_for(epoch, &key(prover), &larger);
                let differing: Vec<_> = b.iter().filter(|v| !a.contains(v)).collect();
                assert!(
                    differing.is_empty() || differing == vec![&extra],
                    "epoch {epoch:?}, prover {prover}: {a:?} vs {b:?}"
                );
            }
        }
    }
}

#[test]
fn a_small_roll_gives_a_small_draw_and_is_never_padded_back_to_three() {
    // Two members means one verifier, not one repeated three times. A rule that
    // read "all three said nothing" must not be satisfiable by a roll of two.
    let two = roll_alone(2);
    assert_eq!(verifiers_for(Epoch(1), &key(0), &two), vec![key(1)]);
    assert_eq!(verifier_count(Epoch(1), &key(0), &two), 1);

    let three = roll_alone(3);
    assert_eq!(verifiers_for(Epoch(1), &key(0), &three).len(), 2);
    assert_eq!(verifier_count(Epoch(1), &key(0), &three), 2);

    let four = roll_alone(4);
    assert_eq!(verifiers_for(Epoch(1), &key(0), &four).len(), 3);
    assert_eq!(verifier_count(Epoch(1), &key(0), &four), 3);
}

#[test]
fn a_lone_member_has_no_verifiers_and_therefore_can_never_be_absent() {
    let alone = roll_alone(1);
    assert!(verifiers_for(Epoch(1), &key(0), &alone).is_empty());
    assert_eq!(verifier_count(Epoch(1), &key(0), &alone), 0);

    let empty = Pool::default();
    assert!(verifiers_for(Epoch(1), &key(0), &empty).is_empty());
    assert_eq!(verifier_count(Epoch(1), &key(0), &empty), 0);
}

#[test]
fn a_node_can_tell_whether_a_challenge_was_one_the_sender_was_entitled_to_send() {
    let roll = roll_alone(30);
    let drawn = verifiers_for(Epoch(42), &key(0), &roll);
    for verifier in &drawn {
        assert!(is_entitled(Epoch(42), &key(0), verifier, &roll));
    }
    let uninvited = (1..30_u8)
        .map(key)
        .find(|k| !drawn.contains(k))
        .expect("some member is not drawn");
    assert!(!is_entitled(Epoch(42), &key(0), &uninvited, &roll));
    // ...and the same key is entitled in some other epoch, so the refusal is
    // about this epoch rather than about that node.
    let ever = (0..100_u64).any(|e| is_entitled(Epoch(e), &key(0), &uninvited, &roll));
    assert!(ever, "a member should get a turn eventually");
}

#[test]
fn the_turns_spread_over_the_roll_rather_than_settling_on_a_few() {
    // Not a claim that the draw is uniform — only that it is not obviously stuck.
    // A draw that always picked the same three would pass every test above.
    let pool = line(30);
    let mut seen = BTreeSet::new();
    for e in 0..200_u64 {
        seen.extend(verifiers_for(epoch_after(e), &key(0), &pool));
    }
    assert_eq!(
        seen.len(),
        30,
        "every other member and the founder get a turn"
    );
}

#[test]
fn a_member_who_handed_the_file_on_is_still_a_member_and_not_a_founder() {
    let pool = line(5);
    assert!(pool.members().contains(&key(0)));
    assert_eq!(pool.founders(), &[key(FOUNDER)].into_iter().collect());
    assert_eq!(pool.everyone().count(), 6);
}

#[test]
fn before_the_activation_epoch_the_draw_is_the_rolls_alone() {
    let (pool, roll) = (line(10), roll_alone(10));
    for e in (A.0 - 60)..A.0 {
        for prover in 0..10_u8 {
            assert_eq!(
                verifiers_for(Epoch(e), &key(prover), &pool),
                verifiers_for(Epoch(e), &key(prover), &roll),
                "epoch {e}, prover {prover}"
            );
            assert!(!is_entitled(Epoch(e), &key(prover), &key(FOUNDER), &pool));
            assert!(!may_ask(Epoch(e), &key(prover), &key(FOUNDER), &pool));
        }
    }
    assert_eq!(verifier_count(BEFORE, &key(0), &line(3)), 2);
}

#[test]
fn from_the_activation_epoch_a_founder_holds_a_ticket_like_anybody() {
    // At the epoch, just after it, at the end of the changeover and long after: the
    // three smallest tickets over the roll and the founder, worked out by hand.
    let pool = line(10);
    let mut founder_drawn = 0_usize;
    for epoch in [
        A,
        epoch_after(1),
        LAST_OF_CHANGEOVER,
        AFTER_CHANGEOVER,
        epoch_after(10_000),
    ] {
        for prover in 0..10_u8 {
            let mut by_hand: Vec<_> = (0..10_u8)
                .chain([FOUNDER])
                .filter(|c| *c != prover)
                .map(|c| (ticket(epoch, &key(prover), &key(c)), key(c)))
                .collect();
            by_hand.sort_unstable();
            let expected: Vec<_> = by_hand.into_iter().take(3).map(|(_, c)| c).collect();
            let drawn = verifiers_for(epoch, &key(prover), &pool);
            assert_eq!(drawn, expected, "epoch {epoch:?}, prover {prover}");
            founder_drawn += usize::from(drawn.contains(&key(FOUNDER)));
        }
    }
    assert!(founder_drawn > 0, "a founder is drawn some of the time");
    assert_eq!(verifier_count(A, &key(0), &line(3)), 3);
}

#[test]
fn a_roll_of_two_and_its_founder_ask_each_other_from_the_activation_epoch() {
    // The smallest case: one verifier before, two after, and the second is the founder.
    let pool = Pool::new(roll_of(2), &[key(FOUNDER)].into_iter().collect());
    assert_eq!(verifiers_for(BEFORE, &key(0), &pool), vec![key(1)]);
    let after = verifiers_for(A, &key(0), &pool);
    assert_eq!(after.len(), 2);
    assert!(after.contains(&key(1)) && after.contains(&key(FOUNDER)));
}

#[test]
fn every_member_the_wider_draw_takes_the_roll_alone_would_have_taken_too() {
    // What lets `silence_binds` single out founders: adding candidates can only push
    // members out of the three, never pull a new member in.
    let (pool, roll) = (line(30), roll_alone(30));
    for e in 0..200_u64 {
        for prover in 0..30_u8 {
            let epoch = epoch_after(e);
            let old = verifiers_for(epoch, &key(prover), &roll);
            for member in verifiers_for(epoch, &key(prover), &pool) {
                assert!(member == key(FOUNDER) || old.contains(&member));
            }
        }
    }
}

/// An epoch from `from` on in which the founder pushed a member out of `prover`'s three,
/// and that member.
fn displaced(pool: &Pool, roll: &Pool, from: Epoch) -> (Epoch, [u8; 32], [u8; 32]) {
    (from.0..from.0 + 500)
        .map(Epoch)
        .flat_map(|epoch| (0..10_u8).map(move |prover| (epoch, key(prover))))
        .find_map(|(epoch, prover)| {
            let new = verifiers_for(epoch, &prover, pool);
            verifiers_for(epoch, &prover, roll)
                .into_iter()
                .find(|member| !new.contains(member))
                .map(|member| (epoch, prover, member))
        })
        .expect("the founder displaces somebody sooner or later")
}

#[test]
fn during_the_changeover_a_prover_answers_whoever_either_rule_draws() {
    // A verifier still on the earlier build asks the member the founder displaced.
    // Turning it away would leave a silence that only the change of rule made.
    let (pool, roll) = (line(10), roll_alone(10));
    let (epoch, prover, member) = displaced(&pool, &roll, A);
    assert!(epoch.0 - A.0 < CHANGEOVER_EPOCHS);
    assert!(
        !is_entitled(epoch, &prover, &member, &pool),
        "not drawn now"
    );
    assert!(
        may_ask(epoch, &prover, &member, &pool),
        "but still answered"
    );
    for verifier in verifiers_for(epoch, &prover, &pool) {
        assert!(may_ask(epoch, &prover, &verifier, &pool));
    }

    // Once the changeover is over, only the rule in force.
    let (epoch, prover, member) = displaced(&pool, &roll, AFTER_CHANGEOVER);
    assert!(!may_ask(epoch, &prover, &member, &pool));

    // And never anybody neither rule drew.
    let stranger = (0..10_u8)
        .map(key)
        .find(|k| {
            *k != prover
                && !verifiers_for(epoch, &prover, &pool).contains(k)
                && !verifiers_for(epoch, &prover, &roll).contains(k)
        })
        .expect("somebody is drawn by neither");
    assert!(!may_ask(epoch, &prover, &stranger, &pool));
}

#[test]
fn a_founders_silence_counts_only_once_the_changeover_is_over() {
    let pool = line(5);
    for epoch in [A, epoch_after(1), LAST_OF_CHANGEOVER] {
        assert!(!silence_binds(epoch, &key(FOUNDER), &pool), "{epoch:?}");
    }
    for epoch in [AFTER_CHANGEOVER, epoch_after(10_000)] {
        assert!(silence_binds(epoch, &key(FOUNDER), &pool), "{epoch:?}");
    }
    // A member's silence always counted and still does.
    for epoch in [Epoch(1), BEFORE, A, LAST_OF_CHANGEOVER, AFTER_CHANGEOVER] {
        for member in 0..5_u8 {
            assert!(silence_binds(epoch, &key(member), &pool));
        }
    }
}
