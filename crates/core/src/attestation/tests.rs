use super::*;
use crate::challenge::{Answer, Challenge, open_answer, open_challenge};
use std::collections::BTreeSet;

fn identity(seed: u8) -> Identity {
    Identity::from_seed(&[seed; 32])
}

/// A roll big enough that three verifiers are drawn.
fn roll(members: &[&Identity]) -> Pool {
    members
        .iter()
        .map(|m| m.public_key())
        .collect::<BTreeSet<_>>()
        .into()
}

/// Everyone this test needs: a prover and eight possible verifiers.
fn cast() -> (Identity, Vec<Identity>, Pool) {
    let prover = identity(1);
    let others: Vec<_> = (2..10_u8).map(identity).collect();
    let mut all: Vec<&Identity> = others.iter().collect();
    all.push(&prover);
    let roll = roll(&all);
    (prover, others, roll)
}

/// The identity behind a drawn key.
fn drawn_identities<'a>(
    epoch: Epoch,
    prover: &Identity,
    roll: &Pool,
    pool: &'a [Identity],
) -> Vec<&'a Identity> {
    draw::verifiers_for(epoch, &prover.public_key(), roll)
        .into_iter()
        .map(|k| {
            pool.iter()
                .find(|i| i.public_key() == k)
                .expect("a drawn verifier is in the pool")
        })
        .collect()
}

/// One verifier's positive statement, sealed and reopened.
fn positive(verifier: &Identity, prover: &Identity, epoch: Epoch) -> SignedAttestation {
    let challenge = Challenge::new(verifier, prover.public_key(), epoch);
    let asked = open_challenge(&challenge.seal(verifier).expect("seals")).expect("opens");
    let answer_frame = Answer::to(&asked.challenge, prover, [0_u8; 32], 0)
        .seal(prover)
        .expect("seals");
    let frame = Attestation::answered(
        verifier,
        prover.public_key(),
        epoch,
        challenge.nonce,
        answer_frame,
    )
    .seal(verifier)
    .expect("seals");
    open(&frame).expect("opens")
}

/// One verifier's negative statement, sealed and reopened.
fn negative(verifier: &Identity, prover: &Identity, epoch: Epoch) -> SignedAttestation {
    let frame = Attestation::silent(verifier, prover.public_key(), epoch, [9_u8; 32])
        .seal(verifier)
        .expect("seals");
    open(&frame).expect("opens")
}

fn evidence<'a>(items: &[&'a SignedAttestation]) -> Evidence<'a> {
    Evidence {
        attestations: items.to_vec(),
        receipt: None,
    }
}

#[test]
fn the_frozen_values_are_the_agreed_ones() {
    assert_eq!(DOMAIN_WITNESS, b"333.v1.witnessed");
    assert_eq!(DOMAIN_WITNESS.len(), DOMAIN_LEN);
    assert_eq!(JUDGEMENT_DELAY_EPOCHS, 3);
}

#[test]
fn a_positive_carries_the_answer_and_is_checked_without_trusting_the_verifier() {
    let (prover, pool, _) = cast();
    let attested = positive(&pool[0], &prover, Epoch(7));
    assert!(attested.is_positive());
    let answer = attested.answer.as_ref().expect("carries the answer");
    assert_eq!(answer.prover, prover.node_id());
    assert_eq!(answer.answer.epoch, 7);
}

#[test]
fn a_verifier_cannot_attach_somebody_elses_answer() {
    // The outer signature is the verifier's and checks out; the answer inside is
    // for a different challenge. Believing the outer one would be believing the
    // verifier, which is the thing this refuses to do.
    let (prover, pool, _) = cast();
    let (verifier, other) = (&pool[0], &pool[1]);

    let elsewhere = Challenge::new(other, prover.public_key(), Epoch(7));
    let asked = open_challenge(&elsewhere.seal(other).expect("seals")).expect("opens");
    let answer_frame = Answer::to(&asked.challenge, &prover, [0_u8; 32], 0)
        .seal(&prover)
        .expect("seals");

    let frame = Attestation::answered(
        verifier,
        prover.public_key(),
        Epoch(7),
        [1_u8; 32],
        answer_frame,
    )
    .seal(verifier)
    .expect("seals");
    assert!(matches!(open(&frame), Err(Invalid::Mismatched(_))));
}

#[test]
fn one_positive_outweighs_every_negative() {
    let (prover, pool, roll) = cast();
    let epoch = Epoch(11);
    let drawn = drawn_identities(epoch, &prover, &roll, &pool);
    let good = positive(drawn[0], &prover, epoch);
    let bad: Vec<_> = drawn[1..]
        .iter()
        .map(|v| negative(v, &prover, epoch))
        .collect();
    let mut items = vec![&good];
    items.extend(bad.iter());
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &evidence(&items)),
        Attendance::Present
    );
}

#[test]
fn every_drawn_verifier_must_publish_a_negative_before_anyone_is_absent() {
    let (prover, pool, roll) = cast();
    let epoch = Epoch(11);
    let drawn = drawn_identities(epoch, &prover, &roll, &pool);
    let all: Vec<_> = drawn.iter().map(|v| negative(v, &prover, epoch)).collect();
    let refs: Vec<_> = all.iter().collect();
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &evidence(&refs)),
        Attendance::Absent
    );

    // Two of the three published; the third said nothing at all. Its silence is
    // not agreement, so the epoch leaves the count instead of convicting.
    let two: Vec<_> = refs[..2].to_vec();
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &evidence(&two)),
        Attendance::Excluded
    );
}

#[test]
fn one_verifier_saying_it_twice_is_still_one_verifier() {
    let (prover, pool, roll) = cast();
    let epoch = Epoch(11);
    let drawn = drawn_identities(epoch, &prover, &roll, &pool);
    let once = negative(drawn[0], &prover, epoch);
    let again = negative(drawn[0], &prover, epoch);
    let second = negative(drawn[1], &prover, epoch);
    assert_eq!(
        judge(
            epoch,
            &prover.public_key(),
            &roll,
            &evidence(&[&once, &again, &second])
        ),
        Attendance::Excluded
    );
}

#[test]
fn a_statement_from_a_verifier_that_was_not_drawn_is_ignored() {
    let (prover, pool, roll) = cast();
    let epoch = Epoch(11);
    let drawn_keys = draw::verifiers_for(epoch, &prover.public_key(), &roll);
    let uninvited = pool
        .iter()
        .find(|i| !drawn_keys.contains(&i.public_key()))
        .expect("somebody was not drawn");
    let claim = negative(uninvited, &prover, epoch);
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &evidence(&[&claim])),
        Attendance::Excluded
    );

    // ...and neither does a positive from them create a presence.
    let flattery = positive(uninvited, &prover, epoch);
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &evidence(&[&flattery])),
        Attendance::Excluded
    );
}

#[test]
fn a_receipt_withdraws_an_accusation_without_claiming_to_have_been_prompt() {
    // Three captured verifiers all publish silence. The node holds a challenge
    // one of them signed and its own answer to it, so the accusation cannot
    // stand — but nothing here shows the answer was in time, so it does not
    // become a presence either.
    let (prover, pool, roll) = cast();
    let epoch = Epoch(11);
    let drawn = drawn_identities(epoch, &prover, &roll, &pool);
    let all: Vec<_> = drawn.iter().map(|v| negative(v, &prover, epoch)).collect();
    let refs: Vec<_> = all.iter().collect();

    let challenge = Challenge::new(drawn[0], prover.public_key(), epoch);
    let asked = open_challenge(&challenge.seal(drawn[0]).expect("seals")).expect("opens");
    let answered = open_answer(
        &Answer::to(&asked.challenge, &prover, [0_u8; 32], 0)
            .seal(&prover)
            .expect("seals"),
    )
    .expect("opens");
    let receipt = Exchange::assemble(asked, answered).expect("assembles");

    let with_receipt = Evidence {
        attestations: refs.clone(),
        receipt: Some(&receipt),
    };
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &with_receipt),
        Attendance::Excluded
    );
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &evidence(&refs)),
        Attendance::Absent,
        "without the receipt the same evidence convicts"
    );
}

#[test]
fn a_node_nobody_could_be_drawn_for_is_never_absent() {
    let alone = identity(1);
    let roll: Pool = [alone.public_key()]
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into();
    assert_eq!(
        judge(Epoch(11), &alone.public_key(), &roll, &Evidence::default()),
        Attendance::Excluded
    );
}

#[test]
fn an_epoch_nobody_published_anything_about_leaves_the_count() {
    let (prover, _, roll) = cast();
    assert_eq!(
        judge(Epoch(11), &prover.public_key(), &roll, &Evidence::default()),
        Attendance::Excluded
    );
}

#[test]
fn statements_about_another_epoch_or_another_node_do_not_count_here() {
    let (prover, pool, roll) = cast();
    let epoch = Epoch(11);
    let drawn = drawn_identities(epoch, &prover, &roll, &pool);
    let elsewhen: Vec<_> = drawn
        .iter()
        .map(|v| negative(v, &prover, Epoch(12)))
        .collect();
    let refs: Vec<_> = elsewhen.iter().collect();
    assert_eq!(
        judge(epoch, &prover.public_key(), &roll, &evidence(&refs)),
        Attendance::Excluded
    );
}

#[test]
fn a_padded_or_tampered_attestation_does_not_open() {
    let (prover, pool, _) = cast();
    let mut frame = Attestation::silent(&pool[0], prover.public_key(), Epoch(1), [0_u8; 32])
        .seal(&pool[0])
        .expect("seals");
    frame.push(0);
    assert!(matches!(
        open(&frame),
        Err(Invalid::Frame(wire::Error::TrailingBytes { extra: 1 }))
    ));
}

/// The line as it stood when founders joined the draw: a prover, three other members,
/// and the founder, who is on no roll. Returned with every possible verifier, founder
/// last.
fn line() -> (Identity, Vec<Identity>, Pool) {
    let prover = identity(1);
    let verifiers: Vec<_> = [2, 3, 4, 33].into_iter().map(identity).collect();
    let members: BTreeSet<_> = verifiers[..3]
        .iter()
        .chain([&prover])
        .map(Identity::public_key)
        .collect();
    let founder = verifiers[3].public_key();
    let pool = Pool::new(members, &[founder].into_iter().collect());
    (prover, verifiers, pool)
}

/// The first epoch from `from` on in which `founder` is or is not drawn for `prover`.
fn first_epoch(
    from: Epoch,
    prover: &Identity,
    founder: &Identity,
    pool: &Pool,
    drawn: bool,
) -> Epoch {
    (from.0..from.0 + 100)
        .map(Epoch)
        .find(|e| draw::is_entitled(*e, &prover.public_key(), &founder.public_key(), pool) == drawn)
        .expect("the draw comes round")
}

const BEFORE: Epoch = Epoch(draw::FOUNDERS_DRAWN_FROM.0 - 1);
const AFTER_CHANGEOVER: Epoch = Epoch(draw::FOUNDERS_DRAWN_FROM.0 + draw::CHANGEOVER_EPOCHS);

#[test]
fn a_founders_answer_is_read_from_the_activation_epoch_and_not_before() {
    let (prover, verifiers, pool) = line();
    let founder = &verifiers[3];
    let early = positive(founder, &prover, BEFORE);
    assert_eq!(
        read(BEFORE, &prover.public_key(), &pool, &evidence(&[&early])).because,
        Because::NotAllSpoke,
        "not drawn yet, so not read"
    );
    for from in [draw::FOUNDERS_DRAWN_FROM, AFTER_CHANGEOVER] {
        let epoch = first_epoch(from, &prover, founder, &pool, true);
        let said = positive(founder, &prover, epoch);
        assert_eq!(
            read(epoch, &prover.public_key(), &pool, &evidence(&[&said])),
            Verdict {
                attendance: Attendance::Present,
                because: Because::Answered
            },
            "{epoch:?}"
        );
    }
}

#[test]
fn during_the_changeover_a_founders_silence_never_completes_an_absence() {
    // A prover still drawing from the roll alone turns the founder away, and the founder
    // can only say nothing came back. Until the changeover ends that leaves the epoch
    // out of the count; after it, the same three silences convict.
    let (prover, verifiers, pool) = line();
    let founder = &verifiers[3];
    for (from, expected) in [
        (draw::FOUNDERS_DRAWN_FROM, Because::NotAllSpoke),
        (AFTER_CHANGEOVER, Because::Denounced),
    ] {
        let epoch = first_epoch(from, &prover, founder, &pool, true);
        let drawn = drawn_identities(epoch, &prover, &pool, &verifiers);
        assert_eq!(drawn.len(), 3);
        let all: Vec<_> = drawn.iter().map(|v| negative(v, &prover, epoch)).collect();
        let refs: Vec<_> = all.iter().collect();
        assert_eq!(
            read(epoch, &prover.public_key(), &pool, &evidence(&refs)).because,
            expected,
            "{epoch:?}"
        );
    }

    // Members alone still convict in the changeover: their silences were never in doubt.
    let epoch = first_epoch(draw::FOUNDERS_DRAWN_FROM, &prover, founder, &pool, false);
    let drawn = drawn_identities(epoch, &prover, &pool, &verifiers);
    let all: Vec<_> = drawn.iter().map(|v| negative(v, &prover, epoch)).collect();
    let refs: Vec<_> = all.iter().collect();
    assert_eq!(
        judge(epoch, &prover.public_key(), &pool, &evidence(&refs)),
        Attendance::Absent
    );
}
