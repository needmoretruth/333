//! Snapshots (spec/archive.md): a full archive's files and a manifest that lists
//! each file's SHA-256, signed by the archiving identity. Whoever takes one
//! checks the signature and every hash, hashes every newest chain value down to
//! its anchor, recomputes every sealed column from the bit files and follows the
//! record chain; then it continues as an archive of its own.
//!
//! The files are the same wherever they come from: a bucket, a USB stick, a
//! directory.

use crate::format::{OnFile, from_on_file, names, read};
use crate::seal::{Signer, column_hash, head_body, next_head};
use crate::store::{Archive, Mode, checks, window_of};
use n333_crypto::{domain, verify};
use n333_msg::bound;
use n333_wire::{Identity, Inception, Signed, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

/// The manifest's file name.
pub(crate) const MANIFEST: &str = "manifest";

/// FROZEN (spec/archive.md): what a snapshot holds, signed as a whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Manifest {
    pub net: u32,
    pub genesis: Identity,
    /// The archiving identity's document (146 or 210 bytes): its key checks the signature.
    pub archiver: Vec<u8>,
    /// The last epoch sealed.
    pub epoch: u64,
    pub files: Vec<FileHash>,
}

/// One file of a snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FileHash {
    pub name: String,
    pub bytes: u64,
    pub sha256: [u8; 32],
}

/// Plain SHA-256, so anyone can check a file with `sha256sum`.
pub(crate) fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// The files of a full archive's snapshot, closed windows first.
pub(crate) fn snapshot_files(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut out = names(dir, "on-")?;
    out.extend(names(dir, "open-")?);
    out.extend(["identities.zst", "documents.zst", "values.zst", "chain.zst"].map(String::from));
    Ok(out)
}

/// Signs a manifest of the snapshot files in `dir` and writes it there.
pub(crate) fn write_manifest(dir: &Path, a: &Archive, signer: &Signer) -> Result<Vec<u8>, String> {
    let mut files = Vec::new();
    for name in snapshot_files(dir).map_err(|e| e.to_string())? {
        let bytes = std::fs::read(dir.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        files.push(FileHash { name, bytes: bytes.len() as u64, sha256: sha256(&bytes) });
    }
    let m = Manifest { net: a.net, genesis: a.genesis, archiver: signer.doc().to_bytes().to_vec(), epoch: a.sealed().unwrap_or(0), files };
    let body = encode(&m);
    let (scheme, signature) = signer.sign(domain::ARCHIVE_SIGN_SNAPSHOT, &a.genesis, &body).ok_or("could not sign the manifest")?;
    let bytes = encode(&Signed { body, scheme, signature });
    std::fs::write(dir.join(MANIFEST), &bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Opens a manifest: its signature by the archiver it names. Whom to trust is
/// checked once the chain is read ([`trusted`]).
pub(crate) fn open_manifest(bytes: &[u8]) -> Result<Manifest, String> {
    let s: Signed = decode(bytes).map_err(|_| "the manifest does not read")?;
    let m: Manifest = decode(&s.body).map_err(|_| "the manifest does not read")?;
    let doc = Inception::from_bytes(&m.archiver).ok_or("the manifest names no archiver")?;
    verify(&doc.key, &bound(domain::ARCHIVE_SIGN_SNAPSHOT, &m.genesis), &s.body, s.scheme, &s.signature)
        .map_err(|_| "the manifest's signature does not check")?;
    Ok(m)
}

/// Where snapshot files come from.
pub(crate) trait Source {
    /// The bytes of the file `name` of the snapshot.
    fn get(&self, name: &str) -> Result<Vec<u8>, String>;
}

/// A directory (a USB stick, a copy).
pub(crate) struct DirSource(pub std::path::PathBuf);

impl Source for DirSource {
    fn get(&self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.0.join(name)).map_err(|e| format!("{name}: {e}"))
    }
}

/// Takes a snapshot into `dir`: every file checked against the manifest before
/// any is kept, then the archive checked whole ([`check_archive`]).
pub(crate) fn import(src: &dyn Source, dir: &Path, trust: Option<&Identity>) -> Result<(Archive, Manifest), String> {
    let manifest_bytes = src.get(MANIFEST)?;
    let m = open_manifest(&manifest_bytes)?;
    let staging = dir.join("incoming");
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    for f in &m.files {
        // `\` and `:` lead out of the folder on Windows (`..\x`, `C:x`).
        if f.name.contains(['/', '\\', ':']) || f.name.starts_with('.') {
            return Err(format!("{}: not a file name", f.name));
        }
        let bytes = src.get(&f.name)?;
        if bytes.len() as u64 != f.bytes || sha256(&bytes) != f.sha256 {
            return Err(format!("{}: does not match the manifest", f.name));
        }
        std::fs::write(staging.join(&f.name), &bytes).map_err(|e| e.to_string())?;
    }
    let a = Archive::load(&staging).map_err(|e| e.to_string())?.ok_or("the snapshot holds no archive")?;
    trusted(&a.signers, &m, trust)?;
    check_archive(&a, &staging)?;
    if a.mode != Mode::Full || a.genesis != m.genesis || a.net != m.net {
        return Err("the snapshot is not a full archive of this network".into());
    }
    for f in &m.files {
        std::fs::rename(staging.join(&f.name), dir.join(&f.name)).map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join(MANIFEST), &manifest_bytes).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok((a, m))
}

/// Checks an archive whole: every newest value hashes down to its anchor, every
/// sample value too, the heads follow one from another, every signature checks,
/// and every sealed column is what the bit files say.
pub(crate) fn check_archive(a: &Archive, dir: &Path) -> Result<(), String> {
    for (i, v) in a.values.iter().enumerate() {
        if let Some((e, value)) = v {
            let doc = a.docs.get(i).copied().flatten().ok_or(format!("identity {i}: a value without its document"))?;
            if !checks(&doc, *e, value, None) {
                return Err(format!("identity {i}: its newest value does not reach its anchor"));
            }
        }
    }
    let windows = bit_files(dir)?;
    let mut prev = [0u8; 32];
    for h in &a.heads {
        // A window kept no longer (`--keep`) is checked only as a link of the chain.
        let rows = windows.get(&window_of(h.epoch));
        let (column, present) = rows.map_or((h.column, Vec::new()), |r| column_hash(h.epoch, h.ids, Some(r)));
        if column != h.column || next_head(&prev, h.epoch, &column, h.estimate) != h.head {
            return Err(format!("epoch {}: the record chain does not follow", h.epoch));
        }
        if let Some((i, value)) = h.sample.filter(|_| rows.is_some()) {
            let doc = a.docs.get(i as usize).copied().flatten().ok_or("a sample without its document")?;
            if !present.contains(&i) || !checks(&doc, h.epoch, &value, None) {
                return Err(format!("epoch {}: the sample proof does not check", h.epoch));
            }
        }
        prev = h.head;
    }
    check_head_signatures(a)
}

/// Whether the snapshot is by the archive trusted, or descends from it: a
/// trusted archive's snapshot taken and continued by another still carries the
/// trusted one's signatures on every head it sealed (`signers`, the chain's).
/// Without `trust`, any.
pub(crate) fn trusted(signers: &[Vec<u8>], m: &Manifest, trust: Option<&Identity>) -> Result<(), String> {
    let Some(t) = trust else { return Ok(()) };
    let id = |d: &[u8]| Inception::from_bytes(d).map(|d| d.identity());
    if id(&m.archiver) == Some(*t) || signers.iter().any(|d| id(d) == Some(*t)) {
        return Ok(());
    }
    Err(format!("the snapshot is by {}, and not of the archive trusted", id(&m.archiver).map_or_else(|| "-".into(), |i| i.text())))
}

/// Checks each head signature with the key of the archive that made it.
pub(crate) fn check_head_signatures(a: &Archive) -> Result<(), String> {
    for s in &a.sigs {
        let h = a.heads.iter().find(|h| h.epoch == s.epoch).ok_or(format!("epoch {}: a signature on no head", s.epoch))?;
        let signer = a.signers.get(usize::from(s.by)).and_then(|d| Inception::from_bytes(d)).ok_or(format!("epoch {}: a signature by no archive", s.epoch))?;
        verify(&signer.key, &bound(domain::ARCHIVE_SIGN_HEAD, &a.genesis), &head_body(h.epoch, &h.head), s.scheme, &s.signature)
            .map_err(|_| format!("epoch {}: the head's signature does not check", s.epoch))?;
    }
    Ok(())
}

/// Every window's bits from the `on-` and `open-` files in `dir`.
fn bit_files(dir: &Path) -> Result<BTreeMap<u64, BTreeMap<u32, Vec<crate::store::View>>>, String> {
    let mut out = BTreeMap::new();
    let mut all = names(dir, "on-").map_err(|e| e.to_string())?;
    all.extend(names(dir, "open-").map_err(|e| e.to_string())?);
    for name in all {
        let bytes = std::fs::read(dir.join(&name)).map_err(|e| e.to_string())?;
        let f: OnFile = read(&bytes).map_err(|_| format!("{name}: does not read"))?;
        out.insert(f.window, from_on_file(&f).ok_or(format!("{name}: does not read"))?);
    }
    Ok(out)
}
