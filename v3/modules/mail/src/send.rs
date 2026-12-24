//! What goes out: letters to a name, the answers that letters came, posts, and
//! this name's own card and keys (spec/messages.md 3, 5 and 6).

use crate::core::{App, Event, LONG, POST_MOST, RECEIPT, cut, earn, lock, now};
use crate::hand::{HELD, publish};
use crate::kept::{Copy, Kept, State};
use crate::own::random;
use crate::settings::Known;
use crate::talk::Things;
use n333_letter::{Card, CardSecret, Class, Inside, ItemId, Keys, PARTS_MAX, Post, day, id};
use n333_run_std::beside::{Local, Now, identity, key_now, moved};
use n333_wire::{Identity, encode};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// A letter not known to have arrived is locked again after this many days: two
/// before those who carry it drop it.
const AGAIN_DAYS: u32 = 28;
/// How long a letter is sent again.
const GIVE_UP: u64 = 180 * 86_400;

/// Puts a letter in the box, to go out.
pub(crate) fn letter(app: &Arc<App>, to: Identity, kind: &str, text: Vec<u8>) -> Result<(u64, [u8; 16]), String> {
    if !n333_letter::is_kind(kind) || kind == RECEIPT {
        return Err("a kind is 1 to 32 of a-z 0-9 . -".into());
    }
    if text.len() > cut(kind) * usize::from(PARTS_MAX) {
        return Err(format!("too long: at most {} bytes", cut(kind) * usize::from(PARTS_MAX)));
    }
    let (number, time) = (random::<16>(), now());
    let mut c = app.core();
    if c.settings.known(&to) == Known::Blocked {
        return Err("that name is blocked here".into());
    }
    let n = c.letters.add(Kept::new(true, to, number, time, time, kind, text)).map_err(|e| e.to_string())?;
    // Whoever is written to is known.
    let first = c.known(&to) != Known::Accepted;
    if first {
        c.settings.decide(to, Known::Accepted);
        c.settings.save(&app.dir).map_err(|e| e.to_string())?;
    }
    drop(c);
    app.tell(Event::Letter(n));
    if first {
        app.tell(Event::Names);
    }
    app.wake.notify_one();
    Ok((n, number))
}

/// Signs a post, earns its work and sends it on its way.
pub(crate) async fn post(app: &Arc<App>, kind: &str, text: Vec<u8>) -> Result<ItemId, String> {
    if text.len() > POST_MOST {
        return Err(format!("too long: at most {POST_MOST} bytes"));
    }
    let (made, bits) = {
        let c = app.core();
        let made =
            c.own.name().zip(c.own.card()).zip(c.own.secret()).and_then(|((name, (card, _)), secret)| Post::make(name, card, now(), kind, &text, &secret));
        (made, c.work(0))
    };
    let mut bytes = made.ok_or("this name has no card yet: is its node running?")?.bytes();
    let done = tokio::task::spawn_blocking(move || {
        let work = earn(Class::Post, &mut bytes, bits);
        (bytes, work)
    });
    let (bytes, work) = done.await.map_err(|e| e.to_string())?;
    let item = id(Class::Post, &bytes);
    if !app.core().put(Class::Post, &bytes, work, 5 * app.wait) {
        return Err("no room: give messages more disk with set room".into());
    }
    app.tell(Event::Post(item));
    tokio::spawn(publish(app.clone(), Arc::new(vec![(Class::Post, bytes)]), HELD, |_, _| true));
    Ok(item)
}

/// A new card of the name `local`, signed by its key and kept.
fn new_card(app: &App, local: &Local) -> Result<Card, String> {
    let secret: [u8; 96] = random();
    let newer = app.core().store.names.get(&local.id).map_or(0, |h| h.made + 1);
    let sign = |what: &[u8], message: &[u8]| {
        let s = n333_crypto::sign(local.key(), what, message, random()).ok()?;
        Some((local.key().scheme().number(), s.0.to_vec()))
    };
    let card = Card::make(&local.inception, now().max(newer), &CardSecret::from_bytes(&secret), sign).ok_or("the card was not signed")?;
    app.core().own.take(local.id, &card, &secret).map_err(|e| e.to_string())?;
    Ok(card)
}

/// Keeps this name's card and keys as they should be: a card of the name the node
/// runs on, signed by its key; new keys each day.
pub(crate) async fn own(app: &Arc<App>) -> Result<(), String> {
    let Some(local) = identity(&app.node).await else { return Ok(()) };
    let name = local.id;
    let key = match key_now(&app.node, &name).await {
        Now::Key(_, key) => key,
        Now::Unknown => *local.public(),
        Now::Retired => return Ok(()),
    };
    let work = app.clone();
    let made = tokio::task::spawn_blocking(move || -> Result<Things, String> {
        let app = work;
        let today = day(now());
        let old = {
            let c = app.core();
            c.own.card().filter(|_| c.own.name() == Some(name)).and_then(|(_, bytes)| Card::read(bytes))
        };
        let mut out = Vec::new();
        let card = match old.filter(|c| c.holds(&key)) {
            Some(card) => card,
            None => new_card(&app, &local)?,
        };
        let bytes = card.bytes();
        let mut c = app.core();
        let mine = id(Class::Card, &bytes);
        let lacks = c.store.names.get(&name).is_none_or(|h| h.card != mine);
        if lacks {
            c.put(Class::Card, &bytes, 0, 5 * app.wait);
            out.push((Class::Card, bytes));
        }
        let gone = c.store.names.get(&name).is_none_or(|h| h.keys.is_none());
        let asks = c.asks();
        if let Some(keys) = c.own.keys(today, asks, gone).map_err(|e| e.to_string())? {
            c.put(Class::Keys, &keys, 0, 5 * app.wait);
            out.push((Class::Keys, keys));
        }
        Ok(out)
    });
    let made = made.await.map_err(|e| e.to_string())??;
    if !made.is_empty() {
        tokio::spawn(publish(app.clone(), Arc::new(made), HELD, |_, _| true));
        app.wake.notify_one();
    }
    Ok(())
}

/// Sends what waits, again and again.
pub(crate) async fn outgoing(app: Arc<App>) {
    let busy: Busy = Arc::default();
    loop {
        letters(&app, &busy).await;
        answers(&app, &busy).await;
        tokio::select! {
            () = app.wake.notified() => {}
            () = tokio::time::sleep(Duration::from_secs(app.wait.clamp(1, 20))) => {}
        }
    }
}

/// Letters being locked or handed over, by number and reader (0: an answer).
type Busy = Arc<Mutex<HashSet<(u64, Identity)>>>;

fn begin(busy: &Busy, what: (u64, Identity)) -> bool {
    busy.lock().unwrap_or_else(PoisonError::into_inner).insert(what)
}

fn end(busy: &Busy, what: (u64, Identity)) {
    busy.lock().unwrap_or_else(PoisonError::into_inner).remove(&what);
}

/// The names a letter to `name` goes to: where it moved, and the other nodes of
/// that identity.
async fn readers(app: &App, name: Identity) -> Vec<Identity> {
    let to = moved(&app.node, &name).await.unwrap_or(name);
    let c = app.core();
    std::iter::once(to).chain(c.view.same(&to)).filter(|n| !c.own.is(n) || *n == name).collect()
}

async fn letters(app: &Arc<App>, busy: &Busy) {
    let (time, today) = (now(), day(now()));
    let waiting: Vec<Kept> =
        app.core().letters.all.values().filter(|k| k.out && !k.gone && matches!(k.state, State::Waiting | State::Carried(_))).cloned().collect();
    let mut known: HashMap<Identity, Vec<Identity>> = HashMap::new();
    for k in waiting {
        if time.saturating_sub(k.got) > GIVE_UP {
            let _ = app.core().letters.change(k.n, |k| (k.state, k.copies) = (State::GaveUp, Vec::new()));
            app.tell(Event::State(k.n));
            continue;
        }
        let to = match known.get(&k.name) {
            Some(r) => r.clone(),
            None => {
                let r = readers(app, k.name).await;
                known.insert(k.name, r.clone());
                r
            }
        };
        for reader in to {
            let Some(keys) = keys_of(app, &reader) else { continue };
            let good = k.copies.iter().find(|c| c.to == reader && c.card == *keys.card() && c.day + AGAIN_DAYS > today);
            let what = (k.n, reader);
            let again = match good {
                Some(c) if c.held > 0 => continue,
                Some(c) => stored(app, &c.items),
                None => None,
            };
            if !begin(busy, what) {
                continue;
            }
            if k.copies.is_empty() {
                app.tell(Event::State(k.n));
            }
            let (app, busy) = (app.clone(), busy.clone());
            tokio::spawn(async move {
                let things = match again {
                    Some(t) => Some(t),
                    None => copy(&app, what.0, reader, keys).await,
                };
                if let Some(things) = things {
                    publish(app, Arc::new(things), HELD, |app, held| goes(app, what.0, reader, held)).await;
                }
                end(&busy, what);
            });
        }
    }
}

fn keys_of(app: &App, name: &Identity) -> Option<Keys> {
    let mut c = app.core();
    let (item, _) = c.store.names.get(name)?.keys?;
    Keys::read(&c.store.get(&item)?)
}

/// The bytes of a letter's parts, when all are still carried here.
fn stored(app: &App, items: &[ItemId]) -> Option<Things> {
    let mut c = app.core();
    items.iter().map(|i| c.store.get(i).map(|b| (Class::Letter, b))).collect()
}

/// Notes that `held` nodes hold a letter locked to `reader`; whether to hand it to
/// more.
fn goes(app: &Arc<App>, n: u64, reader: Identity, held: usize) -> bool {
    let mut c = app.core();
    let Some(k) = c.letters.all.get(&n).filter(|k| !k.gone && matches!(k.state, State::Waiting | State::Carried(_))) else { return false };
    let held = u16::try_from(held).unwrap_or(u16::MAX);
    if held == 0 || k.copies.iter().any(|c| c.to == reader && c.held >= held) {
        return true;
    }
    let done = c.letters.change(n, |k| {
        k.copies.iter_mut().filter(|c| c.to == reader).for_each(|c| c.held = held);
        let most = k.copies.iter().map(|c| c.held).max().unwrap_or(0);
        k.state = State::Carried(most);
    });
    drop(c);
    if done.is_ok() {
        app.tell(Event::State(n));
    }
    true
}

/// Locks letter `n` to one reader, in as many parts as it needs, and keeps them to
/// carry.
async fn copy(app: &Arc<App>, n: u64, reader: Identity, keys: Keys) -> Option<Things> {
    let app = app.clone();
    let done = tokio::task::spawn_blocking(move || {
        let (kept, sender, from, asked, bits) = {
            let c = app.core();
            let asked = c.owes(&reader, keys.work());
            (c.letters.whole(n)?, c.own.secret()?, c.own.name()?, asked, c.work(asked))
        };
        let today = day(now());
        let room = cut(&kept.kind).max(1);
        let pieces: Vec<&[u8]> = if kept.text.is_empty() { vec![&[]] } else { kept.text.chunks(room).collect() };
        let parts = u16::try_from(pieces.len()).ok()?;
        let bits = if parts > 4 { asked.max(LONG) } else { bits };
        let (mut things, mut items) = (Vec::new(), Vec::new());
        for (part, text) in (0..parts).zip(pieces) {
            let inside = Inside { from, to: reader, letter: kept.letter, at: kept.at, kind: kept.kind.clone(), part, parts, text: text.to_vec() };
            let (bytes, work) = lock(&keys, &sender, &inside, today, bits)?;
            items.push(id(Class::Letter, &bytes));
            // Without room for it here it is still handed over.
            app.core().put(Class::Letter, &bytes, work, 5 * app.wait);
            things.push((Class::Letter, bytes));
        }
        let made = Copy { to: reader, card: *keys.card(), day: today, items, held: 0 };
        app.core()
            .letters
            .change(n, |k| {
                k.copies.retain(|c| c.to != reader);
                k.copies.push(made.clone());
            })
            .ok()?;
        Some(things)
    });
    done.await.ok().flatten()
}

/// Sends the answers that letters came, once their time is there and the keys of
/// who wrote are.
async fn answers(app: &Arc<App>, busy: &Busy) {
    let time = now();
    let due: Vec<(Identity, Vec<[u8; 16]>)> = app.core().answers.iter().filter(|(_, (at, _))| *at <= time).map(|(n, (_, l))| (*n, l.clone())).collect();
    for (name, letters) in due {
        let to = moved(&app.node, &name).await.unwrap_or(name);
        let Some(keys) = keys_of(app, &to) else { continue };
        if !begin(busy, (0, name)) {
            continue;
        }
        let (app, busy) = (app.clone(), busy.clone());
        tokio::spawn(async move {
            // What came meanwhile gets an answer of its own.
            app.core().answers.remove(&name);
            let locked = {
                let app = app.clone();
                let letters = letters.clone();
                tokio::task::spawn_blocking(move || {
                    let (sender, from, bits) = {
                        let c = app.core();
                        // The name it was written to is the one that says it came, and who
                        // wrote to it knows that name: nothing is asked of it.
                        (c.own.secret()?, c.own.name()?, c.work(0))
                    };
                    let inside = Inside { from, to, letter: random(), at: now(), kind: RECEIPT.into(), part: 0, parts: 1, text: encode(&letters) };
                    lock(&keys, &sender, &inside, day(now()), bits)
                })
                .await
                .ok()
                .flatten()
            };
            if let Some((bytes, work)) = locked {
                {
                    let mut c = app.core();
                    c.put(Class::Letter, &bytes, work, 5 * app.wait);
                    let these: Vec<u64> =
                        c.letters.all.values().filter(|k| !k.out && !k.answered && k.name == name && letters.contains(&k.letter)).map(|k| k.n).collect();
                    for n in these {
                        let _ = c.letters.change(n, |k| k.answered = true);
                    }
                }
                end(&busy, (0, name));
                publish(app, Arc::new(vec![(Class::Letter, bytes)]), HELD, |_, _| true).await;
            } else {
                end(&busy, (0, name));
            }
        });
    }
}
