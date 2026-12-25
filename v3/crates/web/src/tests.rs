#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::entropy::{Entropy, Web};
use crate::kit;
use crate::tab::{Gateway, Tab};
use n333_crypto::{domain, hash};
use n333_msg::{Address, Hello, Item, Items, Leaf, bound};
use n333_presence::{position, reaches};
use n333_wire::{Frame, Identity, Kind, Signed, decode, frame_length};
use n333_zero::board::Out;
use std::sync::atomic::{AtomicU64, Ordering};

static DRAWN: AtomicU64 = AtomicU64::new(1);

/// Counted randomness: every draw further along one sequence.
#[derive(Clone, Copy, Default)]
struct Counted;

impl Entropy for Counted {
    fn fill(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(32) {
            let h = hash(b"web.test", &DRAWN.fetch_add(1, Ordering::Relaxed).to_be_bytes());
            chunk.copy_from_slice(&h[..chunk.len()]);
        }
    }
}

const NET: u32 = 20;
const NOW: u64 = 1_800_000_000;

fn genesis() -> Identity {
    Identity([7; 32])
}

fn frame(bin: &[u8], from: usize, to: usize) -> Frame {
    let bytes = &bin[from..to];
    let len = frame_length(bytes[..4].try_into().unwrap()).unwrap();
    assert_eq!(len + 4, bytes.len());
    Frame { kind: u16::from_be_bytes([bytes[4], bytes[5]]), body: bytes[6..].to_vec() }
}

fn field(json: &str, name: &str) -> usize {
    let at = json.find(&format!("\"{name}\": ")).unwrap() + name.len() + 4;
    json[at..].split([',', '\n', ']']).next().unwrap().trim_start_matches('[').parse().unwrap()
}

/// The `[epoch, offset, length]` of each record `kit.json` names.
fn records(json: &str) -> Vec<[usize; 3]> {
    let at = json.find("\"records\": [").unwrap() + 12;
    let list = &json[at..at + json[at..].find("]],").unwrap() + 1];
    list.split("], [")
        .map(|r| {
            let n: Vec<usize> = r.trim_matches(['[', ']']).split(", ").map(|n| n.parse().unwrap()).collect();
            [n[0], n[1], n[2]]
        })
        .collect()
}

/// A Worker's kit: records its network takes, signed ahead, and for each epoch
/// a Hello of that epoch and a leaf that hashes down to the document's anchor.
#[test]
fn a_kit_holds_records_ahead_and_every_epoch_s_leaf() {
    let to = kit::Making { net: NET, genesis: genesis(), contacts: &["10.33.0.11:3333".into()], now: NOW, count: 200 };
    let made = kit::make([3; 32], &to, &mut Web(Counted)).unwrap();
    let (json, bin) = (&made.json, &made.bin);
    let (first, count, table, frames) = (field(json, "first") as u64, field(json, "count"), field(json, "table"), field(json, "frames"));
    assert_eq!((first, count), (NOW / u64::from(NET), 200));
    let named = records(json);
    assert_eq!(named.iter().map(|r| r[0] as u64).collect::<Vec<_>>(), [first, first + 90, first + 180]);
    let dom = bound(domain::REC_ADDR, &genesis());
    let mut doc = None;
    for [epoch, at, len] in named {
        let items: Items = decode(&frame(bin, at, at + len).body).unwrap();
        let Item { kind, bytes } = &items.items[0];
        assert_eq!(*kind, Kind::Address.number());
        let signed: Signed = decode(bytes).unwrap();
        let address: Address = decode(&signed.body).unwrap();
        assert_eq!((address.epoch, address.addr.as_deref()), (epoch as u64, None));
        let inception = n333_wire::Inception::from_bytes(&address.inception).unwrap();
        assert_eq!(inception.identity(), made.identity);
        assert!(n333_crypto::verify(&inception.key, &dom, &signed.body, signed.scheme, &signed.signature).is_ok());
        doc = Some(inception);
    }
    let doc = doc.unwrap();
    let bye = frame(bin, field(json, "bye"), table);
    assert_eq!(bye.kind, Kind::Bye.number());
    let offset = |i: usize| frames + u32::from_be_bytes(bin[table + 4 * i..table + 4 * i + 4].try_into().unwrap()) as usize;
    let tweak = doc.tweak(0);
    for i in 0..count {
        let hello: Hello = decode(&frame(bin, offset(2 * i), offset(2 * i + 1)).body).unwrap();
        let leaf: Leaf = decode(&frame(bin, offset(2 * i + 1), offset(2 * i + 2)).body).unwrap();
        let epoch = first + i as u64;
        assert_eq!((hello.epoch, hello.net, hello.identity, hello.genesis), (epoch, NET, Some(made.identity), Some(genesis())));
        assert_eq!((leaf.epoch, leaf.identity), (epoch, made.identity));
        let at = position(doc.leaf_at(epoch).unwrap().index);
        assert!(reaches(&tweak, &leaf.value, at, &doc.anchor, 0), "the leaf of epoch {epoch} does not check");
    }
    assert_eq!(offset(2 * count), bin.len());
}

/// A tab dials its gateway's node and no other address, and opens again from
/// what it kept as the same identity.
#[test]
fn a_tab_dials_its_gateway_and_opens_again_as_itself() {
    let node = Identity([9; 32]);
    let gateway = Gateway::parse(&format!("{}@10.33.0.11:3335", node.text())).unwrap();
    assert!(Gateway::parse("333@nowhere").is_none());
    let mut tab = Tab::<Counted>::create(NET, genesis(), core::slice::from_ref(&gateway), NOW).unwrap();
    assert!(tab.identity().text().starts_with("333"));
    assert!(tab.backup().starts_with("333backup1 "));
    tab.board_mut().tick(NOW + 1);
    let mut opened = Vec::new();
    while let Some(out) = tab.next_out() {
        if let Out::Open { addr, .. } = out {
            opened.push(addr);
        }
    }
    assert!(!opened.is_empty() && opened.iter().all(|a| a == "10.33.0.11:3335"), "{opened:?}");
    let (kept, journal) = (tab.kept(), tab.journal());
    let again = Tab::<Counted>::open(&kept, journal, &[gateway], NOW + 2).unwrap();
    assert_eq!(again.identity(), tab.identity());
    assert_eq!(again.backup(), tab.backup());
}
