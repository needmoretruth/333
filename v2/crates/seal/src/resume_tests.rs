use super::*;
use crate::handshake::tests::Fresh;
use crate::handshake::{Handshake, StaticKey};

/// A full handshake between a dialler and a node showing static key 7.
fn full() -> (Session, Session) {
    let k = StaticKey::from_secret([7; 32]);
    let mut d = Handshake::<Fresh>::dial(Some(k.public())).unwrap();
    let mut r = Handshake::<Fresh>::answer(&k).unwrap();
    for n in 0..4 {
        let (from, to) = if n % 2 == 0 { (&mut d, &mut r) } else { (&mut r, &mut d) };
        let m = from.outgoing().unwrap().unwrap();
        to.take(&m).unwrap();
    }
    (d.finish().unwrap(), r.finish().unwrap())
}

/// Resumes with the two sides' tickets; the messages and both sessions.
fn resume(dt: &Ticket, rt: &Ticket, peer: PublicKey) -> Result<([Vec<u8>; 2], Session, Session), Error> {
    let (d, m1) = Resume::<Fresh>::dial(dt, peer)?;
    let (m2, r) = Resume::<Fresh>::answer(rt, &m1)?;
    let d = d.finish(&m2)?;
    Ok(([m1, m2], d, r))
}

#[test]
fn a_full_handshake_leaves_both_sides_the_same_ticket() {
    let (d, r) = full();
    assert_eq!(d.ticket.id, r.ticket.id);
    assert_ne!(d.ticket.id, [0; TICKET_ID]);
}

#[test]
fn a_resumption_gives_both_sides_the_same_keys_in_112_bytes() {
    let (d, r) = full();
    let peer = d.peer.unwrap();
    let ([m1, m2], mut d2, mut r2) = resume(&d.ticket, &r.ticket, peer).unwrap();
    assert_eq!((m1.len(), m2.len()), (TICKET_ID + 48, 48));
    assert_eq!(named(&m1), Some(d.ticket.id));
    assert_eq!(d2.hash, r2.hash);
    assert_eq!(d2.peer, Some(peer), "the dialler still knows whom it sealed with");
    let chunk = d2.sealer.seal(b"333").unwrap();
    assert_eq!(r2.opener.open(&chunk[2..]).unwrap(), b"333");
    let chunk = r2.sealer.seal(b"back").unwrap();
    assert_eq!(d2.opener.open(&chunk[2..]).unwrap(), b"back");
}

#[test]
fn each_resumption_leaves_a_new_ticket_and_new_keys() {
    let (d, r) = full();
    let peer = d.peer.unwrap();
    let (_, d2, r2) = resume(&d.ticket, &r.ticket, peer).unwrap();
    assert_eq!(d2.ticket.id, r2.ticket.id);
    assert_ne!(d2.ticket.id, d.ticket.id, "a ticket opens one connection");
    let (_, d3, r3) = resume(&d2.ticket, &r2.ticket, peer).unwrap();
    assert_eq!(d3.hash, r3.hash);
    assert_ne!(d3.ticket.id, d2.ticket.id);
    // The same ticket used twice (a replayed first message) still gives other keys:
    // the answering side's ephemeral key is new.
    let (_, again, _) = resume(&d.ticket, &r.ticket, peer).unwrap();
    assert_ne!(again.hash, d2.hash);
}

#[test]
fn a_ticket_of_another_handshake_does_not_open() {
    let (d, _) = full();
    let (_, other) = full();
    // Same id, another key: as if a node on the path made up a ticket for that id.
    let forged = Ticket { id: d.ticket.id, key: other.ticket.key.clone() };
    assert!(resume(&d.ticket, &forged, [7; 32]).is_err());
    // An answering node holding another ticket refuses a first message naming this one.
    assert!(Resume::<Fresh>::answer(&other.ticket, &Resume::<Fresh>::dial(&d.ticket, [7; 32]).unwrap().1).is_err());
}

#[test]
fn any_changed_byte_of_either_message_ends_the_resumption() {
    let (d, r) = full();
    let (_, m1) = Resume::<Fresh>::dial(&d.ticket, [7; 32]).unwrap();
    for at in TICKET_ID..m1.len() {
        let mut bad = m1.clone();
        bad[at] ^= 1;
        assert!(Resume::<Fresh>::answer(&r.ticket, &bad).is_err(), "message 1, byte {at}");
    }
    for at in 0..48 {
        let (dial, m1) = Resume::<Fresh>::dial(&d.ticket, [7; 32]).unwrap();
        let (mut m2, _) = Resume::<Fresh>::answer(&r.ticket, &m1).unwrap();
        m2[at] ^= 1;
        assert!(dial.finish(&m2).is_err(), "message 2, byte {at}");
    }
}
