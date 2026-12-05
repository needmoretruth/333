#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use super::*;
use alloc::vec;
use n333_seal::rand_core::{CryptoRng, Error as RandError, RngCore};
use n333_seal::{StaticKey, named};
use std::sync::atomic::{AtomicU64, Ordering};

const NOW: u64 = 1_800_000_000;
const ADDR: &str = "10.33.0.11:3333";

static DRAWN: AtomicU64 = AtomicU64::new(1);

/// Counted randomness: every instance draws further along one sequence, so no
/// two handshakes share a key, as with the chip's generator.
#[derive(Clone, Default)]
pub(crate) struct TestRng;

impl RngCore for TestRng {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0; 4];
        self.fill_bytes(&mut b);
        u32::from_le_bytes(b)
    }

    fn next_u64(&mut self) -> u64 {
        let mut b = [0; 8];
        self.fill_bytes(&mut b);
        u64::from_le_bytes(b)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(32) {
            let n = DRAWN.fetch_add(1, Ordering::Relaxed);
            let h = n333_crypto::hash(b"zero.test-rng", &n.to_be_bytes());
            chunk.copy_from_slice(&h[..chunk.len()]);
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RandError> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl CryptoRng for TestRng {}

fn frames_of(mut bytes: &[u8]) -> Vec<Frame> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let n = frame_length(*bytes.first_chunk::<4>().unwrap()).unwrap();
        out.push(Frame::from_bytes(bytes[4..4 + n].to_vec()).unwrap());
        bytes = &bytes[4 + n..];
    }
    out
}

/// The answering half, as `333-nano` runs it (run-std's `seal_in`).
struct Node {
    key: StaticKey,
    given: Vec<Ticket>,
    hs: Option<Handshake<TestRng>>,
    session: Option<Session>,
    /// Answer the first message with a Hello instead: a node that does not seal.
    plain: bool,
}

impl Node {
    fn new() -> Self {
        Self { key: StaticKey::from_secret([9; 32]), given: Vec::new(), hs: None, session: None, plain: false }
    }

    fn take(&mut self, f: Frame) -> Vec<u8> {
        if self.plain {
            return frame(Kind::Hello, vec![1, 2, 3]);
        }
        if f.kind == Kind::Resume.number() {
            let id = named(&f.body).unwrap();
            let Some(i) = self.given.iter().position(|t| t.id == id) else { return frame(Kind::Resume, Vec::new()) };
            let t = self.given.remove(i);
            let (m2, s) = Resume::<TestRng>::answer(&t, &f.body).unwrap();
            self.given.push(s.ticket.clone());
            self.session = Some(s);
            return frame(Kind::Resume, m2);
        }
        assert_eq!(f.kind, Kind::Seal.number());
        if self.hs.is_none() {
            self.hs = Some(Handshake::answer(&self.key).unwrap());
        }
        let hs = self.hs.as_mut().unwrap();
        hs.take(&f.body).unwrap();
        let mut out = Vec::new();
        while let Some(m) = hs.outgoing().unwrap() {
            out.extend(frame(Kind::Seal, m));
        }
        if hs.is_finished() {
            let s = self.hs.take().unwrap().finish().unwrap();
            self.given.push(s.ticket.clone());
            // A frame right behind the last handshake message, in the same bytes.
            out.extend(self.session_seal(s, &frame(Kind::Hello, vec![4, 5])));
        }
        out
    }

    fn session_seal(&mut self, mut s: Session, plain: &[u8]) -> Vec<u8> {
        let chunk = s.sealer.seal(plain).unwrap();
        self.session = Some(s);
        chunk
    }
}

/// Dials `node` until the link is ready or ends; the pieces it read.
fn dial(link: &mut Link<TestRng>, node: &mut Node, tickets: &mut Tickets) -> Result<(Option<PublicKey>, Vec<Piece>), End> {
    let mut p = link.opened(tickets, NOW)?;
    let mut pieces = Vec::new();
    for _ in 0..8 {
        if let Some(key) = p.ready {
            return Ok((key, pieces));
        }
        let reply: Vec<u8> = frames_of(&p.send).into_iter().flat_map(|f| node.take(f)).collect();
        p = link.data(&reply, &mut pieces, tickets)?;
    }
    panic!("the handshake did not end");
}

#[test]
fn a_board_seals_to_the_key_the_record_names_and_frames_pass_both_ways() {
    let (mut node, mut tickets) = (Node::new(), Tickets::default());
    let key = node.key.public();
    let mut link = Link::<TestRng>::new(ADDR.into(), Seal::Key(key));
    let (shown, pieces) = dial(&mut link, &mut node, &mut tickets).unwrap();
    assert_eq!(shown, Some(key));
    assert!(link.ready() && link.sealed() && !link.resumed);
    assert_eq!(pieces, vec![Piece::Frame(Frame { kind: Kind::Hello.number(), body: vec![4, 5] })], "the frame behind the last message");
    // The board's frames reach the node sealed, and open there.
    let hello = frame(Kind::Hello, vec![7; 40]);
    let sealed = link.wrap(hello.clone()).unwrap();
    assert!(!sealed.windows(hello.len()).any(|w| w == hello), "the frame is not readable on the way");
    let mut s = node.session.take().unwrap();
    assert_eq!(s.opener.open(&sealed[2..]).unwrap(), hello);
    // And the node's reach the board in pieces of any size.
    let chunk = s.sealer.seal(&frame(Kind::Hello, vec![8; 300])).unwrap();
    let mut got = Vec::new();
    for part in chunk.chunks(7) {
        link.data(part, &mut got, &mut tickets).unwrap();
    }
    assert_eq!(got, vec![Piece::Frame(Frame { kind: Kind::Hello.number(), body: vec![8; 300] })]);
    assert_eq!(tickets.len(), 1, "the connection left a ticket");
}

#[test]
fn a_node_showing_another_key_than_its_record_is_dropped() {
    let (mut node, mut tickets) = (Node::new(), Tickets::default());
    let mut link = Link::<TestRng>::new(ADDR.into(), Seal::Key([7; 32]));
    assert_eq!(dial(&mut link, &mut node, &mut tickets).err(), Some(End::Broken));
    assert!(tickets.is_empty());
}

#[test]
fn the_next_connection_resumes_and_a_restarted_node_gets_a_full_handshake() {
    let (mut node, mut tickets) = (Node::new(), Tickets::default());
    let key = node.key.public();
    dial(&mut Link::new(ADDR.into(), Seal::Unknown), &mut node, &mut tickets).unwrap();
    let mut again = Link::<TestRng>::new(ADDR.into(), Seal::Key(key));
    assert_eq!(dial(&mut again, &mut node, &mut tickets).unwrap().0, Some(key));
    assert!(again.resumed, "the second connection resumed");
    assert_eq!(tickets.len(), 1, "it left the next ticket");
    let mut tickets_now = tickets;
    // The node restarted and holds no ticket: the board falls back to a full
    // handshake, which must show the key the ticket was made with.
    node.given.clear();
    let mut after = Link::<TestRng>::new(ADDR.into(), Seal::Unknown);
    assert_eq!(dial(&mut after, &mut node, &mut tickets_now).unwrap().0, Some(key));
    assert!(!after.resumed);
    // A ticket lapses a week after its full handshake.
    let mut late = Link::<TestRng>::new(ADDR.into(), Seal::Unknown);
    let p = late.opened(&mut tickets_now, NOW + LIFETIME + 1).unwrap();
    assert_eq!(frames_of(&p.send)[0].kind, Kind::Seal.number(), "a lapsed ticket is not used");
}

#[test]
fn a_node_that_does_not_seal_says_so_and_plain_is_ready_at_once() {
    let (mut node, mut tickets) = (Node::new(), Tickets::default());
    node.plain = true;
    let mut link = Link::<TestRng>::new(ADDR.into(), Seal::Unknown);
    assert_eq!(dial(&mut link, &mut node, &mut tickets).err(), Some(End::NotSealed));
    let mut plain = Link::<TestRng>::new(ADDR.into(), Seal::Plain);
    assert_eq!(plain.opened(&mut tickets, NOW).unwrap(), Progress { send: Vec::new(), ready: Some(None) });
    assert_eq!(plain.wrap(vec![1, 2]).unwrap(), vec![1, 2]);
}

#[test]
fn a_handshake_that_hangs_is_given_up() {
    let mut tickets = Tickets::default();
    let mut link = Link::<TestRng>::new(ADDR.into(), Seal::Unknown);
    assert!(!link.stuck(NOW), "not before the transport opened it");
    link.opened(&mut tickets, NOW).unwrap();
    assert!(link.unanswered() && !link.stuck(NOW + HANDSHAKE_TIME));
    assert!(link.stuck(NOW + HANDSHAKE_TIME + 1));
    link.excuse(40);
    assert!(!link.stuck(NOW + HANDSHAKE_TIME + 40));
    assert!(link.stuck(NOW + HANDSHAKE_TIME + 41));
}
