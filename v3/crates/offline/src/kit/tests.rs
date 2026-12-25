use super::*;
use n333_crypto::{Seed, domain};
use n333_msg::bound;

const NET: u32 = 64;
const NOW: u64 = 64_000;

/// Signs cheaply: these tests look at what a kit holds, not at its signatures.
struct Cheap;

impl Platform for Cheap {
    fn random(&mut self) -> [u8; 32] {
        [7; 32]
    }

    fn sign(&mut self, _: &n333_crypto::SecretKey, dom: &[u8], body: &[u8]) -> (u8, Vec<u8>) {
        (1, [dom, &body[..8]].concat())
    }
}

fn making(count: u32) -> Making<'static> {
    Making { net: NET, genesis: Identity([0x33; 32]), contacts: &[], now: NOW, count }
}

fn local(height: u8) -> (Local, Vec<u8>) {
    Local::create(Seed::from_bytes([5; 32]), 1_000, height).unwrap()
}

#[test]
fn a_kit_gives_back_every_epochs_prayer_and_no_other() {
    let (local, upper) = local(10);
    let made = of(&local, &upper, &making(200), &mut Cheap).unwrap();
    let kit = read(&made.json, made.bin.clone()).unwrap();
    assert_eq!((kit.identity, kit.first, kit.count, kit.end(), kit.made), (local.id, 1_000, 200, 1_200, NOW));
    for epoch in [1_000, 1_089, 1_090, 1_199] {
        let p = kit.prayer(epoch).unwrap();
        assert_eq!(Some(p.value), local.value(epoch, &upper));
        assert_eq!(p.next, local.value(epoch + 1, &upper).filter(|_| epoch < 1_199), "the last one has none after it");
        let stated = open_canonical::<Address>(&p.address).unwrap();
        assert_eq!(stated.body.epoch, 1_000 + (epoch - 1_000) / AHEAD * AHEAD);
        assert!(stated.signed.signature.starts_with(&bound(domain::REC_ADDR, &kit.genesis)));
    }
    assert!(kit.prayer(999).is_none() && kit.prayer(1_200).is_none());
}

#[test]
fn a_kit_of_a_key_that_was_changed_reaches_the_chain_of_the_new_one() {
    let backup = Backup::from_bytes([5; 32]);
    let (first, _) = Local::create_from(&backup, 990, 10, n333_crypto::Suite::One).unwrap();
    let suite = first.suite();
    let (now, anchor, upper) = Local::recovered(backup.recovery_seed(1, suite), backup.roots_after(1), first.inception, suite, 1_000).unwrap();
    let made = of(&now, &upper, &making(120), &mut Cheap).unwrap();
    let kit = read(&made.json, made.bin).unwrap();
    for epoch in [1_000, 1_001, 1_119] {
        let at = first.inception.leaf_at(epoch).unwrap();
        let tweak = Tweak::in_suite(suite, now.public(), at.batch);
        assert_eq!(tweak.walk(kit.prayer(epoch).unwrap().value, position(at.index), 0), anchor, "{epoch}");
    }
}

#[test]
fn a_kit_ends_with_the_chain_and_a_damaged_one_is_none() {
    let (local, upper) = local(6);
    let made = of(&local, &upper, &making(500), &mut Cheap).unwrap();
    let kit = read(&made.json, made.bin.clone()).unwrap();
    assert_eq!(kit.count, 64, "a chain of 2^6 epochs");
    assert!(read(&made.json, made.bin[..made.bin.len() - 1].to_vec()).is_none());
    assert!(read("{}", made.bin.clone()).is_none());
    assert!(read(&made.json.replace("\"count\": 64", "\"count\": 65"), made.bin.clone()).is_none());
    let (other, _) = Local::create(Seed::from_bytes([6; 32]), 1_000, 6).unwrap();
    assert!(read(&made.json.replace(&local.id.text(), &other.id.text()), made.bin).is_none(), "another name over its prayers");
}

#[test]
fn records_go_in_a_file_one_after_another() {
    let items = [Item { kind: 5, bytes: vec![1; 9] }, Item { kind: 7, bytes: vec![2; 300] }];
    let bytes = frames_of(&items);
    assert_eq!(records_of(&bytes).unwrap(), items);
    assert_eq!(records_of(&[]).unwrap(), []);
    assert!(records_of(&bytes[..bytes.len() - 1]).is_none());
}
