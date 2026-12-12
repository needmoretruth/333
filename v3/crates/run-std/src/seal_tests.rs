#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use super::*;
use crate::net::{self, Budget, Out};
use crate::node::Input;
use tokio::net::TcpListener;
use tokio::sync::mpsc::unbounded_channel;

fn sealing(mode: Encrypt, k: u8) -> Sealing {
    Sealing::new(mode, StaticKey::from_secret([k; 32]))
}

/// A listener that answers each connection the way `sealing` says.
async fn answering(s: Sealing) -> (String, tokio::task::JoinHandle<Vec<Option<Link>>>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let task = tokio::spawn(async move {
        let mut out = Vec::new();
        while let Ok(Ok((stream, _))) = tokio::time::timeout(Duration::from_millis(500), l.accept()).await {
            out.push(answer(stream, &s).await);
        }
        out
    });
    (addr, task)
}

/// A node of a build before sealing (or in mode "off"): a first frame that is
/// not a Hello gets a Bye and the end; a Hello is kept.
async fn old_node() -> (String, tokio::task::JoinHandle<Vec<u16>>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let task = tokio::spawn(async move {
        let mut firsts = Vec::new();
        while let Ok(Ok((mut s, _))) = tokio::time::timeout(Duration::from_millis(500), l.accept()).await {
            let f = read_frame(&mut s, FIRST_MAX).await.unwrap();
            firsts.push(f.kind);
            if f.kind != Kind::Hello.number() {
                s.write_all(&Frame { kind: Kind::Bye.number(), body: vec![0] }.to_bytes()).await.unwrap();
            }
        }
        firsts
    });
    (addr, task)
}

fn hello() -> Vec<u8> {
    Frame { kind: Kind::Hello.number(), body: vec![1, 2, 3] }.to_bytes()
}

#[tokio::test(flavor = "current_thread")]
async fn a_known_key_seals_and_a_wrong_one_ends_it() {
    let (addr, task) = answering(sealing(Encrypt::On, 1)).await;
    let right = StaticKey::from_secret([1; 32]).public();
    let link = dial(Via::Direct, &addr, Seal::Key(right), &sealing(Encrypt::On, 2)).await.unwrap();
    assert_eq!(link.session.as_ref().unwrap().peer, Some(right));
    assert!(dial(Via::Direct, &addr, Seal::Key([9; 32]), &sealing(Encrypt::On, 2)).await.is_none(), "wrong key");
    let answered = task.await.unwrap();
    assert!(answered[0].as_ref().unwrap().session.is_some());
    assert!(answered[1].is_none());
}

/// The second connection to a node resumes in two short messages; a ticket the
/// node does not hold (it restarted) costs a full handshake on the same connection,
/// which must still show the key the ticket was made with.
#[tokio::test(flavor = "current_thread")]
async fn a_second_connection_resumes_and_an_unknown_ticket_falls_back() {
    let (addr, task) = answering(sealing(Encrypt::On, 1)).await;
    let right = StaticKey::from_secret([1; 32]).public();
    let d = sealing(Encrypt::On, 2);
    let first = dial(Via::Direct, &addr, Seal::Unknown, &d).await.unwrap();
    assert!(!first.resumed && first.session.is_some());
    let second = dial(Via::Direct, &addr, Seal::Key(right), &d).await.unwrap();
    assert!(second.resumed, "a held ticket resumes");
    assert_eq!(second.session.as_ref().unwrap().peer, Some(right));
    let third = dial(Via::Direct, &addr, Seal::Key(right), &d).await.unwrap();
    assert!(third.resumed, "the resumption left the next ticket");
    assert_eq!(d.ticket_sizes().0, 1);
    let answered = task.await.unwrap();
    let resumed: Vec<bool> = answered.iter().map(|l| l.as_ref().unwrap().resumed).collect();
    assert_eq!(resumed, [false, true, true]);

    let (addr, task) = answering(sealing(Encrypt::On, 1)).await;
    let made_up = Held { ticket: n333_seal::vector::ticket(9), peer: right, until: u64::MAX };
    d.tickets().unwrap().keep(&addr, made_up.clone());
    let link = dial(Via::Direct, &addr, Seal::Unknown, &d).await.unwrap();
    assert!(!link.resumed && link.session.as_ref().unwrap().peer == Some(right), "a full handshake after the refusal");
    d.tickets().unwrap().keep(&addr, Held { peer: [9; 32], ..made_up });
    assert!(dial(Via::Direct, &addr, Seal::Unknown, &d).await.is_none(), "the node must show the key the ticket was made with");
    drop(task);
}

#[tokio::test(flavor = "current_thread")]
async fn mode_on_falls_back_to_plain_only_for_a_node_nothing_named_a_key_for() {
    let (addr, task) = old_node().await;
    let link = dial(Via::Direct, &addr, Seal::Unknown, &sealing(Encrypt::On, 2)).await.unwrap();
    assert!(link.session.is_none(), "plain after the refusal");
    let mut s = link.stream;
    s.write_all(&hello()).await.unwrap();
    assert!(dial(Via::Direct, &addr, Seal::Key([1; 32]), &sealing(Encrypt::On, 2)).await.is_none(), "a named key never falls back");
    drop(s);
    let firsts = task.await.unwrap();
    assert_eq!(firsts, [Kind::Seal.number(), Kind::Hello.number(), Kind::Seal.number()]);
}

#[tokio::test(flavor = "current_thread")]
async fn mode_only_never_opens_a_plain_connection() {
    let (addr, task) = old_node().await;
    let only = sealing(Encrypt::Only, 2);
    assert!(dial(Via::Direct, &addr, Seal::Unknown, &only).await.is_none());
    assert!(dial(Via::Direct, &addr, Seal::Plain, &only).await.is_none());
    assert_eq!(task.await.unwrap(), [Kind::Seal.number()], "one sealed try, no plain one, nothing for Plain");
    // Answering: a Hello first is refused in mode "only", taken in mode "on".
    for (mode, kept) in [(Encrypt::Only, false), (Encrypt::On, true)] {
        let (addr, task) = answering(sealing(mode, 1)).await;
        let mut s = TcpStream::connect(&addr).await.unwrap();
        s.write_all(&hello()).await.unwrap();
        let got = task.await.unwrap();
        assert_eq!(got[0].is_some(), kept, "{mode:?}");
        if let Some(l) = &got[0] {
            assert_eq!(l.first.as_ref().unwrap().kind, Kind::Hello.number());
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn mode_off_is_plain_both_ways() {
    let (addr, task) = answering(sealing(Encrypt::Off, 1)).await;
    let link = dial(Via::Direct, &addr, Seal::Key([1; 32]), &sealing(Encrypt::Off, 2)).await.unwrap();
    assert!(link.session.is_none());
    let got = task.await.unwrap();
    assert!(got[0].as_ref().unwrap().session.is_none() && got[0].as_ref().unwrap().first.is_none());
}

/// Two connection tasks over a sealed link carry frames; a changed byte on the
/// way ends the connection.
#[tokio::test(flavor = "current_thread")]
async fn frames_cross_a_sealed_link_and_a_changed_byte_closes_it() {
    let (addr, task) = answering(sealing(Encrypt::On, 1)).await;
    let d = dial(Via::Direct, &addr, Seal::Unknown, &sealing(Encrypt::On, 2)).await.unwrap();
    let r = task.await.unwrap().pop().flatten().unwrap();
    let (tx, mut rx) = unbounded_channel();
    let budget = Budget::new();
    let send = net::attach(1, d, &tx, &budget);
    let _keep = net::attach(2, r, &tx, &budget);
    let big = Frame { kind: Kind::Items.number(), body: vec![7; 150_000] };
    send.send(Out::Bytes([hello(), big.to_bytes()].concat(), 0)).unwrap();
    let mut kinds = Vec::new();
    while kinds.len() < 2 {
        if let Some(Input::Frame(2, f, _)) = rx.recv().await {
            kinds.push((f.kind, f.body.len()));
        }
    }
    assert_eq!(kinds, [(Kind::Hello.number(), 3), (Kind::Items.number(), 150_000)]);

    // The same through a relay that flips one byte of the first chunk after the
    // handshake (the dialler's messages 1 and 3 are 32 and 1,216 bytes, framed).
    let (addr, task) = answering(sealing(Encrypt::On, 1)).await;
    let relay = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let via = relay.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let (mut a, _) = relay.accept().await.unwrap();
        let mut b = TcpStream::connect(&addr).await.unwrap();
        let (mut seen, mut up, mut down) = (0usize, [0u8; 4096], [0u8; 4096]);
        loop {
            tokio::select! {
                n = a.read(&mut up) => { let n = n.unwrap(); if n == 0 { break; } seen += n; if seen > (6 + 32) + (6 + 1216) { up[n - 1] ^= 1; } b.write_all(&up[..n]).await.unwrap(); }
                n = b.read(&mut down) => { let n = n.unwrap(); if n == 0 { break; } a.write_all(&down[..n]).await.unwrap(); }
            }
        }
    });
    let d = dial(Via::Direct, &via, Seal::Unknown, &sealing(Encrypt::On, 2)).await.unwrap();
    let r = task.await.unwrap().pop().flatten().unwrap();
    let (tx, mut rx) = unbounded_channel();
    let send = net::attach(3, d, &tx, &budget);
    let _keep = net::attach(4, r, &tx, &budget);
    send.send(Out::Bytes(hello(), 0)).unwrap();
    loop {
        match rx.recv().await.unwrap() {
            Input::Frame(4, ..) => panic!("a changed chunk was taken"),
            Input::Closed(4) => break,
            _ => {}
        }
    }
}
