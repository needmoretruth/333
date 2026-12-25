use super::*;
use alloc::string::ToString;
use n333_crypto::Backup;
use n333_engine::{Order, recovery_record};

struct Real;

impl Platform for Real {
    fn random(&mut self) -> [u8; 32] {
        [7; 32]
    }
}

const NETWORK: Identity = Identity([0x33; 32]);

fn print(bytes: &[u8]) -> Print {
    let mut p = Printer::default();
    for piece in bytes.chunks(3) {
        p.update(piece);
    }
    p.finish()
}

fn claim(name: Identity) -> Claim {
    Claim { name, print: print(b"a letter of the court"), called: "letter.pdf".to_string(), made: 1_760_000_000 }
}

#[test]
fn a_name_signs_a_file_and_the_signature_holds_by_itself() {
    let (local, _) = Local::create_from(&Backup::from_bytes([7; 32]), 9, 4, Suite::One).unwrap();
    let said = claim(local.id);
    let bytes = make(&local, &NETWORK, None, &said, &mut Real).unwrap();
    let c = read(&bytes).unwrap();
    assert_eq!((&c.claim, c.genesis, c.generation, &c.key.1), (&said, NETWORK, 0, local.public()));
    assert_eq!(c.claim.print, print(b"a letter of the court"));
    assert_ne!(c.claim.print, print(b"a letter of the Court"));

    // Anybody's name over somebody else's key is not handed out, nor taken.
    let (other, _) = Local::create_from(&Backup::from_bytes([8; 32]), 9, 4, Suite::One).unwrap();
    assert!(make(&other, &NETWORK, None, &said, &mut Real).is_none());
    // What it says cannot be changed after it was signed.
    let s: Sealed = decode(body(&bytes, MAGIC, VERSION).unwrap()).unwrap();
    let again = |s: &Sealed| [MAGIC, &[VERSION], &encode(s)].concat();
    let forged = |claim: &Claim| read(&again(&Sealed { signed: Signed { body: encode(claim), ..s.signed.clone() }, ..s.clone() }));
    assert_eq!(forged(&said).unwrap().claim, said);
    assert_eq!(forged(&Claim { made: said.made - 1, ..said.clone() }), Err(Fault::Forged));
    assert_eq!(forged(&Claim { name: other.id, ..said.clone() }), Err(Fault::Forged));
    // Another network's name of the same document is another name.
    assert_eq!(read(&again(&Sealed { genesis: Identity([1; 32]), ..s.clone() })), Err(Fault::Forged));
    assert_eq!(read(b"%PDF-1.7"), Err(Fault::Other));
    assert_eq!(read(&bytes[..1000]), Err(Fault::Broken));
    assert_eq!(read(&[MAGIC, &[2, 0]].concat()), Err(Fault::Newer));
}

#[test]
fn after_a_change_of_key_the_signature_brings_the_proof_of_it() {
    let backup = Backup::from_bytes([7; 32]);
    let (first, _) = Local::create_from(&backup, 9, 4, Suite::One).unwrap();
    let doc = first.inception;
    let order = Order { inception: &doc, recovery: &doc.recovery.unwrap(), generation: Some(1), suite: Suite::One, epoch: 12, genesis: &NETWORK, rule: 1 };
    let (record, made) = recovery_record(&backup, &order).unwrap();
    let now = made.unwrap().0;
    let said = claim(first.id);
    let bytes = make(&now, &NETWORK, Some(&record), &said, &mut Real).unwrap();
    let c = read(&bytes).unwrap();
    assert_eq!((c.generation, &c.key.1), (1, now.public()));
    assert!(make(&now, &NETWORK, None, &said, &mut Real).is_none(), "the document alone does not prove the new key");
    // Another backup's recovery moves no name of this one.
    let thief = Backup::from_bytes([9; 32]);
    let (theirs, _) = Local::create_from(&thief, 9, 4, Suite::One).unwrap();
    let order = Order { inception: &theirs.inception, recovery: &theirs.inception.recovery.unwrap(), ..order };
    let (record, made) = recovery_record(&thief, &order).unwrap();
    assert!(make(&made.unwrap().0, &NETWORK, Some(&record), &said, &mut Real).is_none());
}

#[test]
fn a_signature_on_a_file_is_no_record_of_the_network() {
    // Somebody hands over a file that is the very body of a record: what is signed
    // is a claim of its hashes, and under a domain no record has.
    let (local, _) = Local::create_from(&Backup::from_bytes([7; 32]), 9, 4, Suite::One).unwrap();
    let bytes = make(&local, &NETWORK, None, &claim(local.id), &mut Real).unwrap();
    let s: Sealed = decode(body(&bytes, MAGIC, VERSION).unwrap()).unwrap();
    for dom in [domain::REC_ADDR, domain::REC_BATCH, domain::REC_CROSS, domain::REC_CROSS_KEY, domain::REC_RECOVER_KEY, domain::REC_RENAME, domain::MANIFEST] {
        assert!(verify(local.public(), &bound(dom, &NETWORK), &s.signed.body, s.signed.scheme, &s.signed.signature).is_err());
    }
}
