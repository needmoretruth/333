use super::*;
use n333_core::attestation::{Evidence, judge};
use n333_core::presence::Attendance;
use std::collections::BTreeSet;
use tokio_util::compat::TokioAsyncReadCompatExt as _;

fn identity(seed: u8) -> Identity {
    Identity::from_seed(&[seed; 32])
}

/// A roll of ten, and a verifier the draw actually chose for the prover.
fn cast(epoch: Epoch) -> (Identity, Identity, Pool) {
    let prover = identity(1);
    let pool: Vec<_> = (2..12_u8).map(identity).collect();
    let mut roll: BTreeSet<_> = pool.iter().map(Identity::public_key).collect();
    roll.insert(prover.public_key());
    let roll = Pool::from(roll);

    let drawn = draw::verifiers_for(epoch, &prover.public_key(), &roll);
    let verifier = pool
        .into_iter()
        .find(|i| drawn.contains(&i.public_key()))
        .expect("somebody was drawn");
    (prover, verifier, roll)
}

/// Run both sides of one round over a pipe.
async fn round(
    prover: Identity,
    verifier: Identity,
    roll: Pool,
    epoch: Epoch,
    head: Head,
) -> (Result<Witnessed, Error>, Result<Answered, Error>) {
    let (a, b) = tokio::io::duplex(64 * 1024);
    let (mut a, mut b) = (a.compat(), b.compat());
    let prover_key = prover.public_key();

    let answering = tokio::spawn(async move {
        let question = take_question(&mut b).await?.expect("a question arrives");
        answer(&mut b, &prover, epoch, head, &roll, question).await
    });
    let asked = ask(&mut a, &verifier, prover_key, epoch).await;
    (asked, answering.await.expect("task"))
}

#[tokio::test]
async fn one_round_leaves_both_sides_with_what_they_need() {
    let epoch = Epoch(89_516);
    let (prover, verifier, roll) = cast(epoch);
    let (prover_key, verifier_key) = (prover.public_key(), verifier.public_key());
    let head = Head {
        digest: [7_u8; 32],
        length: 42,
    };

    let (witnessed, answered) = round(prover, verifier, roll.clone(), epoch, head).await;
    let witnessed = witnessed.expect("the verifier finishes");
    let answered = answered.expect("the prover finishes");

    // The prover signed its own chain head back, which is the only thing outside
    // it that is ever committed to its record.
    assert_eq!(witnessed.exchange.answer.answer.chain_head, [7_u8; 32]);
    assert_eq!(witnessed.exchange.answer.answer.chain_len, 42);

    // The prover holds both the verifier's statement and its own receipt.
    let held = answered.attestation.expect("the statement was handed back");
    assert!(held.message.is_positive());
    assert_eq!(held.message.attestation.prover, prover_key);
    assert_eq!(held.message.attestation.verifier, verifier_key);
    assert_eq!(answered.receipt.epoch(), epoch);
    // Kept as the bytes that arrived, not as something re-encoded here.
    assert_eq!(held.frame, witnessed.attestation);

    // And a third party, holding only the published bytes, reads a presence.
    let published = attestation::open(&witnessed.attestation).expect("opens");
    assert_eq!(
        judge(
            epoch,
            &prover_key,
            &roll,
            &Evidence {
                attestations: vec![&published],
                receipt: None,
            }
        ),
        Attendance::Present
    );
}

#[tokio::test]
async fn a_node_that_was_not_drawn_is_refused() {
    // Otherwise one node could make this one sign as many statements as it liked
    // simply by asking over and over.
    let epoch = Epoch(11);
    let (prover, _, roll) = cast(epoch);
    let drawn = draw::verifiers_for(epoch, &prover.public_key(), &roll);
    let uninvited = (2..12_u8)
        .map(identity)
        .find(|i| !drawn.contains(&i.public_key()))
        .expect("somebody was not drawn");

    let (_, answered) = round(prover, uninvited, roll, epoch, Head::default()).await;
    assert!(matches!(answered, Err(Error::NotEntitled { epoch: 11 })));
}

#[tokio::test]
async fn the_same_verifier_is_refused_for_an_epoch_it_was_not_drawn_for() {
    // Entitlement is about this epoch, not about that node: the very verifier
    // that may ask now may not ask about a different epoch.
    let epoch = Epoch(11);
    let (prover, verifier, roll) = cast(epoch);
    let elsewhere = (0..500_u64)
        .map(Epoch)
        .find(|e| !draw::is_entitled(*e, &prover.public_key(), &verifier.public_key(), &roll))
        .expect("some epoch does not draw them");

    let (_, answered) = round(prover, verifier, roll, elsewhere, Head::default()).await;
    assert!(matches!(answered, Err(Error::NotEntitled { .. })));
}

#[tokio::test]
async fn a_verifier_that_reached_a_node_and_heard_nothing_says_so_and_it_binds() {
    // The path that makes the two-thirds rule able to bind on anybody at all. If
    // no negative is ever published, Attendance::Absent is unreachable and nobody
    // can lose standing by not being there.
    //
    // A roll of exactly four draws all three of the others, so every verifier here
    // is drawn and the judgement is not left to depend on the draw.
    let epoch = Epoch(89_516);
    let prover = identity(1);
    let key = prover.public_key();
    let others: Vec<Identity> = (2..=4).map(identity).collect();
    let roll = Pool::from(
        std::iter::once(key)
            .chain(others.iter().map(Identity::public_key))
            .collect::<BTreeSet<_>>(),
    );
    let drawn = draw::verifiers_for(epoch, &key, &roll);
    assert_eq!(drawn.len(), 3, "a roll of four draws the other three");

    let mut nothing = futures::io::Cursor::new(Vec::new());
    let mut sealed = Vec::new();
    for who in &others {
        let question = put(&mut nothing, who, key, epoch).await.expect("puts");
        sealed.push(question.unanswered(who).expect("seals"));
    }
    let opened: Vec<_> = sealed
        .iter()
        .map(|frame| attestation::open(frame).expect("opens"))
        .collect();
    for signed in &opened {
        assert!(!signed.is_positive(), "silence is not an answer");
        assert_eq!(signed.attestation.prover, key);
        assert_eq!(signed.attestation.epoch, epoch.0);
    }

    let evidence = Evidence {
        attestations: opened.iter().collect(),
        receipt: None,
    };
    assert_eq!(judge(epoch, &key, &roll, &evidence), Attendance::Absent);

    // And one of the three keeping quiet is enough to stop it, because a verifier
    // that published nothing said nothing.
    let two_of_three = Evidence {
        attestations: opened.iter().take(2).collect(),
        receipt: None,
    };
    assert_eq!(
        judge(epoch, &key, &roll, &two_of_three),
        Attendance::Excluded
    );
}

#[tokio::test]
async fn a_question_about_some_other_epoch_is_refused_however_it_was_drawn() {
    // Without this, the draw being computable for every epoch that will ever exist
    // means a node can be asked about next year and made to sign that it was awake
    // then. One epoch of slack, because boundaries pass mid-round on their own.
    let epoch = Epoch(89_516);
    let (prover, verifier, roll) = cast(epoch);

    // Two epochs away is refused before entitlement is even consulted.
    let (_, answered) = round_asking(prover, verifier, roll, epoch, Epoch(epoch.0 + 2)).await;
    assert!(matches!(
        answered,
        Err(Error::NotNow {
            asked,
            now
        }) if asked == epoch.0 + 2 && now == epoch.0
    ));
}

/// One round where the asker and the answerer disagree about what epoch it is.
async fn round_asking(
    prover: Identity,
    verifier: Identity,
    roll: Pool,
    prover_thinks: Epoch,
    asked_about: Epoch,
) -> (Result<Witnessed, Error>, Result<Answered, Error>) {
    let prover_key = prover.public_key();
    let (a, b) = tokio::io::duplex(64 * 1024);
    let (mut a, mut b) = (a.compat(), b.compat());
    let answering = tokio::spawn(async move {
        let question = take_question(&mut b).await?.expect("a question arrives");
        answer(
            &mut b,
            &prover,
            prover_thinks,
            Head::default(),
            &roll,
            question,
        )
        .await
    });
    let asked = ask(&mut a, &verifier, prover_key, asked_about).await;
    (asked, answering.await.expect("task"))
}

#[tokio::test]
async fn a_prover_whose_verifier_hangs_up_still_holds_its_receipt() {
    // The case the receipt exists for. No statement arrives, and the prover can
    // still show two signatures from two nodes.
    let epoch = Epoch(11);
    let (prover, verifier, roll) = cast(epoch);
    let prover_key = prover.public_key();

    let (a, b) = tokio::io::duplex(64 * 1024);
    let (mut a, mut b) = (a.compat(), b.compat());
    let answering = tokio::spawn(async move {
        let question = take_question(&mut b).await?.expect("a question arrives");
        answer(&mut b, &prover, epoch, Head::default(), &roll, question).await
    });

    let question = Challenge::new(&verifier, prover_key, epoch);
    frame::write_frame(&mut a, &question.seal(&verifier).expect("seals"))
        .await
        .expect("writes");
    let _ = frame::read_frame(&mut a).await.expect("reads the answer");
    drop(a);

    let answered = answering.await.expect("task").expect("the prover finishes");
    assert!(answered.attestation.is_none(), "nothing was handed back");
    assert_eq!(answered.receipt.epoch(), epoch);
    assert_eq!(answered.receipt.answer.answer.prover, prover_key);
}

/// The founder of every line below. On no roll.
fn founder() -> Identity {
    identity(33)
}

/// A prover, three other members, and the founder outside the roll.
fn line() -> Pool {
    let members: BTreeSet<_> = (1..=4).map(|seed| identity(seed).public_key()).collect();
    Pool::new(members, &[founder().public_key()].into_iter().collect())
}

/// The first epoch from `from` on in which the founder pushed a member out of the
/// prover's three, and that member.
fn displaced(pool: &Pool, from: Epoch) -> (Epoch, Identity) {
    let prover = identity(1).public_key();
    let roll_alone = Pool::from(pool.members().clone());
    (from.0..from.0 + 100)
        .map(Epoch)
        .find_map(|epoch| {
            let now = draw::verifiers_for(epoch, &prover, pool);
            let member = draw::verifiers_for(epoch, &prover, &roll_alone)
                .into_iter()
                .find(|member| !now.contains(member))?;
            let who = (2..=4).map(identity).find(|i| i.public_key() == member)?;
            Some((epoch, who))
        })
        .expect("the founder displaces somebody sooner or later")
}

#[tokio::test]
async fn the_founder_is_answered_from_the_activation_epoch_and_turned_away_before_it() {
    let pool = line();
    let prover = identity(1).public_key();
    let before = Epoch(draw::FOUNDERS_DRAWN_FROM.0 - 1);
    let (_, answered) = round(
        identity(1),
        founder(),
        pool.clone(),
        before,
        Head::default(),
    )
    .await;
    assert!(matches!(answered, Err(Error::NotEntitled { .. })));

    let epoch = (draw::FOUNDERS_DRAWN_FROM.0..)
        .map(Epoch)
        .find(|e| draw::is_entitled(*e, &prover, &founder().public_key(), &pool))
        .expect("the founder's turn comes");
    let (witnessed, answered) =
        round(identity(1), founder(), pool.clone(), epoch, Head::default()).await;
    let witnessed = witnessed.expect("the founder finishes");
    answered.expect("the prover answers the founder");
    let published = attestation::open(&witnessed.attestation).expect("opens");
    assert_eq!(
        judge(
            epoch,
            &prover,
            &pool,
            &Evidence {
                attestations: vec![&published],
                receipt: None,
            }
        ),
        Attendance::Present
    );
}

#[tokio::test]
async fn during_the_changeover_a_verifier_still_drawing_from_the_roll_alone_is_answered() {
    // It asks the member the founder displaced. Turning it away would leave a silence
    // on this node's record that only the change of rule made.
    let pool = line();
    let (epoch, member) = displaced(&pool, draw::FOUNDERS_DRAWN_FROM);
    assert!(epoch.0 - draw::FOUNDERS_DRAWN_FROM.0 < draw::CHANGEOVER_EPOCHS);
    let (witnessed, answered) =
        round(identity(1), member, pool.clone(), epoch, Head::default()).await;
    witnessed.expect("the old verifier finishes");
    answered.expect("and is answered");

    // Once the changeover is over, only the rule in force.
    let after = Epoch(draw::FOUNDERS_DRAWN_FROM.0 + draw::CHANGEOVER_EPOCHS);
    let (epoch, member) = displaced(&pool, after);
    let (_, answered) = round(identity(1), member, pool, epoch, Head::default()).await;
    assert!(matches!(answered, Err(Error::NotEntitled { .. })));
}
