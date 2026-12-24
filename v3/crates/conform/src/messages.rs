//! Vectors of messages (spec/messages.md): the id, the place and the work of an
//! item, the cards, keys and posts two names of fixed seeds make, a letter with
//! every random choice fixed, and the frames of carried connections.
//!
//! Large items are given by their id, which covers their bytes. Secrets of a card
//! are 96 bytes (Ed25519 seed, ML-DSA seed, X25519 key); a day's are drawn from
//! bytes that count up from `day_from`: 32 for X25519, then the 64 of ML-KEM (`d`, `z`).

use crate::compute::{Out, b32, block, bytes, need, num, pair};
use crate::text::{Block, hex};
use n333_crypto::{SecretKey, Seed, sign};
use n333_letter::{Card, CardSecret, Class, DaySecret, Inside, ItemId, Keys, Letter, New, Post, Say, Slot, Worker, id, place, vector};
use n333_wire::{Identity, Inception};

/// The outputs of a vector of messages.
pub(crate) fn compute(b: &Block) -> Out {
    match b.kind.as_str() {
        "message_id" => {
            let class = Class::of(num(b, "class")?).ok_or("no such class")?;
            Ok(vec![pair("id", hex(&id(class, &bytes(b, "bytes")?)))])
        }
        "message_place" => {
            let p = place(&Identity(b32(b, "name")?), num(b, "bits")?);
            Ok(vec![pair("place", hex(&p.to_be_bytes()))])
        }
        "message_work" => {
            let item: ItemId = bytes(b, "id")?.try_into().map_err(|_| "id is not 16 bytes")?;
            Ok(vec![pair("work", Worker::new().work(&item, num(b, "nonce")?).to_string())])
        }
        "message_name" => name(b),
        "message_letter" => letter(b),
        "message_open" => open(b),
        "message_post" => post(b),
        "message_say" => say(b),
        other => Err(format!("unknown vector kind {other}")),
    }
}

struct Person {
    name: Identity,
    card: Card,
    secret: CardSecret,
    day: DaySecret,
    keys: Keys,
}

/// The name, card and day's keys of one byte: its seed and its card's secrets are
/// that byte repeated, its day's are drawn from it.
fn person(n: u8, made: u64, day: u32, work: u8) -> Option<Person> {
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
    let card = Card::make(&document, made, &secret, |d, m| Some((key.scheme().number(), sign(&key, d, m, [0; 32]).ok()?.0.into_vec())))?;
    let name = document.identity();
    let day_secret = vector::keys(n)?;
    let keys = Keys::make(id(Class::Card, &card.bytes()), name, day, &day_secret, work, &secret)?;
    Some(Person { name, card, secret, day: day_secret, keys })
}

fn who(b: &Block, key: &str) -> Result<Person, String> {
    person(num(b, key)?, num(b, "made")?, num(b, "day")?, num(b, "asks")?).ok_or_else(|| "no such name can be made".into())
}

fn name(b: &Block) -> Out {
    let p = who(b, "person")?;
    let (card, keys) = (p.card.bytes(), p.keys.bytes());
    if !Keys::read(&keys).is_some_and(|k| k.holds(&p.card)) {
        return Err("the keys do not hold under their card".into());
    }
    Ok(vec![
        pair("name", hex(&p.name.0)),
        pair("card_length", card.len().to_string()),
        pair("card_id", hex(&id(Class::Card, &card))),
        pair("seal", hex(p.card.seal())),
        pair("keys_length", keys.len().to_string()),
        pair("keys_id", hex(&id(Class::Keys, &keys))),
    ])
}

fn letter(b: &Block) -> Out {
    let (from, to) = (who(b, "from")?, who(b, "to")?);
    let number = bytes(b, "letter")?.try_into().map_err(|_| "letter is not 16 bytes")?;
    let inside = Inside {
        from: from.name,
        to: to.name,
        letter: number,
        at: num(b, "at")?,
        kind: need(b, "mark")?.into(),
        part: num(b, "part")?,
        parts: num(b, "parts")?,
        text: need(b, "text")?.into(),
    };
    let bits = num(b, "bits")?;
    let slot = Slot { bits, place: place(&to.name, bits) };
    let bytes = vector::letter(num(b, "ephemeral")?, &to.keys, &from.secret, &inside, num(b, "sent")?, slot).ok_or("the letter is too long")?;
    match vector::open(&bytes, &to.day) {
        Some((i, shown)) if i == inside && shown == *from.card.seal() => {}
        _ => return Err("the letter does not open for its reader".into()),
    }
    Ok(vec![pair("bytes", hex(&bytes)), pair("id", hex(&id(Class::Letter, &bytes)))])
}

/// Opens a letter as its bytes come, with the secrets of a day.
fn open(b: &Block) -> Out {
    let sealed = bytes(b, "bytes")?;
    let read = Letter::read(&sealed).ok_or("not a letter")?;
    let day = vector::keys(num(b, "day_from")?).ok_or("no such keys")?;
    let mut out = vec![pair("sent", read.day.to_string()), pair("bits", read.slot.bits.to_string())];
    match vector::open(&sealed, &day) {
        Some((i, shown)) => out.extend([
            pair("opens", "1".into()),
            pair("seal", hex(&shown)),
            pair("from", hex(&i.from.0)),
            pair("to", hex(&i.to.0)),
            pair("letter", hex(&i.letter)),
            pair("at", i.at.to_string()),
            pair("mark", i.kind.clone()),
            pair("text", String::from_utf8_lossy(&i.text).into_owned()),
        ]),
        None => out.push(pair("opens", "0".into())),
    }
    Ok(out)
}

fn post(b: &Block) -> Out {
    let p = who(b, "person")?;
    let made =
        Post::make(p.name, id(Class::Card, &p.card.bytes()), num(b, "at")?, need(b, "mark")?, need(b, "text")?.as_bytes(), &p.secret).ok_or("no such post")?;
    if !made.holds(&p.card) {
        return Err("the post does not hold under its card".into());
    }
    let bytes = made.bytes();
    Ok(vec![pair("length", bytes.len().to_string()), pair("id", hex(&id(Class::Post, &bytes)))])
}

/// The body of one frame of a carried connection.
fn say(b: &Block) -> Out {
    let sixteen = |key: &str| -> Result<[u8; 16], String> { bytes(b, key)?.try_into().map_err(|_| format!("{key} is not 16 bytes")) };
    let say = match need(b, "say")? {
        "open" => Say::Open { store: sixteen("store")?, bits: num(b, "bits")?, place: num(b, "place")?, floor: num(b, "floor")? },
        "after" => Say::After { store: sixteen("store")?, seq: num(b, "seq")? },
        "news" => {
            Say::News { seq: num(b, "seq")?, items: vec![New { id: sixteen("id")?, class: num(b, "class")?, size: num(b, "size")?, work: num(b, "work")? }] }
        }
        "want" => Say::Want { ids: vec![sixteen("id")?] },
        "item" => Say::Item { class: num(b, "class")?, bytes: bytes(b, "bytes")? },
        "hand" => Say::Hand { class: num(b, "class")?, bytes: bytes(b, "bytes")? },
        "took" => Say::Took { id: sixteen("id")?, kept: need(b, "kept")? == "1" },
        "ask" => Say::Ask { name: Identity(b32(b, "name")?) },
        "ping" => Say::Ping,
        "near" => Say::Near { names: vec![Identity(b32(b, "name")?)] },
        "where" => Say::Where { name: Identity(b32(b, "name")?) },
        "here" => Say::Here { name: Identity(b32(b, "name")?), record: bytes(b, "record")? },
        other => return Err(format!("no message {other}")),
    };
    let body = say.body();
    if Say::read(&body).as_ref() != Some(&say) {
        return Err("the frame does not read back".into());
    }
    Ok(vec![pair("body", hex(&body))])
}

/// The inputs of the vectors of the frames.
fn says() -> Vec<Block> {
    let sixteen = hex(&[0x33; 16]);
    let say = |inputs: &[(&str, &str)]| block("message_say", &inputs.iter().map(|(k, v)| (*k, (*v).to_string())).collect::<Vec<_>>());
    vec![
        say(&[("say", "open"), ("store", &sixteen), ("bits", "4"), ("place", "2952790016"), ("floor", "8")]),
        say(&[("say", "after"), ("store", &sixteen), ("seq", "300")]),
        say(&[("say", "news"), ("seq", "301"), ("id", &sixteen), ("class", "2"), ("size", "2048"), ("work", "8")]),
        say(&[("say", "want"), ("id", &sixteen)]),
        say(&[("say", "item"), ("class", "2"), ("bytes", "010203")]),
        say(&[("say", "hand"), ("class", "3"), ("bytes", "010203")]),
        say(&[("say", "took"), ("id", &sixteen), ("kept", "1")]),
        say(&[("say", "ask"), ("name", &hex(&[0x33; 32]))]),
        say(&[("say", "ping")]),
        say(&[("say", "near"), ("name", &hex(&[0x33; 32]))]),
        say(&[("say", "where"), ("name", &hex(&[0x33; 32]))]),
        say(&[("say", "here"), ("name", &hex(&[0x33; 32])), ("record", "010203")]),
    ]
}

/// The inputs of the vectors of messages.
pub(crate) fn samples() -> Vec<Block> {
    let (made, day, asks) = (("made", "1766534400".to_string()), ("day", "20446".to_string()), ("asks", "0".to_string()));
    let name = |n: &str| block("message_name", &[("person", n.into()), made.clone(), day.clone(), asks.clone()]);
    let sent = |bits: &str, mark: &str, text: &str| {
        let inputs = [
            ("from", "1".to_string()),
            ("to", "2".into()),
            made.clone(),
            day.clone(),
            asks.clone(),
            ("letter", hex(&[9; 16])),
            ("at", "1766534460".into()),
            ("mark", mark.into()),
            ("part", "0".into()),
            ("parts", "1".into()),
            ("text", text.into()),
            ("ephemeral", "7".into()),
            ("sent", "20446".into()),
            ("bits", bits.into()),
        ];
        block("message_letter", &inputs)
    };
    let mut out = vec![
        // The nonce, the last 8 bytes, is in the id of a card and not of a letter.
        block("message_id", &[("class", "0".into()), ("bytes", hex(&[1; 24]))]),
        block("message_id", &[("class", "2".into()), ("bytes", hex(&[1; 24]))]),
        block("message_id", &[("class", "2".into()), ("bytes", hex(&[[1u8; 16].as_slice(), &[2; 8]].concat()))]),
        block("message_place", &[("name", hex(&[0x33; 32])), ("bits", "32".into())]),
        block("message_place", &[("name", hex(&[0x33; 32])), ("bits", "5".into())]),
        block("message_work", &[("id", hex(&[0x33; 16])), ("nonce", "0".into())]),
        block("message_work", &[("id", hex(&[0x33; 16])), ("nonce", "333".into())]),
        name("1"),
        name("2"),
        sent("0", "text", "are you there?"),
        sent("4", "anon.note", "안녕"),
        block(
            "message_post",
            &[
                ("person", "1".into()),
                made.clone(),
                day.clone(),
                asks.clone(),
                ("at", "1766534460".into()),
                ("mark", "text".into()),
                ("text", "hello, everybody".into()),
            ],
        ),
    ];
    out.extend(says());
    let opened = opens(&out);
    out.extend(opened);
    out
}

/// The first letter as whoever it reaches has it: its reader, and another.
fn opens(out: &[Block]) -> Vec<Block> {
    let sent = out.iter().find(|b| b.kind == "message_letter").and_then(|b| letter(b).ok());
    let bytes = sent.and_then(|o| o.into_iter().find(|(k, _)| k == "bytes")).map(|(_, v)| v);
    let open = |l: &String, who: &str| block("message_open", &[("bytes", l.clone()), ("day_from", who.into())]);
    bytes.iter().flat_map(|l| [open(l, "2"), open(l, "3")]).collect()
}
