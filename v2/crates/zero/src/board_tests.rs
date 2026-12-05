#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::cast_possible_truncation)]

use super::*;
use crate::ahead::SIGNED;
use crate::flash::MemFlash;
use crate::link::tests::TestRng;
use crate::settings::{Contact, Secret, Via, WATCH};
use alloc::string::ToString;
use alloc::vec;
use n333_crypto::{Error, PublicKey, SecretKey, Seed, domain, hash, hash_parts};
use n333_engine::{Journal, MemJournal};
use n333_msg::{Address, bound, seal};
use n333_wire::{Frame, encode};

/// The bytes of `333.txt`.
const FILE: [u8; 3] = [0x33; 3];
const NET: u32 = 64;
const START: u64 = 1_800_000_000;
const NODE: &str = "10.33.0.11:3333";

/// Keyed-hash signatures and counted randomness: a real signature takes a third
/// of a second, and the board's part here is what it does with records.
struct Fake(u64);

fn fake_sign(key: &PublicKey, dom: &[u8], body: &[u8]) -> Vec<u8> {
    hash_parts(b"zero.sign", &[&key.0, dom, body]).to_vec()
}

impl Platform for Fake {
    fn random(&mut self) -> [u8; 32] {
        self.0 += 1;
        hash(b"zero.random", &self.0.to_be_bytes())
    }

    fn sign(&mut self, key: &SecretKey, domain: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        (1, fake_sign(&key.public(), domain, body))
    }

    fn verify(&mut self, key: &PublicKey, domain: &[u8], body: &[u8], _: u8, signature: &[u8]) -> Result<(), Error> {
        (signature == fake_sign(key, domain, body)).then_some(()).ok_or(Error::Invalid)
    }
}

/// What the computer makes for a board: the identity, its chain checkpoints, and
/// its address records signed ahead from `epoch`.
struct Made {
    secret: Secret,
    id: Identity,
    marks: Vec<u8>,
    signed: Vec<Vec<u8>>,
}

fn make(epoch: u64, genesis: Identity, records: u64) -> Made {
    let seed = [42u8; 32];
    let (local, marks) = Local::create(Seed::from_bytes(seed), epoch, 5).unwrap();
    let key = SecretKey::derive(&Seed::from_bytes(seed), 0);
    let secret = Secret { seed, key: key.to_bytes().to_vec(), inception: local.inception.to_bytes().to_vec() };
    let dom = bound(domain::REC_ADDR, &genesis);
    let signed = (0..records)
        .map(|k| {
            let a = Address { rule: 1, epoch: epoch + k * AHEAD, inception: secret.inception.clone(), addr: None, key: None, only: false, offers: Vec::new() };
            encode(&seal(&a, |b| (1, fake_sign(&local.inception.key, &dom, b))))
        })
        .collect();
    Made { secret, id: local.id, marks, signed }
}

/// A board and one ordinary node on a virtual clock, the board's connections
/// carried in pieces of `piece` bytes as the cable carries them.
struct Lab {
    now: u64,
    node: Engine<MemJournal, Fake>,
    board: Board<MemFlash, Fake, TestRng>,
    /// Board connection to node connection, and back.
    links: BTreeMap<ConnId, ConnId>,
    piece: usize,
    log: Vec<String>,
}

impl Lab {
    fn new(piece: usize) -> (Self, Made) {
        let mut cfg = Config::new(NET, Some(NODE.into()), 5);
        cfg.key = None;
        let mut node = Engine::new(cfg, MemJournal::default(), Fake(1), START);
        let (local, marks) = Local::create(Seed::from_bytes([1; 32]), START / u64::from(NET), 5).unwrap();
        node.journal_mut().put(&Local::chain_key(&local.id, 0), &marks);
        let genesis = local.id;
        node.add_local(local);
        assert!(node.make_genesis(&FILE));
        let made = make(START / u64::from(NET), genesis, 3);
        let mut journal = FlashJournal::open(MemFlash::new(16));
        keep(&mut journal, &Local::chain_key(&made.id, 0), &made.marks).unwrap();
        for r in &made.signed {
            keep(&mut journal, SIGNED, r).unwrap();
        }
        let network = Network { net: NET, genesis: genesis.0, contacts: vec![Contact { addr: NODE.into(), id: genesis.0 }], via: Via::Cable, watch: WATCH };
        let board = Board::new(&network, identity(&made.secret).unwrap(), journal, Fake(9), START);
        (Self { now: START, node, board, links: BTreeMap::new(), piece, log: Vec::new() }, made)
    }

    fn node_conn(&self, board: ConnId) -> Option<ConnId> {
        self.links.get(&board).copied()
    }

    fn board_conn(&self, node: ConnId) -> Option<ConnId> {
        self.links.iter().find(|(_, n)| **n == node).map(|(b, _)| *b)
    }

    fn pump(&mut self) {
        loop {
            let mut any = false;
            while let Some(out) = self.board.next_out() {
                any = true;
                self.board_out(out);
            }
            for c in self.node.drain() {
                any = true;
                self.node_out(c);
            }
            if !any {
                return;
            }
        }
    }

    fn board_out(&mut self, out: Out) {
        match out {
            Out::Open { conn, addr } => {
                assert_eq!(addr, NODE);
                let n = self.node.accept();
                self.links.insert(conn, n);
                self.board.opened(conn);
            }
            Out::Send { conn, bytes } => {
                let n = self.node_conn(conn).unwrap();
                let mut rest = &bytes[..];
                while rest.len() >= 4 {
                    let len = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
                    self.node.received(n, &Frame::from_bytes(rest[4..4 + len].to_vec()).unwrap());
                    rest = &rest[4 + len..];
                }
                self.board.written(conn);
            }
            Out::Close(conn) => {
                if let Some(n) = self.links.remove(&conn) {
                    self.node.closed(n);
                }
            }
            Out::Log(line) => self.log.push(line),
        }
    }

    fn node_out(&mut self, c: Command) {
        match c {
            Command::Send { conn, bytes, .. } => {
                let Some(b) = self.board_conn(conn) else { return };
                for piece in bytes.chunks(self.piece) {
                    self.board.data(b, piece);
                }
                self.node.flushed(conn);
            }
            Command::Close { conn } => {
                if let Some(b) = self.board_conn(conn) {
                    self.links.remove(&b);
                    self.board.failed(b);
                }
                self.node.closed(conn);
            }
            Command::Connect { conn, .. } => self.node.closed(conn),
            Command::Log(_) => {}
        }
    }

    fn run(&mut self, epochs: u64) {
        for _ in 0..epochs * 16 {
            self.now += u64::from(NET / 16);
            self.node.tick(self.now);
            self.pump();
            self.board.tick(self.now);
            self.pump();
        }
    }
}

fn present(statuses: &[n333_engine::IdentityStatus], id: Identity) -> u32 {
    statuses.iter().find(|m| m.id == id).map_or(0, |m| m.present)
}

#[test]
fn a_board_joins_and_both_sides_count_each_other_present() {
    for piece in [97, 1024] {
        let (mut lab, made) = Lab::new(piece);
        lab.run(6);
        let genesis = lab.node.locals()[0].id;
        let at_node = present(&lab.node.status().identities, made.id);
        let at_board = present(&lab.board.engine().status().identities, genesis);
        assert!(at_node >= 3, "piece {piece}: the node counts the board present in {at_node} epochs; log {:?}", lab.log);
        assert!(at_board >= 3, "piece {piece}: the board counts the node present in {at_board} epochs");
        // The engine alone does not seal: the board's sealed dial is dropped
        // and it dials again in plain.
        assert!(lab.log.iter().any(|l| l.contains("it does not seal; dialling it in plain")), "{:?}", lab.log);
    }
}

#[test]
fn address_records_signed_ahead_are_taken_when_their_epoch_comes() {
    let (mut lab, _) = Lab::new(1024);
    let first = START / u64::from(NET);
    assert_eq!(signed_ahead(lab.board.journal_mut()), vec![first + AHEAD, first + 2 * AHEAD], "the first was taken at the start");
    while lab.board.next_out().is_some() {}
    lab.board.tick(START + AHEAD * u64::from(NET));
    assert_eq!(signed_ahead(lab.board.journal_mut()), vec![first + 2 * AHEAD]);
    let mut taken = Vec::new();
    while let Some(out) = lab.board.next_out() {
        if let Out::Log(l) = out {
            taken.push(l);
        }
    }
    assert!(taken.iter().any(|l| *l == alloc::format!("address record of epoch {} taken: stored", first + AHEAD)), "{taken:?}");
    // Five epochs past the last, nothing is left and nothing is signed.
    lab.board.tick(START + (2 * AHEAD + 5) * u64::from(NET));
    assert!(signed_ahead(lab.board.journal_mut()).is_empty());
}

#[test]
fn a_board_does_not_dial_what_it_cannot_reach() {
    let (mut lab, _) = Lab::new(1024);
    lab.board.command(Command::Connect { conn: 900, addr: "10.33.0.12:3333".to_string(), seal: Seal::Key([5; 32]), door: Some(Identity([5; 32])) });
    lab.board.command(Command::Connect { conn: 901, addr: "example.org:3333".to_string(), seal: Seal::Plain, door: None });
    let outs: Vec<Out> = core::iter::from_fn(|| lab.board.next_out()).collect();
    assert!(outs.iter().all(|o| !matches!(o, Out::Open { .. })), "{outs:?}");
}

#[test]
fn items_the_computer_puts_in_are_kept_by_name() {
    let mut j = MemJournal::default();
    assert_eq!(keep(&mut j, "chain-x-0", &[1, 2]), Some("chain-x-0 kept".to_string()));
    assert_eq!(j.get("chain-x-0"), Some(vec![1, 2]));
    assert_eq!(keep(&mut j, "wifi", &[1]), None, "settings are not journal items");
    assert_eq!(keep(&mut j, SIGNED, &[0xff; 9]), None, "not a record");
}
