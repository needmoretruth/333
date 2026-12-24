//! Whole conversations between modules, over pipes in memory: what a node that
//! carries does to a letter, and what one that lies cannot. Between real nodes the
//! lab does it (`n333-lab mail`).

use crate::core::{App, Hold, Taken, lock, now};
use crate::talk::{Role, Things, talk};
use n333_crypto::{SecretKey, Seed, sign};
use n333_letter::{Card, CardSecret, Class, Inside, Keys, Say, day, id};
use n333_wire::{Frame, Identity, Inception, Kind};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};

/// A module with a home of its own and no node beside it.
struct Home {
    app: Arc<App>,
    dir: PathBuf,
    name: Identity,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn home(n: u8) -> Home {
    let dir = std::env::temp_dir().join(format!("n333-mail-{n}-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = App::open(dir.join("node"), dir.join("mail"), 1).unwrap();
    let key = SecretKey::derive(&Seed::from_bytes([n; 32]), 0);
    let made = Inception {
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
    let signed = |d: &[u8], m: &[u8]| sign(&key, d, m, [0; 32]).ok().map(|s| (key.scheme().number(), s.0.into_vec()));
    let card = Card::make(&made, now(), &CardSecret::from_bytes(&[n; 96]), signed).unwrap();
    let name = made.identity();
    {
        let mut c = app.core();
        c.own.take(name, &card, &[n; 96]).unwrap();
        let keys = c.own.keys(day(now()), 0, false).unwrap().unwrap();
        assert!(c.store.insert(Class::Card, &card.bytes(), 0, 0, day(now()), &Everybody) && c.store.insert(Class::Keys, &keys, 0, 0, day(now()), &Everybody));
    }
    Home { app, dir, name }
}

struct Everybody;

impl crate::store::Rank for Everybody {
    fn believes(&self, _: &Identity) -> bool {
        true
    }
    fn watched(&self, _: &Identity) -> bool {
        true
    }
    fn mine(&self, _: &Identity) -> bool {
        true
    }
}

/// `from` and `to` stay connected until `there` holds.
async fn linked(from: &Home, to: &Home, there: impl Fn() -> bool) -> bool {
    let (a, b) = duplex(1 << 16);
    let until = async {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(20) {
            if there() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    };
    tokio::select! {
        _ = talk(&from.app, a, Role::Link(to.name)) => false,
        _ = talk(&to.app, b, Role::Taken(0)) => false,
        got = until => got,
    }
}

/// A letter of `from` to `to`, locked with the keys `from` holds of it.
fn letter(from: &Home, to: &Home, text: &str) -> Vec<u8> {
    let mut c = from.app.core();
    let (keys, _) = c.store.names.get(&to.name).unwrap().keys.unwrap();
    let keys = Keys::read(&c.store.get(&keys).unwrap()).unwrap();
    let inside = Inside { from: from.name, to: to.name, letter: crate::own::random(), at: now(), kind: "text".into(), part: 0, parts: 1, text: text.into() };
    lock(&keys, &c.own.secret().unwrap(), &inside, day(now()), 0).unwrap().0
}

/// How many names `h` can write to: it holds their cards, and the keys that come after.
fn cards(h: &Home) -> usize {
    h.app.core().store.names.values().filter(|n| n.keys.is_some()).count()
}

fn came(h: &Home, text: &str) -> usize {
    let c = h.app.core();
    c.letters.all.values().filter(|k| !k.out && c.letters.whole(k.n).is_some_and(|k| k.text == text.as_bytes())).count()
}

async fn hand(from: &Home, to: &Home, things: Things) -> usize {
    let (a, b) = duplex(1 << 16);
    let (ended, _) = tokio::join!(talk(&from.app, a, Role::Hand(to.name, Arc::new(things))), talk(&to.app, b, Role::Taken(0)));
    ended.kept
}

#[tokio::test]
async fn a_letter_goes_by_a_node_that_cannot_read_it() {
    let (a, b, c) = (home(1), home(2), home(3));
    assert!(linked(&c, &b, || cards(&b) == 2).await && linked(&a, &b, || cards(&a) == 3).await);
    let sealed = letter(&a, &c, "are you there?");
    // To the one that carries, and `a` is gone.
    assert_eq!(hand(&a, &b, vec![(Class::Letter, sealed.clone())]).await, 1);
    assert_eq!(came(&b, "are you there?"), 0);
    tokio::time::sleep(Duration::from_millis(3200)).await;
    {
        let mut held = b.app.core();
        held.store.show_due(now());
        assert!(held.store.get(&id(Class::Letter, &sealed)).is_some());
    }
    b.app.grew();
    assert!(linked(&c, &b, || came(&c, "are you there?") == 1).await);
    // Its writer was not known to `c` when it came: the card is with `b`.
    assert!(linked(&c, &b, || c.app.core().unchecked().is_empty()).await);
    // The same letter with another nonce, or handed again, is no other letter.
    let mut again = sealed;
    n333_letter::set_nonce(&mut again, 9);
    assert_eq!(c.app.take(Class::Letter, again, 0, Hold::No).await.1, Taken::Here);
    assert_eq!(came(&c, "are you there?"), 1);
}

async fn put(s: &mut DuplexStream, say: Say) {
    s.write_all(&Frame { kind: Kind::Carry.number(), body: say.body() }.to_bytes()).await.unwrap();
}

#[tokio::test]
async fn who_lies_is_cut_off_and_changes_nothing() {
    let (a, b) = (home(4), home(5));
    assert!(linked(&a, &b, || cards(&a) == 2).await);
    let good = letter(&a, &b, "as it was written");
    let open = Say::Open { store: [1; 16], bits: 0, place: 0, floor: 0 };
    let card = a.app.core().own.card().map(|(_, c)| c.to_vec()).unwrap();
    let mut forged = card;
    if let Some(x) = forged.last_mut() {
        *x ^= 1;
    }
    let mut changed = good.clone();
    if let Some(x) = changed.get_mut(1800) {
        *x ^= 1;
    }
    // An item nobody asked for; a letter of no known size; a frame that is nothing.
    for (say, cut) in [
        (Say::Item { class: 2, bytes: good.clone() }, true),
        (Say::Hand { class: 2, bytes: good.get(..2000).unwrap().to_vec() }, true),
        (Say::Hand { class: 7, bytes: good.clone() }, true),
        (Say::Hand { class: 0, bytes: forged }, false),
        (Say::Hand { class: 2, bytes: changed }, false),
    ] {
        let (mut x, y) = duplex(1 << 20);
        put(&mut x, open.clone()).await;
        put(&mut x, say).await;
        let ended = tokio::time::timeout(Duration::from_secs(3), talk(&b.app, y, Role::Taken(0))).await;
        assert_eq!(ended.is_ok(), cut);
    }
    let letters = b.app.core().letters.all.len();
    assert_eq!((came(&b, "as it was written"), letters, cards(&b)), (0, 0, 2));
    // What was changed is one more letter nobody can open; the one as it was comes.
    assert_eq!(b.app.take(Class::Letter, good, 0, Hold::No).await.1, Taken::New);
    assert_eq!(came(&b, "as it was written"), 1);
}

/// What `b` answers a hand-made other side until it is silent or ends it.
async fn after(x: &mut DuplexStream) -> Vec<Say> {
    let mut out = Vec::new();
    loop {
        let mut len = [0u8; 4];
        let next = async {
            x.read_exact(&mut len).await.ok()?;
            let mut body = vec![0u8; n333_wire::frame_length(len)?];
            x.read_exact(&mut body).await.ok()?;
            Say::read(&Frame::from_bytes(body)?.body)
        };
        match tokio::time::timeout(Duration::from_millis(500), next).await {
            Ok(Some(say)) => out.push(say),
            _ => return out,
        }
    }
}

#[tokio::test]
async fn only_the_one_that_was_dialled_tells_of_others() {
    let b = home(6);
    let (friend, stranger) = (Identity([9; 32]), Identity([8; 32]));
    b.app.reached(friend);
    let open = Say::Open { store: [1; 16], bits: 0, place: 0, floor: 0 };
    let run = |role: Role, says: Vec<Say>| {
        let (app, open) = (b.app.clone(), open.clone());
        async move {
            let (mut x, y) = duplex(1 << 20);
            let other = tokio::spawn(async move { talk(&app, y, role).await });
            put(&mut x, open).await;
            for s in says {
                put(&mut x, s).await;
            }
            let said = after(&mut x).await;
            (said, other.is_finished())
        }
    };
    let list = Say::After { store: [2; 16], seq: 0 };
    // Who dials it to stay hears of the node it reached, and where it is when asked;
    // what it was not told of, or asked before, ends the connection.
    let (said, _) = run(Role::Taken(0), vec![list.clone()]).await;
    assert!(said.contains(&Say::Near { names: vec![friend] }));
    let (_, cut) = run(Role::Taken(0), vec![list.clone(), Say::Where { name: stranger }]).await;
    assert!(cut);
    // Who only hands something over hears of nobody, and who dials tells it nothing.
    let (said, _) = run(Role::Taken(0), Vec::new()).await;
    assert!(!said.iter().any(|s| matches!(s, Say::Near { .. })));
    let (_, cut) = run(Role::Taken(0), vec![Say::Near { names: vec![stranger] }]).await;
    assert!(cut);
    // The one it dialled tells sixteen names: it asks about four, says none itself,
    // and takes no record of another.
    let names: Vec<Identity> = (100..116).map(|n| Identity([n; 32])).collect();
    let (said, cut) = run(Role::Link(friend), vec![list, Say::Near { names: names.clone() }]).await;
    assert_eq!(said.iter().filter(|s| matches!(s, Say::Where { name } if names.contains(name))).count(), 4);
    assert!(!cut && !said.iter().any(|s| matches!(s, Say::Near { .. })));
    let (_, cut) = run(Role::Link(friend), vec![Say::Here { name: stranger, record: vec![1] }]).await;
    assert!(cut);
    let (_, cut) = run(Role::Link(friend), vec![Say::Near { names: names.clone() }, Say::Near { names }]).await;
    assert!(cut);
}
