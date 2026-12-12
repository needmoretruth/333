#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::cast_possible_truncation)]

use super::*;
use crate::flash::MemFlash;
use n333_crypto::PublicKey;
use n333_msg::Address;
use n333_wire::{Signed, encode};

/// A signed-looking address record of identity number `who`, stated in `epoch`,
/// with a signature as long as a real one.
fn address(who: u8, epoch: u64) -> Vec<u8> {
    let inc =
        Inception { created: 1, height: 5, key: PublicKey([who; 64]), anchor: [0; 32], next: [0; 32], recovery: None, bridges: None, after: None, nonce: 0 };
    let a = Address { rule: 1, epoch, inception: inc.to_bytes().to_vec(), addr: None, key: None, only: false, offers: Vec::new() };
    encode(&Signed { body: encode(&a), scheme: 1, signature: vec![who; 29_792] })
}

fn all(j: &FlashJournal<MemFlash>, log: Log) -> Vec<Vec<u8>> {
    j.positions(log).into_iter().map(|p| j.read(log, p).unwrap()).collect()
}

#[test]
fn records_and_values_survive_a_restart() {
    let mut j = FlashJournal::open(MemFlash::new(8));
    assert_eq!(j.append(Log::Inception, b"one"), Some(0));
    assert_eq!(j.append(Log::Inception, b"two!!"), Some(1));
    assert_eq!(j.append(Log::Leaves(7), &[1; 100]), Some(0));
    assert_eq!(j.append(Log::Leaves(8), &[2; 100]), Some(0));
    j.put("genesis", &[3; 32]);
    j.put("watch", &[4; 5000]);
    j.put("watch", &[5; 6000]);
    j.put("gone", b"x");
    j.remove("gone");
    j.forget(7);
    let j = FlashJournal::open(j.flash.clone());
    assert_eq!(all(&j, Log::Inception), vec![b"one".to_vec(), b"two!!".to_vec()]);
    assert_eq!(j.epochs(), vec![8]);
    assert_eq!(j.get("watch"), Some(vec![5; 6000]));
    assert_eq!(j.get("genesis"), Some(vec![3; 32]));
    assert_eq!(j.get("gone"), None);
    assert_eq!(j.size(Log::Inception, 1), Some(5));
}

#[test]
fn a_newer_address_record_replaces_the_older_one_of_its_identity() {
    let mut j = FlashJournal::open(MemFlash::new(8));
    let p1 = j.append(Log::Address, &address(1, 10)).unwrap();
    let p2 = j.append(Log::Address, &address(2, 10)).unwrap();
    let p3 = j.append(Log::Address, &address(1, 20)).unwrap();
    assert_eq!(j.positions(Log::Address), vec![p2, p3]);
    assert_eq!(j.read(Log::Address, p1), None);
    let j = FlashJournal::open(j.flash.clone());
    assert_eq!(j.positions(Log::Address), vec![p2, p3], "the same after a restart");
    assert_eq!(j.read(Log::Address, p3), Some(address(1, 20)));
}

/// A year of a small node at a tenth of the scale: identities re-sign, leaves come
/// and go, the watch table is rewritten every epoch. The journal must keep going
/// on 10 blocks, erase as it goes, and read back the same after a restart.
#[test]
fn the_flash_is_reused_and_nothing_live_is_lost() {
    let mut j = FlashJournal::open(MemFlash::new(10));
    for i in 0..4u8 {
        j.append(Log::Inception, &[i; 146]).unwrap();
    }
    for epoch in 0..400u64 {
        for i in 0..30u8 {
            j.append(Log::Leaves(epoch), &[i ^ epoch as u8; 104]).unwrap();
        }
        if epoch >= 2 {
            j.forget(epoch - 2);
        }
        j.put("watch", &vec![epoch as u8; 9_000]);
        if epoch % 20 == 0 {
            for who in 1..=4u8 {
                j.append(Log::Address, &address(who, epoch)).unwrap();
            }
        }
        assert_eq!(j.failures, 0, "epoch {epoch}");
    }
    assert!(j.flash.erased > 20, "blocks were reused: {}", j.flash.erased);
    let check = |j: &FlashJournal<MemFlash>| {
        assert_eq!(j.epochs(), vec![398, 399]);
        assert_eq!(all(j, Log::Leaves(399)).len(), 30);
        assert_eq!(j.get("watch"), Some(vec![399u16 as u8; 9_000]));
        assert_eq!(all(j, Log::Inception), (0..4u8).map(|i| vec![i; 146]).collect::<Vec<_>>());
        let addrs = all(j, Log::Address);
        assert_eq!(addrs, (1..=4u8).map(|w| address(w, 380)).collect::<Vec<_>>());
    };
    check(&j);
    check(&FlashJournal::open(j.flash.clone()));
}

#[test]
fn a_power_cut_loses_only_the_entry_being_written() {
    for cut in 1..40u32 {
        let mut j = FlashJournal::open(MemFlash::new(4));
        j.put("genesis", &[9; 32]);
        j.append(Log::Inception, &[1; 146]).unwrap();
        let mut f = j.flash.clone();
        f.writes_left = Some(cut);
        let mut j = FlashJournal::open(f);
        for k in 0..20u8 {
            j.append(Log::Inception, &[k; 3000]);
        }
        let mut f = j.flash.clone();
        f.writes_left = None;
        let mut j = FlashJournal::open(f);
        assert_eq!(j.get("genesis"), Some(vec![9; 32]), "cut {cut}");
        let got = all(&j, Log::Inception);
        assert_eq!(got.first(), Some(&vec![1; 146]), "cut {cut}");
        for (k, r) in got.iter().skip(1).enumerate() {
            assert_eq!(r, &vec![k as u8; 3000], "cut {cut}: whole entries come back in order");
        }
        let p = j.append(Log::Inception, b"after").unwrap();
        assert_eq!(j.read(Log::Inception, p), Some(b"after".to_vec()), "cut {cut}: writing goes on");
    }
}

#[test]
fn a_full_journal_refuses_and_stays_readable() {
    let mut j = FlashJournal::open(MemFlash::new(5));
    let mut n = 0u32;
    while j.append(Log::Inception, &[n as u8; 20_000]).is_some() {
        n += 1;
        assert!(n < 100);
    }
    assert!(n >= 6, "three usable blocks hold six: {n}");
    assert!(j.failures > 0);
    assert_eq!(all(&j, Log::Inception).len(), n as usize);
    assert_eq!(all(&FlashJournal::open(j.flash.clone()), Log::Inception).len(), n as usize);
}

#[test]
fn flash_left_by_another_program_is_erased_before_use() {
    let mut f = MemFlash::new(4);
    assert!(f.write(0, &[0x12; 64]));
    assert!(f.write(BLOCK + 100, &[0; 8]));
    let mut j = FlashJournal::open(f);
    for k in 0..12u8 {
        j.append(Log::Inception, &[k; 10_000]).unwrap();
    }
    let j = FlashJournal::open(j.flash.clone());
    assert_eq!(all(&j, Log::Inception).len(), 12);
}
