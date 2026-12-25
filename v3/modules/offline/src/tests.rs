//! Two homes, one that never meets a network, and the files between them.

use crate::own::Own;
use crate::pack::{Answer, Pack};
use crate::{answer, beside, files, sign};
use n333_crypto::{Backup, Suite};
use n333_engine::{Journal, Local};
use n333_msg::Item;
use n333_offline::ask::{Ask, Wish};
use n333_run_std::{Home, open, unix_now};
use n333_wire::Identity;
use std::path::{Path, PathBuf};

const NET: u32 = 19_980;

/// The name that began the network here.
fn genesis() -> Identity {
    let mut id = [7; 32];
    id[..2].copy_from_slice(&[0x33, 0x37]);
    Identity(id)
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("n333-offline-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A home whose name comes of `backup`.
fn home(dir: &Path, backup: [u8; 32], offline: bool) -> Identity {
    let home = Home::new(dir.to_path_buf());
    home.set_offline(offline).unwrap();
    let s = n333_run_std::Settings { net: NET, genesis: Some(genesis().text()), ..home.settings().unwrap() };
    home.save_settings(&s).unwrap();
    let epoch = n333_rules::epoch_at(unix_now(), NET);
    let (l, marks) = Local::create_from(&Backup::from_bytes(backup), epoch, s.height, Suite::One).unwrap();
    home.save_identity(l.seed(), &l.inception, l.roots()).unwrap();
    open(&home).unwrap().journal_mut().put(&Local::chain_key(&l.id, 0), &marks);
    l.id
}

fn quiet(_: u64, _: u64) {}

fn code(t: &crate::say::Trouble) -> String {
    t.line().split(' ').nth(1).unwrap().to_string()
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
}

/// The name and the word the module says to its node first, over pipes as with one.
fn state(rt: &tokio::runtime::Runtime, home: &Path) -> String {
    use n333_modkit::frame::{self, Message, STATE, STOP};
    let (mut from, module_out) = std::io::pipe().unwrap();
    let (module_in, mut to) = std::io::pipe().unwrap();
    let node = std::thread::spawn(move || {
        let said = frame::read(&mut from).unwrap().unwrap();
        frame::write(&mut to, &Message::new(STOP)).unwrap();
        assert_eq!(said.kind, STATE);
        said.get("kit").unwrap().rsplitn(3, ' ').last().unwrap().to_string()
    });
    let mut link = n333_modkit::Link::over(module_in, module_out);
    rt.block_on(beside::tend(&mut link, home));
    node.join().unwrap()
}

#[test]
fn prayers_made_there_are_taken_here_once_and_never_older_ones() {
    let dir = folder("prayers");
    let (cold, warm) = (dir.join("cold"), dir.join("warm"));
    let id = home(&cold, [1; 32], true);
    home(&warm, [2; 32], false);
    let file = dir.join("a.333pray");
    let said = answer::prayers(&cold, Some(30), Some(&file), &quiet).unwrap();
    assert_eq!(said.get("name"), Some(id.text().as_str()));
    assert_eq!(code(&answer::prayers(&warm, Some(30), None, &quiet).unwrap_err()), "not-offline");
    let p = Pack::read(&file).unwrap().unwrap();
    assert_eq!((p.kits.len(), p.reads()[0].count), (1, 30 * 86_400 / NET));
    // Never into the computer it came from.
    assert_eq!(code(&beside::look(&cold, &p).fault().unwrap()), "for-the-other");
    let rt = rt();
    let took = rt.block_on(beside::take(&warm, &p)).unwrap();
    assert_eq!((took.names(), took.get("node")), (vec![id.text().as_str()], Some("off")));
    assert_eq!(code(&rt.block_on(beside::take(&warm, &p)).unwrap_err()), "again");
    // One made before it, and one of a clock that is ahead or long behind.
    let made = |to: u64| {
        let mut p = p.clone();
        let k = &mut p.kits[0];
        k.json = k.json.replace(&format!("\"made\": {}", crate::tests::made(&k.json)), &format!("\"made\": {to}"));
        p
    };
    assert_eq!(code(&rt.block_on(beside::take(&warm, &made(5))).unwrap_err()), "older");
    assert!(files::kit(&warm, &id).is_some());
    assert_eq!(state(&rt, &warm), format!("{} waiting", id.text()));
    rt.block_on(beside::leave(&warm, &id)).unwrap();
    assert!(files::kit(&warm, &id).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

fn made(json: &str) -> String {
    json.split("\"made\": ").nth(1).unwrap().split(',').next().unwrap().to_string()
}

#[test]
fn a_request_is_believed_only_as_far_as_it_proves() {
    let dir = folder("asks");
    let cold = dir.join("cold");
    let id = home(&cold, [1; 32], true);
    let own = Own::still(&cold).unwrap();
    let doc = own.documents[0].0;
    let ask =
        |wish, net, genesis, doc, generation, records: &[Item]| Ask::new([4; 16], wish, unix_now(), (net, genesis), &[(doc, generation)], records.to_vec());
    let genesis = genesis();
    let judge = |a: &Ask| answer::judge(&cold, a).map_err(|t| code(&t));
    assert_eq!(judge(&ask(Wish::Key, NET, genesis, doc, 0, &[])), Ok(answer::Act::Turn));
    assert_eq!(judge(&ask(Wish::Prayers, NET, genesis, doc, 0, &[])), Ok(answer::Act::Export("more")));
    assert_eq!(judge(&ask(Wish::Key, 60, genesis, doc, 0, &[])), Err("other-network".into()));
    assert_eq!(judge(&ask(Wish::Key, NET, Identity([8; 32]), doc, 0, &[])), Err("other-network".into()));
    // It says the key was changed three times, and proves none of it.
    assert_eq!(judge(&ask(Wish::Key, NET, genesis, doc, 3, &[])), Err("false".into()));
    let other = Local::create_from(&Backup::from_bytes([9; 32]), 100, 20, Suite::One).unwrap().0.inception;
    assert_eq!(judge(&ask(Wish::Key, NET, genesis, other, 0, &[])), Err("other-name".into()));
    // Whoever else has the backup changed the key: this one signs nothing more.
    let made = |generation| {
        let order = n333_engine::Order {
            generation: Some(generation),
            suite: Suite::One,
            epoch: n333_rules::epoch_at(unix_now(), NET),
            genesis: &genesis,
            rule: n333_rules::BASE_RULE,
            inception: &doc,
            recovery: &doc.recovery.unwrap(),
        };
        let (bytes, _) = n333_engine::recovery_record(&Backup::from_bytes([1; 32]), &order).unwrap();
        Item { kind: n333_wire::Kind::Recovery.number(), bytes }
    };
    assert_eq!(judge(&ask(Wish::Key, NET, genesis, doc, 1, &[made(1)])), Err("leaked".into()));
    // A name that comes to a computer that has none: only what the records prove.
    let fresh = dir.join("fresh");
    std::fs::create_dir_all(&fresh).unwrap();
    let h = Home::new(fresh.clone());
    h.save_settings(&n333_run_std::Settings { net: NET, genesis: Some(genesis.text()), ..h.settings().unwrap() }).unwrap();
    let bring = |generation, records: &[Item]| answer::judge(&fresh, &ask(Wish::Bring, NET, genesis, doc, generation, records)).map_err(|t| code(&t));
    assert_eq!(bring(1, &[made(1)]), Ok(answer::Act::Restore(vec![(doc, 1)])));
    assert_eq!(bring(30, &[made(1)]), Err("false".into()));
    assert_eq!(bring(0, &[made(1)]), Err("false".into()));
    assert_eq!(answer::judge(&fresh, &ask(Wish::Key, NET, genesis, doc, 0, &[])).map_err(|t| code(&t)), Err("not-here".into()));
    let _ = id;
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_is_signed_and_checked_and_a_changed_one_told() {
    let dir = folder("sign");
    let cold = dir.join("cold");
    let id = home(&cold, [3; 32], true);
    let file = dir.join("letter.txt");
    std::fs::write(&file, b"hello").unwrap();
    let rt = rt();
    let said = rt.block_on(sign::sign(&cold, &file, None)).unwrap();
    let sig = PathBuf::from(said.get("signed").unwrap());
    assert_eq!(sig, dir.join("letter.txt.333sig"));
    let nowhere = dir.join("nobody");
    let check = |file: Option<&Path>| rt.block_on(sign::check(&nowhere, &sig, file)).unwrap();
    // It lies beside its file, and needs no name and no network of this computer.
    assert_eq!((check(None).get("file"), check(None).get("name")), (Some("same"), Some(id.text().as_str())));
    std::fs::write(&file, b"hellO").unwrap();
    assert_eq!(check(None).get("file"), Some("changed"));
    let other = dir.join("other");
    std::fs::write(&other, b"hello").unwrap();
    assert_eq!(check(Some(&other)).get("file"), Some("same"));
    let mut bytes = std::fs::read(&sig).unwrap();
    let n = bytes.len() - 100;
    bytes[n] ^= 1;
    std::fs::write(&sig, bytes).unwrap();
    assert_eq!(code(&rt.block_on(sign::check(&nowhere, &sig, None)).unwrap_err()), "forged");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_answer_reads_back() {
    let dir = folder("pack");
    let a = Answer { ask: [5; 16], wish: Wish::Move(0), was: vec![Identity([3; 32])] };
    let p = Pack { kits: vec![], records: vec![Item { kind: 9, bytes: vec![1, 2, 3] }], answer: Some(a.clone()) };
    let file = dir.join("x");
    std::fs::write(&file, p.to_bytes().unwrap()).unwrap();
    let back = Pack::read(&file).unwrap().unwrap();
    assert_eq!((back.records, back.answer), (p.records, Some(a)));
    // Cut off, it is no zip any more.
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, &bytes[..bytes.len() - 30]).unwrap();
    assert!(Pack::read(&file).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
