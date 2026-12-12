use super::*;
use crate::transport::{TAG_LEN, chunk_len};
use clatter::HybridDualLayerHandshake;
use clatter::rand_core::{CryptoRng, Error as RandError, RngCore};
use core::sync::atomic::{AtomicU64, Ordering};
use sha2::Digest;

/// A test generator: every byte it gives is new (a hash of a global counter).
#[derive(Clone, Default)]
pub(crate) struct Fresh;

static COUNTER: AtomicU64 = AtomicU64::new(0);

impl RngCore for Fresh {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.fill_bytes(&mut b);
        u32::from_le_bytes(b)
    }
    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.fill_bytes(&mut b);
        u64::from_le_bytes(b)
    }
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for c in dest.chunks_mut(32) {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let h = sha2::Sha256::digest(n.to_le_bytes());
            c.copy_from_slice(&h[..c.len()]);
        }
    }
    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RandError> {
        self.fill_bytes(dest);
        Ok(())
    }
}
impl CryptoRng for Fresh {}

fn key(b: u8) -> StaticKey {
    StaticKey::from_secret([b; 32])
}

/// The messages of a handshake and the dialler's and answerer's sessions.
type Run = (Vec<Vec<u8>>, Session, Session);

/// Runs a handshake; returns the messages and both sessions, or the first error
/// and the number of messages sent before it.
fn run(mut d: Handshake<Fresh>, mut r: Handshake<Fresh>, tamper: Option<(usize, usize)>) -> Result<Run, (Error, usize)> {
    let mut sent = Vec::new();
    while !(d.is_finished() && r.is_finished()) {
        let n = sent.len();
        let (from, to) = if n % 2 == 0 { (&mut d, &mut r) } else { (&mut r, &mut d) };
        let mut m = from.outgoing().map_err(|e| (e, n))?.ok_or((Error::Handshake, n))?;
        if let Some((_, byte)) = tamper.filter(|t| t.0 == n) {
            m[byte] ^= 1;
        }
        to.take(&m).map_err(|e| (e, n))?;
        sent.push(m);
    }
    Ok((sent, d.finish().unwrap(), r.finish().unwrap()))
}

#[test]
fn a_handshake_gives_both_sides_the_same_keys() {
    let k = key(7);
    let (m, mut d, mut r) = run(Handshake::dial(Some(k.public())).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    let sizes: Vec<usize> = m.iter().map(Vec::len).collect();
    assert_eq!(sizes, [32, 96, 1216, 1120], "the frozen message sizes");
    assert_eq!(d.hash, r.hash);
    assert_eq!(d.peer, Some(k.public()));
    assert_eq!(r.peer, None);
    let sealed = d.sealer.seal(b"hello").unwrap();
    assert_eq!(chunk_len([sealed[0], sealed[1]]), Some(5 + TAG_LEN));
    assert_eq!(r.opener.open(&sealed[2..]).unwrap(), b"hello");
    let back = r.sealer.seal(b"back").unwrap();
    assert_eq!(d.opener.open(&back[2..]).unwrap(), b"back");
}

#[test]
fn a_dialler_takes_any_key_when_it_expects_none() {
    let k = key(8);
    let (_, d, _) = run(Handshake::dial(None).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    assert_eq!(d.peer, Some(k.public()));
}

#[test]
fn a_wrong_key_stops_the_dialler_before_message_3() {
    let mut d = Handshake::<Fresh>::dial(Some(key(1).public())).unwrap();
    let mut r = Handshake::<Fresh>::answer(&key(2)).unwrap();
    r.take(&d.outgoing().unwrap().unwrap()).unwrap();
    assert_eq!(d.take(&r.outgoing().unwrap().unwrap()), Err(Error::WrongKey));
    assert_eq!(d.outgoing(), Err(Error::Handshake), "nothing more goes out");
}

#[test]
fn any_changed_byte_of_any_message_ends_the_handshake() {
    let k = key(3);
    for (at, byte) in [(0, 0), (0, 31), (1, 0), (1, 40), (1, 95), (2, 0), (2, 700), (2, 1199), (3, 0), (3, 1119)] {
        let got = run(Handshake::dial(Some(k.public())).unwrap(), Handshake::answer(&k).unwrap(), Some((at, byte)));
        // A changed message 1 is still a valid ephemeral key: message 2 then fails
        // on the dialler's side, keyed to a key it never sent.
        assert!(matches!(got, Err((_, n)) if n == at || (at == 0 && n == 1)), "message {at} byte {byte}");
    }
}

#[test]
fn a_changed_moved_or_repeated_chunk_does_not_open() {
    let k = key(4);
    let (_, mut d, mut r) = run(Handshake::dial(None).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    let (a, b) = (d.sealer.seal(b"first").unwrap(), d.sealer.seal(b"second").unwrap());
    let mut changed = a.clone();
    changed[5] ^= 0x80;
    assert_eq!(r.opener.open(&changed[2..]), Err(Error::Chunk));
    let (_, mut d, mut r) = run(Handshake::dial(None).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    let (a2, b2) = (d.sealer.seal(b"first").unwrap(), d.sealer.seal(b"second").unwrap());
    assert_ne!(a2, a, "the same plaintext seals differently on another connection");
    assert_eq!(r.opener.open(&b2[2..]), Err(Error::Chunk), "moved");
    let _ = b;
    let (_, mut d, mut r) = run(Handshake::dial(None).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    let a3 = d.sealer.seal(b"first").unwrap();
    assert_eq!(r.opener.open(&a3[2..]).unwrap(), b"first");
    assert_eq!(r.opener.open(&a3[2..]), Err(Error::Chunk), "repeated");
}

#[test]
fn two_connections_of_one_pair_share_no_key() {
    let k = key(5);
    let (m1, d1, _) = run(Handshake::dial(Some(k.public())).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    let (m2, d2, _) = run(Handshake::dial(Some(k.public())).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    assert_ne!(d1.hash, d2.hash);
    for (a, b) in m1.iter().zip(&m2) {
        assert_ne!(a[..32], b[..32], "new ephemeral keys and ciphertexts");
    }
}

#[test]
fn long_plaintext_splits_into_chunks_that_open_in_order() {
    let k = key(6);
    let (_, mut d, mut r) = run(Handshake::dial(None).unwrap(), Handshake::answer(&k).unwrap(), None).unwrap();
    let plain: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
    let sealed = d.sealer.seal(&plain).unwrap();
    let (mut at, mut back) = (0, Vec::new());
    while at < sealed.len() {
        let n = chunk_len([sealed[at], sealed[at + 1]]).unwrap();
        back.extend(r.opener.open(&sealed[at + 2..at + 2 + n]).unwrap());
        at += 2 + n;
    }
    assert_eq!(back, plain);
    assert_eq!(chunk_len([0, 16]), None, "a chunk always holds a byte");
}

type Clatter = HybridDualLayerHandshake<Outer<Fresh>, Inner<Fresh>, ChaChaPoly, Sha256, MAX_MESSAGE>;

fn clatter_side(dialler: bool, s: Option<&StaticKey>) -> Clatter {
    let outer = Outer::new(noise_nx(), domain::SEAL, dialler, s.map(StaticKey::pair), None, None, None).unwrap();
    let inner = Inner::new(noise_pqnn(), domain::SEAL, dialler, None, None, None, None).unwrap();
    Clatter::new(outer, inner)
}

/// This crate's handshake is clatter's dual-layer one: each side completes with
/// the other, both ways, and the keys agree.
#[test]
fn it_is_clatters_dual_layer_handshake() {
    let k = key(9);
    for clatter_dials in [true, false] {
        let mut c = clatter_side(clatter_dials, (!clatter_dials).then_some(&k));
        let mut ours = if clatter_dials { Handshake::<Fresh>::answer(&k).unwrap() } else { Handshake::<Fresh>::dial(Some(k.public())).unwrap() };
        let mut buf = vec![0u8; 4096];
        for n in 0..4 {
            if (n % 2 == 0) == clatter_dials {
                let len = c.write_message(&[], &mut buf).unwrap();
                ours.take(&buf[..len]).unwrap();
            } else {
                let m = ours.outgoing().unwrap().unwrap();
                c.read_message(&m, &mut buf).unwrap();
            }
        }
        assert!(c.is_finished() && ours.is_finished());
        let mut t = c.finalize().unwrap();
        let mut s = ours.finish().unwrap();
        assert_eq!(t.get_handshake_hash().as_slice(), &s.hash);
        let sealed = s.sealer.seal(b"x").unwrap();
        assert_eq!(t.receive_vec(&sealed[2..]).unwrap(), b"x");
        let back = t.send_vec(b"y").unwrap();
        assert_eq!(s.opener.open(&back).unwrap(), b"y");
    }
}
