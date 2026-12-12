//! Snapshots (spec/archive.md): a full archive's files and a manifest that lists
//! each file's SHA-256, SHA3-256 and BLAKE2s-256, signed by the archiving
//! identity with the key it signs with now. Whoever takes one checks the
//! signature with the key its own node knows the archive by (each recovery and
//! crossing proven by all the identity's bridges), every digest, hashes every
//! newest chain value down to its anchor, recomputes every sealed column from
//! the bit files and follows the record chain, hashed in both bridge families;
//! then it continues as an archive of its own. Whoever breaks one hash family
//! still cannot pass off another file or another history.
//!
//! The files are the same wherever they come from: a bucket, a USB stick, a
//! directory.

use crate::format::{OnFile, from_on_file, names, read};
use crate::seal::{Signer, column_hash, head_body, next_head};
use crate::store::{Archive, Head, HeadSig, Mode, checks, window_of};
use n333_crypto::{Family, PublicKey, domain, verify};
use n333_msg::bound;
use n333_wire::{Identity, Inception, Signed, decode, encode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The scheme and key archives sign with now, as the node beside this archive
/// has followed their identities ([`crate::node::keys`]). A signature counts
/// only in that scheme: whoever breaks a retired scheme's hash forges its
/// signatures under any key bytes.
pub(crate) type Keys = BTreeMap<Identity, (u8, PublicKey)>;

/// Whether `signature` (in `scheme`) checks with what `keys` hold for `id`.
fn checks_with(keys: &Keys, id: &Identity, dom: &[u8], body: &[u8], scheme: u8, signature: &[u8]) -> bool {
    keys.get(id).is_some_and(|(s, key)| *s == scheme && verify(key, dom, body, scheme, signature).is_ok())
}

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

/// One file of a snapshot (FROZEN, version 2): its digest in every family,
/// each plain, so anyone can check a file with `sha256sum`, `sha3sum -a 256`
/// and the reference BLAKE2 tool's `b2sum -a blake2s`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FileHash {
    pub name: String,
    pub bytes: u64,
    pub sha256: [u8; 32],
    pub sha3: [u8; 32],
    pub blake2s: [u8; 32],
}

impl FileHash {
    /// The entry of the file `name` holding `bytes`.
    pub(crate) fn of(name: String, bytes: &[u8]) -> Self {
        let [sha256, sha3, blake2s] = [Family::Sha2, Family::Sha3, Family::Blake2s].map(|f| f.digest(bytes));
        Self { name, bytes: bytes.len() as u64, sha256, sha3, blake2s }
    }

    /// Whether `bytes` are this file: its length and all three digests.
    pub(crate) fn matches(&self, bytes: &[u8]) -> bool {
        Self::of(self.name.clone(), bytes) == *self
    }
}

/// The files of a full archive's snapshot, closed windows first.
pub(crate) fn snapshot_files(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut out = names(dir, "on-")?;
    out.extend(names(dir, "open-")?);
    out.extend(["identities.zst", "documents.zst", "values.zst", crate::format::CHAIN].map(String::from));
    Ok(out)
}

/// Signs a manifest of the snapshot files in `dir` and writes it there.
pub(crate) fn write_manifest(dir: &Path, a: &Archive, signer: &Signer) -> Result<Vec<u8>, String> {
    let mut files = Vec::new();
    for name in snapshot_files(dir).map_err(|e| e.to_string())? {
        let bytes = std::fs::read(dir.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        files.push(FileHash::of(name, &bytes));
    }
    let m = Manifest { net: a.net, genesis: a.genesis, archiver: signer.doc().to_bytes().to_vec(), epoch: a.sealed().unwrap_or(0), files };
    let body = encode(&m);
    let (scheme, signature) = signer.sign(domain::ARCHIVE_SIGN_SNAPSHOT, &a.genesis, &body).ok_or("could not sign the manifest")?;
    let bytes = encode(&Signed { body, scheme, signature });
    std::fs::write(dir.join(MANIFEST), &bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Reads a manifest without checking it: for what this archive wrote itself,
/// and to learn whose key to ask the node for. A manifest written before 0.12
/// (one digest a file) does not read.
pub(crate) fn peek_manifest(bytes: &[u8]) -> Option<Manifest> {
    decode::<Manifest>(&decode::<Signed>(bytes).ok()?.body).ok()
}

/// The identity of the archive a manifest names.
pub(crate) fn archiver_of(m: &Manifest) -> Option<Identity> {
    Inception::from_bytes(&m.archiver).map(|d| d.identity())
}

/// Opens a manifest: its signature by the key the archiver it names signs
/// with now, as `keys` hold it. Whom to trust is checked once the chain is
/// read ([`trusted`]).
pub(crate) fn open_manifest(bytes: &[u8], keys: &Keys) -> Result<Manifest, String> {
    let s: Signed = decode(bytes).map_err(|_| "the manifest does not read (a snapshot from before 0.12 is not taken)")?;
    let m: Manifest = decode(&s.body).map_err(|_| "the manifest does not read (a snapshot from before 0.12 is not taken)")?;
    let id = archiver_of(&m).ok_or("the manifest names no archiver")?;
    if !keys.contains_key(&id) {
        return Err(format!("this node does not know archive {} yet", id.text()));
    }
    if !checks_with(keys, &id, &bound(domain::ARCHIVE_SIGN_SNAPSHOT, &m.genesis), &s.body, s.scheme, &s.signature) {
        return Err("the manifest's signature does not check".into());
    }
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
pub(crate) fn import(src: &dyn Source, dir: &Path, trust: Option<&Identity>, keys: &Keys) -> Result<(Archive, Manifest), String> {
    let manifest_bytes = src.get(MANIFEST)?;
    let m = open_manifest(&manifest_bytes, keys)?;
    let staging = dir.join("incoming");
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    for f in &m.files {
        // `\` and `:` lead out of the folder on Windows (`..\x`, `C:x`).
        if f.name.contains(['/', '\\', ':']) || f.name.starts_with('.') {
            return Err(format!("{}: not a file name", f.name));
        }
        let bytes = src.get(&f.name)?;
        if !f.matches(&bytes) {
            return Err(format!("{}: does not match the manifest", f.name));
        }
        std::fs::write(staging.join(&f.name), &bytes).map_err(|e| e.to_string())?;
    }
    let a = Archive::load(&staging).map_err(|e| e.to_string())?.ok_or("the snapshot holds no archive")?;
    let signed = check_archive(&a, &staging, keys)?;
    trusted(&signed, &m, trust)?;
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
/// and every sealed column is what the bit files say. What it gives back: the
/// archives whose signature on a head checks with the key `keys` hold for them.
pub(crate) fn check_archive(a: &Archive, dir: &Path, keys: &Keys) -> Result<BTreeSet<Identity>, String> {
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
    Ok(signed_by(&a.genesis, &a.heads, &a.signers, &a.sigs, keys))
}

/// Whether the snapshot is by the archive trusted, or descends from it: a
/// trusted archive's snapshot taken and continued by another still carries the
/// trusted one's signature on a head it sealed (`signed`: the archives whose
/// head signature checks). Without `trust`, any.
pub(crate) fn trusted(signed: &BTreeSet<Identity>, m: &Manifest, trust: Option<&Identity>) -> Result<(), String> {
    let Some(t) = trust else { return Ok(()) };
    let by = archiver_of(m);
    if by == Some(*t) || signed.contains(t) {
        return Ok(());
    }
    Err(format!("the snapshot is by {}, and not of the archive trusted", by.map_or_else(|| "-".into(), |i| i.text())))
}

/// The archives whose signature on a head of the chain checks with the key
/// `keys` hold for them now. A signature by a key the archive turned away
/// from, or by one the node does not know, says nothing and is passed over:
/// the manifest's signature and digests already bind every file.
pub(crate) fn signed_by(genesis: &Identity, heads: &[Head], signers: &[Vec<u8>], sigs: &[HeadSig], keys: &Keys) -> BTreeSet<Identity> {
    let mut out = BTreeSet::new();
    // Newest first: an archive's newest signature is the one made with the
    // key it signs with now.
    for s in sigs.iter().rev() {
        let Some(h) = heads.iter().find(|h| h.epoch == s.epoch) else { continue };
        let Some(id) = signers.get(usize::from(s.by)).and_then(|d| Inception::from_bytes(d)).map(|d| d.identity()) else { continue };
        if !out.contains(&id) && checks_with(keys, &id, &bound(domain::ARCHIVE_SIGN_HEAD, genesis), &head_body(h.epoch, &h.head), s.scheme, &s.signature) {
            out.insert(id);
        }
    }
    out
}

/// Every window's bits from the `on-` and `open-` files in `dir`.
pub(crate) fn bit_files(dir: &Path) -> Result<BTreeMap<u64, BTreeMap<u32, Vec<crate::store::View>>>, String> {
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
