//! `n333-sign`: the release side of module sources (`spec/modules.md`, section 3).
//!
//! ```text
//! n333-sign keygen SEEDFILE        make a new source key; prints its text
//! n333-sign key SEEDFILE           print the key of a seed
//! n333-sign manifest SEEDFILE DIR  list and sign every program file in DIR
//! n333-sign verify DIR [KEY]       check DIR's manifest and files as a node would
//!                                  (KEY: the official key when left out)
//! n333-sign release TAG SEED DIR   sign a release the release workflow built
//! n333-sign pin IDENTITY           print the PINNED_GENESIS line of the main
//!                                  network whose genesis is IDENTITY
//! ```
//!
//! A program file is named `<program>-<version>-<arch>-<os>`, for example
//! `333-mod-tor-0.1.0-x86_64-linux`. The seed file is 32 bytes; whoever holds it
//! can ship code to every node that trusts its key, so it stays off GitHub.

#![forbid(unsafe_code)]

mod release;

use n333_crypto::Seed;
use n333_modkit::key::{SourceKey, sign};
use n333_modkit::manifest::{Entry, Manifest, SIG_NAME, TEXT_NAME, sha256};
use std::path::Path;
use std::process::ExitCode;

fn read_seed(path: &str) -> Result<Seed, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let b: [u8; 32] = bytes.try_into().map_err(|_| format!("{path}: a seed file is 32 bytes"))?;
    Ok(Seed::from_bytes(b))
}

fn random() -> Result<[u8; 32], String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| format!("no randomness: {e}"))?;
    Ok(b)
}

fn keygen(path: &str) -> Result<String, String> {
    use std::io::Write as _;
    let b = random()?;
    let mut f = n333_modkit::os::create_private(std::path::Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    f.write_all(&b).map_err(|e| format!("{path}: {e}"))?;
    Ok(SourceKey::of_seed(&Seed::from_bytes(b)).text())
}

/// The entry of a program file named `<program>-<version>-<arch>-<os>`.
fn entry(name: &str, bytes: &[u8]) -> Option<Entry> {
    let mut parts: Vec<&str> = name.rsplitn(4, '-').collect();
    parts.reverse();
    let [program, version, arch, os] = parts.as_slice() else { return None };
    let line = format!("333-manifest 1\nissued 0\nfile {program} {version} {arch}-{os} {} {}\n", bytes.len(), n333_modkit::key::hex(&sha256(bytes)));
    Manifest::parse(&line)?.files.into_iter().next()
}

fn manifest(seed: &str, dir: &str) -> Result<String, String> {
    let seed = read_seed(seed)?;
    let mut files = Vec::new();
    for e in std::fs::read_dir(dir).map_err(|e| format!("{dir}: {e}"))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == TEXT_NAME || name == SIG_NAME {
            continue;
        }
        let bytes = std::fs::read(e.path()).map_err(|err| format!("{name}: {err}"))?;
        files.push(entry(&name, &bytes).ok_or_else(|| format!("{name} is not named <program>-<version>-<arch>-<os>"))?);
    }
    files.sort_by_key(Entry::file_name);
    let issued = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let m = Manifest { issued, files };
    let text = m.text();
    let sig = sign(&seed, text.as_bytes(), random()?).ok_or("signing failed")?;
    std::fs::write(Path::new(dir).join(TEXT_NAME), &text).map_err(|e| e.to_string())?;
    std::fs::write(Path::new(dir).join(SIG_NAME), &sig).map_err(|e| e.to_string())?;
    Ok(format!("{text}signed by {}", SourceKey::of_seed(&seed).text()))
}

fn verify(dir: &str, key: &str) -> Result<String, String> {
    let key = SourceKey::parse(key).ok_or("a key looks like 333key:1:HEX")?;
    let text = std::fs::read(Path::new(dir).join(TEXT_NAME)).map_err(|e| e.to_string())?;
    let sig = std::fs::read(Path::new(dir).join(SIG_NAME)).map_err(|e| e.to_string())?;
    if !key.verifies(&text, &sig) {
        return Err("the signature does not verify with that key".into());
    }
    let m = std::str::from_utf8(&text).ok().and_then(Manifest::parse).ok_or("the manifest does not read")?;
    for f in &m.files {
        let bytes = std::fs::read(Path::new(dir).join(f.file_name())).map_err(|e| format!("{}: {e}", f.file_name()))?;
        if !f.matches(&bytes) {
            return Err(format!("{} is not the file the manifest lists", f.file_name()));
        }
    }
    Ok(format!("{} files verify (issued {})", m.files.len(), m.issued))
}

/// The line of `crates/run-std/src/node.rs` that ties every program of a release to
/// the network whose genesis is `text`.
fn pin(text: &str) -> Result<String, String> {
    let id = n333_wire::Identity::parse(text).ok_or("not an identity: the 62-letter text 333-nano prints (a typo fails its checksum)")?;
    let bytes: Vec<String> = id.0.iter().map(|b| format!("0x{b:02x}")).collect();
    Ok(format!("pub const PINNED_GENESIS: Option<Identity> = Some(Identity([{}]));", bytes.join(", ")))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match words.as_slice() {
        ["keygen", path] => keygen(path),
        ["key", path] => read_seed(path).map(|s| SourceKey::of_seed(&s).text()),
        ["manifest", seed, dir] => manifest(seed, dir),
        ["verify", dir, key] => verify(dir, key),
        ["verify", dir] => n333_modkit::OFFICIAL_KEY.ok_or_else(|| "this build has no official key".to_string()).and_then(|key| verify(dir, key)),
        ["release", tag, seed, dir] => release::release(tag, seed, dir),
        ["pin", id] => pin(id),
        _ => Err("usage: n333-sign keygen SEEDFILE | key SEEDFILE | manifest SEEDFILE DIR | verify DIR [KEY] | release TAG SEEDFILE DIR | pin IDENTITY".into()),
    };
    match result {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_gives_its_entry() {
        let e = entry("333-mod-tor-0.1.0-x86_64-linux", b"abc").unwrap();
        assert_eq!((e.name.as_str(), e.version.as_str(), e.target.as_str(), e.size), ("333-mod-tor", "0.1.0", "x86_64-linux", 3));
        assert_eq!(entry("333-nano-1.2.3-aarch64-macos", b"").unwrap().name, "333-nano");
        assert!(entry("notes.txt", b"").is_none());
    }

    #[test]
    fn the_pin_line_names_the_identity_it_was_given() {
        let id = n333_wire::Identity([7u8; 32]);
        let line = pin(&id.text()).unwrap();
        assert!(line.starts_with("pub const PINNED_GENESIS: Option<Identity> = Some(Identity([0x07, 0x07,"), "{line}");
        assert_eq!(line.matches("0x07").count(), 32);
        assert!(pin("333qtypo").is_err());
    }

    #[test]
    fn a_signed_folder_verifies_and_a_changed_file_does_not() {
        let dir = std::env::temp_dir().join(format!("n333-sign-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let seed = dir.join("seed");
        std::fs::write(&seed, [9u8; 32]).unwrap();
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("333-mod-meet-0.1.0-x86_64-linux"), b"program").unwrap();
        let (s, o) = (seed.to_str().unwrap(), out.to_str().unwrap());
        manifest(s, o).unwrap();
        let key = SourceKey::of_seed(&read_seed(s).unwrap()).text();
        assert!(verify(o, &key).unwrap().starts_with("1 files verify"));
        std::fs::write(out.join("333-mod-meet-0.1.0-x86_64-linux"), b"programs").unwrap();
        assert!(verify(o, &key).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
