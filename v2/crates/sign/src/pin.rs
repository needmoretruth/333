//! `n333-sign pin-document FILE`: the genesis's document of version 1 and its
//! commitments as the program carries them (`PINNED` in
//! `crates/run-std/src/node.rs`, spec/stable.md 12.5).
//!
//! Run on the genesis's computer with its node stopped. The node's bridges are
//! read from the file beside the identity (made there, fresh, when it has
//! none); the recovery bridges' commitments come from the backup typed on the
//! standard input (an empty line: the identity was made before backups, and
//! its own seed stands for the backup). Only commitments are printed: no
//! secret leaves the computer.

use n333_crypto::Backup;
use n333_crypto::bridge::Roots;
use std::io::BufRead as _;
use std::path::Path;

/// `[0x.., ...]` of `bytes`.
fn array(bytes: &[u8]) -> String {
    let parts: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
    format!("[{}]", parts.join(", "))
}

/// The `PINNED` constant for `pin`.
pub(crate) fn line(pin: &n333_engine::Pin) -> String {
    let (doc, bridges, recovery) = (&pin.document, &pin.bridges, &pin.recovery);
    let pair = |c: &[[u8; 32]; 2]| format!("[{}, {}]", array(&c[0]), array(&c[1]));
    format!(
        "pub const PINNED: Option<n333_engine::Pin> = Some(n333_engine::Pin {{ document: n333_wire::Inception {{ created: {}, height: {}, key: n333_crypto::PublicKey({}), anchor: {}, next: {}, recovery: None, bridges: None, nonce: {} }}, bridges: {}, recovery: {} }});",
        doc.created,
        doc.height,
        array(&doc.key.0),
        array(&doc.anchor),
        array(&doc.next),
        doc.nonce,
        pair(bridges),
        pair(recovery)
    )
}

/// Reads the identity file, its bridges and the backup, and prints the line.
pub(crate) fn pin_document(file: &str) -> Result<String, String> {
    let path = Path::new(file);
    let stored = n333_run_std::read_identity(path).map_err(|e| format!("{file}: {e}"))?;
    if stored.inception.version() != 1 {
        return Err("a document of version 2 holds its commitments itself: nothing to pin".into());
    }
    let roots = match stored.roots {
        Some(r) => r,
        None => {
            let r = Roots::from_random(crate::random()?, crate::random()?);
            n333_run_std::save_roots(path, &r).map_err(|e| format!("{file}: {e}"))?;
            r
        }
    };
    eprint!("backup (empty: made before backups): ");
    let mut typed = String::new();
    std::io::stdin().lock().read_line(&mut typed).map_err(|e| e.to_string())?;
    let backup = if typed.trim().is_empty() {
        Backup::from_bytes(*stored.seed.as_bytes())
    } else {
        n333_wire::parse_backup(&typed).map(Backup::from_bytes).ok_or("the backup does not read")?
    };
    let pin = n333_engine::Pin { document: stored.inception, bridges: roots.commitments(), recovery: backup.recovery_roots().commitments() };
    Ok(format!("{}\n# a lab build reads it from its settings:\ngenesis-document {}", line(&pin), n333_wire::hex::encode(&pin.to_bytes())))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    /// The line spells the document and commitments so that the program's
    /// constant is the same document: same bytes, same name.
    #[test]
    fn the_pinned_line_spells_the_document_and_its_commitments() {
        let (local, _) = n333_engine::Local::create_v1(n333_crypto::Seed::from_bytes([7; 32]), 28_125_000, 5).unwrap();
        let pin = n333_engine::Pin { document: local.inception, bridges: [[1; 32], [2; 32]], recovery: [[3; 32], [4; 32]] };
        let text = super::line(&pin);
        assert!(text.starts_with("pub const PINNED"));
        assert!(text.contains(&format!("nonce: {} }}", local.inception.nonce)));
        assert!(text.contains(&super::array(&[4; 32])));
        assert_eq!(n333_engine::Pin::from_bytes(&pin.to_bytes()), Some(pin));
    }
}
