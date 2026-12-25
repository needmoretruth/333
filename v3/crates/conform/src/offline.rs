//! Vectors of files that go by hand (spec/offline.md): the print of a file, a
//! signature on one, made and read, and a request.
//!
//! A person is one byte: the backup is that byte repeated and the name is made of it
//! in epoch 5 with a chain of height 4. `generation` 1 is the same name after its
//! backup changed its key in epoch 9. Every random choice of a signature is zero.

use crate::compute::{Out, b32, block, bytes, need, num, pair};
use crate::text::{Block, hex};
use n333_crypto::{Backup, SecretKey, Suite, sign};
use n333_engine::{Local, Order, Platform, recovery_record};
use n333_msg::Item;
use n333_offline::ask::{Ask, Wish};
use n333_offline::signature::{Claim, Print, Printer, make, read};
use n333_rules::BASE_RULE;
use n333_wire::{Identity, Kind};

/// Signs with no randomness.
struct Fixed;

impl Platform for Fixed {
    fn random(&mut self) -> [u8; 32] {
        [0; 32]
    }

    fn sign(&mut self, key: &SecretKey, domain: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        sign(key, domain, body, [0; 32]).map_or((0, Vec::new()), |s| (key.scheme().number(), s.0.into_vec()))
    }
}

pub(crate) fn compute(b: &Block) -> Out {
    match b.kind.as_str() {
        "file_print" => {
            let p = print(&bytes(b, "data")?);
            Ok(vec![pair("size", p.size.to_string()), pair("sha256", hex(&p.sha256)), pair("sha3", hex(&p.sha3))])
        }
        "file_signature" => signature(b),
        "file_check" => check(&bytes(b, "bytes")?),
        "file_ask" => ask(b),
        other => Err(format!("unknown vector kind {other}")),
    }
}

fn print(data: &[u8]) -> Print {
    let mut p = Printer::default();
    p.update(data);
    p.finish()
}

/// The name of one byte, its key in use and the record that brought that key.
fn person(n: u8, generation: u8, genesis: &Identity) -> Option<(Local, Option<Vec<u8>>)> {
    let backup = Backup::from_bytes([n; 32]);
    let (local, _) = Local::create_from(&backup, 5, 4, Suite::One)?;
    if generation == 0 {
        return Some((local, None));
    }
    let recovery = local.inception.recovery?;
    let order = Order { inception: &local.inception, recovery: &recovery, generation: Some(generation), suite: Suite::One, epoch: 9, genesis, rule: BASE_RULE };
    let (record, made) = recovery_record(&backup, &order)?;
    Some((made?.0, Some(record)))
}

fn signature(b: &Block) -> Out {
    let genesis = Identity(b32(b, "genesis")?);
    let (local, record) = person(num(b, "person")?, num(b, "generation")?, &genesis).ok_or("no such name")?;
    let claim = Claim { name: local.id, print: print(&bytes(b, "data")?), called: need(b, "called")?.into(), made: num(b, "made")? };
    let file = make(&local, &genesis, record.as_deref(), &claim, &mut Fixed).ok_or("no such signature")?;
    let mut out = vec![pair("length", file.len().to_string()), pair("file_sha256", hex(&print(&file).sha256))];
    out.extend(check(&file)?);
    Ok(out)
}

/// What a signature's file says, once everything in it held.
fn check(file: &[u8]) -> Out {
    let c = read(file).map_err(|f| format!("{f:?}"))?;
    Ok(vec![
        pair("name", hex(&c.claim.name.0)),
        pair("size", c.claim.print.size.to_string()),
        pair("sha256", hex(&c.claim.print.sha256)),
        pair("sha3", hex(&c.claim.print.sha3)),
        pair("called", c.claim.called),
        pair("made", c.claim.made.to_string()),
        pair("genesis", hex(&c.genesis.0)),
        pair("scheme", c.key.0.to_string()),
        pair("key", hex(&c.key.1.0)),
        pair("at_generation", c.generation.to_string()),
    ])
}

fn ask(b: &Block) -> Out {
    let genesis = Identity(b32(b, "genesis")?);
    let (local, record) = person(num(b, "person")?, num(b, "generation")?, &genesis).ok_or("no such name")?;
    let id = bytes(b, "id")?.try_into().map_err(|_| "id is not 16 bytes")?;
    let wish = match need(b, "wish")? {
        "bring" => Wish::Bring,
        "prayers" => Wish::Prayers,
        "key" => Wish::Key,
        "move" => Wish::Move(num(b, "threes")?),
        "end" => Wish::End,
        other => return Err(format!("no such wish: {other}")),
    };
    let records = record.into_iter().map(|bytes| Item { kind: Kind::Recovery.number(), bytes }).collect();
    let ask = Ask::new(id, wish, num(b, "made")?, (num(b, "net")?, genesis), &[(local.inception, num(b, "generation")?)], records);
    let file = ask.to_bytes();
    if Ask::from_bytes(&file).as_ref() != Ok(&ask) {
        return Err("the request does not read back".into());
    }
    let mut out = vec![pair("length", file.len().to_string()), pair("file_sha256", hex(&print(&file).sha256))];
    // Without a record it is short enough to give whole.
    if file.len() < 1000 {
        out.push(pair("file", hex(&file)));
    }
    Ok(out)
}

/// A block whose inputs are all words written here.
fn case(kind: &str, inputs: &[(&str, &str)]) -> Block {
    block(kind, &inputs.iter().map(|(k, v)| (*k, (*v).to_string())).collect::<Vec<_>>())
}

pub(crate) fn samples() -> Vec<Block> {
    let genesis = hex(&[0x33; 32]);
    let g = genesis.as_str();
    let sign = |generation, data: &str, called| {
        case("file_signature", &[("person", "7"), ("generation", generation), ("genesis", g), ("data", data), ("called", called), ("made", "1798156800")])
    };
    let ask = |wish, generation, threes| {
        case(
            "file_ask",
            &[
                ("person", "7"),
                ("generation", generation),
                ("genesis", g),
                ("id", "000102030405060708090a0b0c0d0e0f"),
                ("wish", wish),
                ("threes", threes),
                ("net", "19980"),
                ("made", "1798156800"),
            ],
        )
    };
    let whole = person(8, 0, &Identity([0x33; 32]))
        .and_then(|(l, _)| make(&l, &Identity([0x33; 32]), None, &Claim { name: l.id, print: print(b"333"), called: "333.txt".into(), made: 7 }, &mut Fixed))
        .map(|f| hex(&f))
        .unwrap_or_default();
    vec![
        case("file_print", &[("data", "")]),
        case("file_print", &[("data", "333333")]),
        sign("0", "68656c6c6f", "hello.txt"),
        sign("1", "68656c6c6f", "hello.txt"),
        sign("0", "", "비어 있음.pdf"),
        case("file_check", &[("bytes", whole.as_str())]),
        ask("bring", "0", "0"),
        ask("prayers", "0", "0"),
        ask("key", "1", "0"),
        ask("move", "0", "5"),
        ask("end", "0", "0"),
    ]
}
