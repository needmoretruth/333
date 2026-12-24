//! A letter with every random choice fixed, for the test vectors
//! (`spec/vectors/messages.txt`). Never used on a letter that is sent: nothing
//! outside this module can choose this generator.

use crate::{CardSecret, DaySecret, Inside, Keys, Letter, Slot, lock};
use alloc::vec::Vec;
use clatter::KeyPair;
use clatter::bytearray::{ByteArray, SensitiveByteArray};
use clatter::crypto::dh::X25519;
use clatter::rand_core::{CryptoRng, Error, RngCore};
use clatter::traits::Dh;

/// Counts up from a byte: `n`, `n + 1`, ...
#[derive(Clone, Default)]
struct Count(u8);

impl RngCore for Count {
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
        for d in dest {
            *d = self.0;
            self.0 = self.0.wrapping_add(1);
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Error> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl CryptoRng for Count {}

/// A day's keys drawn from bytes that count up from `from`: 32 for X25519, then
/// 64 for ML-KEM-1024 (`d`, then `z`, of FIPS 203).
#[must_use]
pub fn keys(from: u8) -> Option<DaySecret> {
    DaySecret::draw(&mut Count(from))
}

/// Locks a letter with the ephemeral key of 32 bytes `ephemeral`, and with the
/// ML-KEM randomness counting up from 0.
#[must_use]
pub fn letter(ephemeral: u8, keys: &Keys, sender: &CardSecret, inside: &Inside, day: u32, slot: Slot) -> Option<Vec<u8>> {
    let secret = SensitiveByteArray::from_slice(&[ephemeral; 32]);
    lock::lock_with(&mut Count(0), keys, sender, inside, day, slot, Some(KeyPair::new(X25519::pubkey(&secret), secret)))
}

/// Opens a letter without a generator at hand.
#[must_use]
pub fn open(bytes: &[u8], keys: &DaySecret) -> Option<(Inside, [u8; 32])> {
    Letter::read(bytes)?.open::<Count>(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Card, Class, Post, SIZES, Worker, id, place, room, set_nonce, work_of};
    use alloc::string::ToString;
    use alloc::vec;
    use n333_crypto::{SecretKey, Seed, sign};
    use n333_wire::{Identity, Inception};

    struct Person {
        name: Identity,
        key: SecretKey,
        card: Card,
        secret: CardSecret,
        day: DaySecret,
        keys: Keys,
    }

    fn person(n: u8) -> Person {
        let key = SecretKey::derive(&Seed::from_bytes([n; 32]), 0);
        let document = Inception {
            created: 5,
            height: 8,
            key: key.public(),
            anchor: [n; 32],
            next: [0; 32],
            recovery: Some([[1; 32], [2; 32]]),
            bridges: Some([[3; 32], [4; 32]]),
            after: None,
            nonce: 0,
        };
        let secret = CardSecret::from_bytes(&[n; 96]);
        let card = Card::make(&document, 1000, &secret, |d, m| sign(&key, d, m, [0; 32]).ok().map(|s| (key.scheme().number(), s.0.into_vec()))).unwrap();
        let day = keys(n).unwrap();
        let name = document.identity();
        let keys = Keys::make(id(Class::Card, &card.bytes()), name, 20_000, &day, 0, &secret).unwrap();
        Person { name, key, card, secret, day, keys }
    }

    fn says(from: &Person, to: &Person, text: &[u8]) -> Inside {
        Inside { from: from.name, to: to.name, letter: [9; 16], at: 5, kind: "text".into(), part: 0, parts: 1, text: text.to_vec() }
    }

    #[test]
    fn cards_and_keys_hold_only_as_signed() {
        let (a, b) = (person(1), person(2));
        let read = Card::read(&a.card.bytes()).unwrap();
        assert_eq!(read.name(), Some(a.name));
        assert!(read.holds(&a.key.public()) && !read.holds(&b.key.public()));
        let keys = Keys::read(&a.keys.bytes()).unwrap();
        assert!(keys.holds(&a.card) && !keys.holds(&b.card));
        // Each half of the signature is needed.
        for at in [10, 64 + 10] {
            let mut bytes = a.keys.bytes();
            let n = bytes.len() - crate::SIGNATURE_LEN + at;
            bytes[n] ^= 1;
            assert!(!Keys::read(&bytes).unwrap().holds(&a.card), "byte {at} of the signature");
        }
        assert!(Card::read(&[a.card.bytes(), vec![0]].concat()).is_none(), "one card, one encoding");
    }

    #[test]
    fn a_letter_opens_for_its_reader_and_nobody_else() {
        let (a, b, c) = (person(1), person(2), person(3));
        let sent = says(&a, &b, "hello 안녕".as_bytes());
        let bytes = letter(7, &b.keys, &a.secret, &sent, 20_001, Slot::default()).unwrap();
        assert_eq!(bytes.len(), SIZES[0]);
        assert_eq!(open(&bytes, &b.day), Some((sent, *a.card.seal())));
        assert_eq!(open(&bytes, &c.day), None);
        assert_eq!(open(&bytes, &a.day), None, "not even the writer opens it again");
        // Whoever carries it reads no name in it.
        assert!([a.name, b.name].iter().all(|n| !bytes.windows(8).any(|w| w == &n.0[..8])));
        // Changing any byte but the nonce closes it.
        for at in [1, 5, 9, 10, 1577, 1578, 1700, 2039] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert_eq!(open(&bad, &b.day), None, "byte {at}");
        }
        let mut again = bytes.clone();
        set_nonce(&mut again, 77);
        assert_eq!(id(Class::Letter, &again), id(Class::Letter, &bytes), "a nonce makes no second letter");
        assert!(open(&again, &b.day).is_some());
    }

    #[test]
    fn sizes_hold_what_room_says() {
        let (a, b) = (person(1), person(2));
        for size in SIZES {
            let text = vec![b'x'; room(size, "text")];
            let mut sent = says(&a, &b, &text);
            (sent.at, sent.part, sent.parts) = (u64::MAX, 255, 256);
            assert_eq!(letter(7, &b.keys, &a.secret, &sent, 1, Slot::default()).unwrap().len(), size);
        }
        let long = says(&a, &b, &vec![b'x'; SIZES[5]]);
        assert_eq!(letter(7, &b.keys, &a.secret, &long, 1, Slot::default()), None);
    }

    #[test]
    fn a_letter_shows_only_the_place_it_says() {
        let (a, b) = (person(1), person(2));
        let slot = Slot { bits: 4, place: place(&b.name, 32) };
        let mut bytes = letter(7, &b.keys, &a.secret, &says(&a, &b, b"x"), 1, slot).unwrap();
        assert_eq!(Letter::read(&bytes).unwrap().slot, Slot { bits: 4, place: place(&b.name, 4) });
        bytes[9] |= 1;
        assert_eq!(Letter::read(&bytes), None, "bits past those it says");
    }

    #[test]
    fn posts_hold_and_earn_work() {
        let (a, b) = (person(1), person(2));
        let card = id(Class::Card, &a.card.bytes());
        let mut bytes = Post::make(a.name, card, 86_400 * 3, "text", b"to all", &a.secret).unwrap().bytes();
        let mut w = Worker::new();
        let n = w.find(&id(Class::Post, &bytes), 4, 0, 4096).unwrap();
        set_nonce(&mut bytes, n);
        assert!(work_of(&mut w, Class::Post, &bytes) >= 4);
        let p = Post::read(&bytes).unwrap();
        assert_eq!((p.day(), p.kind(), p.text().to_vec()), (3, "text", b"to all".to_vec()));
        assert!(p.holds(&a.card) && !p.holds(&b.card));
        assert_eq!(Post::make(a.name, card, 1, "Not A Kind", b"", &a.secret).map(|_| ()), None);
        assert!("mark".to_string().len() < 32);
    }

    /// What a try of work, opening one letter and checking one signature cost:
    /// `cargo test --release -p n333-letter costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn costs() {
        extern crate std;
        let (a, b, c) = (person(1), person(2), person(3));
        let bytes = letter(7, &b.keys, &a.secret, &says(&a, &b, b"x"), 1, Slot::default()).unwrap();
        let mut w = Worker::new();
        let time = |what: &str, n: u32, f: &mut dyn FnMut()| {
            let t = std::time::Instant::now();
            (0..n).for_each(|_| f());
            std::println!("{what}: {:?}", t.elapsed() / n);
        };
        time("a try of work", 200, &mut || assert!(w.work(&[1; 16], 5) < 128));
        time("trying a key that is not the letter's", 200, &mut || assert!(open(&bytes, &c.day).is_none()));
        time("checking a day's keys", 100, &mut || assert!(b.keys.holds(&b.card)));
        time("signing a day's keys", 50, &mut || drop(b.secret.sign(b"x", b"y")));
        time("checking a card", 20, &mut || assert!(b.card.holds(&b.key.public())));
        std::println!(
            "card {} keys {} post {}",
            b.card.bytes().len(),
            b.keys.bytes().len(),
            Post::make(a.name, [0; 16], 1, "text", b"", &a.secret).unwrap().bytes().len()
        );
    }
}
