//! Vectors of the backup and the rotation record (spec/stable.md 4.1, 7.5),
//! computed here from the spec's words and not through the engine: the engine's
//! `rotation_record` is checked against these vectors in its own tests.

use crate::compute::{Out, b32, block, num, pair};
use crate::text::{Block, hex};
use n333_crypto::{Backup, SecretKey, domain, hash, sign, verify};
use n333_msg::{Head, Rotation, bound, seal};
use n333_presence::{Checkpoints, Tweak, batch_seed};
use n333_wire::{Identity, Inception, Prefix, backup_text, encode, parse_backup};

/// The document of an identity made from `backup` in epoch `created` with
/// chains of `height`, as `333-nano` makes it (the first faithful nonce).
pub(crate) fn backed_document(backup: &Backup, created: u64, height: u8) -> Option<Inception> {
    let seed = backup.seed(0);
    let key = SecretKey::derive(&seed, 0).public();
    let anchor = Checkpoints::build(&batch_seed(&seed, 0), &Tweak::new(&key, 0), u32::from(height))?.0;
    let next = backup.recovery().public().commitment();
    let mut inc = Inception { created, height, key, anchor, next, recovery: None, bridges: None, after: None, nonce: 0 };
    inc.nonce = inc.search(0, 1, 1 << 20, |id| id.prefix() == Prefix::Faithful)?;
    Some(inc)
}

/// A backup: its text, the seed of the rotation of `epoch` (and of 0, the
/// identity's first), the recovery key and the document's commitment to it.
pub(crate) fn backup(b: &Block) -> Out {
    let bytes = b32(b, "backup")?;
    let backup = Backup::from_bytes(bytes);
    let text = backup_text(&bytes);
    let spaced: String = text.chars().enumerate().flat_map(|(i, c)| (i > 0 && i % 4 == 0).then_some(' ').into_iter().chain([c])).collect();
    if parse_backup(&text.to_uppercase()) != Some(bytes) || parse_backup(&spaced) != Some(bytes) {
        return Err("the text form does not read back".into());
    }
    let recovery = backup.recovery().public();
    Ok(vec![
        pair("text", text),
        pair("seed_0", hex(backup.seed(0).as_bytes())),
        pair("seed_epoch", hex(backup.seed(num(b, "epoch")?).as_bytes())),
        pair("recovery", hex(&recovery.0)),
        pair("commitment", hex(&recovery.commitment())),
    ])
}

/// A rotation (`retire` 0) or retirement (`retire` 1) record of the identity
/// made from `backup`, made in `epoch` for the network of `genesis`.
pub(crate) fn rotation(b: &Block) -> Out {
    let backup = Backup::from_bytes(b32(b, "backup")?);
    let (created, height, epoch): (u64, u8, u64) = (num(b, "created")?, num(b, "height")?, num(b, "epoch")?);
    let doc = backed_document(&backup, created, height).ok_or("no faithful document")?;
    let to = if num::<u8>(b, "retire")? == 1 {
        None
    } else {
        let seed = backup.seed(epoch);
        let key = SecretKey::derive(&seed, 0).public();
        let batch = doc.leaf_at(epoch).ok_or("epoch before the document")?.batch;
        let anchor = Checkpoints::build(&batch_seed(&seed, batch), &Tweak::new(&key, batch), u32::from(height)).ok_or("height out of range")?.0;
        Some(Head { key: key.0.to_vec(), anchor })
    };
    let recovery = backup.recovery();
    let public = recovery.public();
    let body = Rotation { rule: 1, inception: doc.to_bytes().to_vec(), epoch, recovery: public.0.to_vec(), to };
    let dom = bound(domain::REC_ROTATE, &Identity(b32(b, "genesis")?));
    // The randomizer is PK.seed: the same backup and epoch make the same bytes.
    let randomness: [u8; 32] = public.0.first_chunk::<32>().copied().ok_or("short key")?;
    let mut failed = None;
    let signed = seal(&body, |m| match sign(&recovery, &dom, m, randomness) {
        Ok(s) => (1, s.0.to_vec()),
        Err(e) => {
            failed = Some(e.to_string());
            (1, Vec::new())
        }
    });
    if let Some(e) = failed {
        return Err(e);
    }
    verify(&public, &dom, &signed.body, 1, &signed.signature).map_err(|e| e.to_string())?;
    let record = encode(&signed);
    let new_key = body.to.as_ref().map_or_else(|| "-".to_string(), |h| hex(&h.key));
    Ok(vec![
        pair("identity", hex(&doc.identity().0)),
        pair("new_key", new_key),
        pair("body", hex(&signed.body)),
        pair("record_sha256", hex(&hash(b"", &record))),
    ])
}

/// The inputs of the backup and rotation vectors.
pub(crate) fn samples() -> Vec<Block> {
    let backup = hex(&[0x3b; 32]);
    let genesis = hex(&[0x51; 32]);
    let rec = |epoch: &str, retire: &str| {
        let inputs = [
            ("backup", backup.clone()),
            ("created", "28125000".to_string()),
            ("height", "5".to_string()),
            ("epoch", epoch.to_string()),
            ("genesis", genesis.clone()),
            ("retire", retire.to_string()),
        ];
        block("rotation", &inputs)
    };
    vec![
        block("backup", &[("backup", backup.clone()), ("epoch", "28125040".into())]),
        // Epoch 40 falls in batch 1 of a height-5 identity: the anchor is of that batch.
        rec("28125040", "0"),
        rec("28125041", "1"),
    ]
}
