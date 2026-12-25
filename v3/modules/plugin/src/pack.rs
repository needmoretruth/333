//! Makes a plugin's file of a folder, signed with its maker's key.

use crate::open;
use n333_crypto::Seed;
use n333_modkit::SourceKey;
use n333_plugin::manifest::{Manifest, Text};
use n333_plugin::mark::{self, Files};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;

/// A new maker's key in `file`, readable by its owner only; what others see of it.
pub(crate) fn new_key(file: &Path) -> Result<String, String> {
    let wrong = |e: std::io::Error| format!("{}: {e}", file.display());
    if file.exists() {
        return Err(format!("{}: there is a key already; whoever loses it can no longer change what they signed with it", file.display()));
    }
    let seed = random()?;
    n333_modkit::os::create_private(file).and_then(|mut f| f.write_all(&seed)).map_err(wrong)?;
    Ok(SourceKey::of_seed(&Seed::from_bytes(seed)).text())
}

fn random() -> Result<[u8; 32], String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

/// Makes `to` of the folder `from`: checked as it will be when it is installed, the
/// same bytes for the same files, signed when there is a `key`.
pub(crate) fn pack(from: &Path, to: &Path, key: Option<&Path>) -> Result<String, String> {
    let wrong = |e: &dyn std::fmt::Display| format!("{}: {e}", to.display());
    let mut files = Files::new();
    let mut bytes: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, path) in open::walk(from)? {
        if name == mark::FILE {
            continue;
        }
        let b = fs::read(&path).map_err(|e| format!("{name}: {e}"))?;
        files.insert(name.clone(), (n333_crypto::Family::Sha2.digest(&b), u64::try_from(b.len()).unwrap_or(u64::MAX)));
        bytes.push((name, b));
    }
    let seed = key.map(seed_of).transpose()?;
    if let Some(seed) = &seed {
        let sig = mark::sign(seed, &files, random()?).ok_or("the signature could not be made")?;
        bytes.push((mark::FILE.into(), sig.into_bytes()));
    }
    // Written beside it and checked there, so a plugin that does not work never has the name.
    let next = to.with_extension("new");
    let made = write(&next, &bytes).map_err(|e| wrong(&e)).and_then(|()| {
        let opened = next.with_extension("opened");
        let _ = fs::remove_dir_all(&opened);
        let found = open::open(&next, &opened);
        let _ = fs::remove_dir_all(&opened);
        found
    });
    match made {
        Ok(f) => {
            fs::rename(&next, to).map_err(|e| wrong(&e))?;
            let said = format!("{} {} -> {}", f.manifest.id, f.manifest.version, to.display());
            match seed.filter(|_| !f.manifest.updates.is_empty()) {
                Some(seed) => fresh(&f.manifest, to, &seed).map(|at| format!("{said}\nput it with {} where `updates` says", at.display())),
                None => Ok(said),
            }
        }
        Err(e) => {
            let _ = fs::remove_file(&next);
            Err(e)
        }
    }
}

fn seed_of(key: &Path) -> Result<Seed, String> {
    let bytes: [u8; 32] =
        fs::read(key).map_err(|e| format!("{}: {e}", key.display()))?.try_into().map_err(|_| format!("{}: not a maker's key", key.display()))?;
    Ok(Seed::from_bytes(bytes))
}

/// Writes beside the file `to` of the plugin `m` what its address for newer versions
/// answers (`n333_plugin::fresh`), under the name `updates` ends in; where it is.
fn fresh(m: &Manifest, to: &Path, seed: &Seed) -> Result<std::path::PathBuf, String> {
    let name = to.file_name().and_then(|n| n.to_str()).ok_or_else(|| format!("{}: not a name a site can have", to.display()))?;
    let at = to.with_file_name(m.updates.rsplit('/').next().unwrap_or_default());
    if at == to {
        return Err(format!("{}: `updates` names a text beside the plugin's file, not the file", at.display()));
    }
    let bytes = fs::read(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let text = n333_plugin::fresh::Fresh::make(m, name, &bytes, seed, random()?).ok_or("the signature could not be made")?;
    n333_plugin::fresh::Fresh::read(text.as_bytes()).map_err(|_| format!("{name}: not a name a site can have"))?;
    fs::write(&at, text).map_err(|e| format!("{}: {e}", at.display()))?;
    Ok(at)
}

/// What a release carries of the plugins in `folders`: each as `ID.333plugin`
/// signed with `key`, its picture as `ID.png`, and the list the app shows them
/// from, in the order given.
pub(crate) fn release(key: &Path, out: &Path, folders: &[&str]) -> Result<String, String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut list = String::new();
    for from in folders.iter().map(Path::new) {
        let text = fs::read_to_string(from.join(n333_plugin::MANIFEST)).map_err(|e| format!("{}: {e}", from.display()))?;
        let m = Manifest::parse(&text).map_err(|e| format!("{}: {e}", from.display()))?;
        told(&m).map_err(|e| format!("{}: {e}", from.display()))?;
        let to = |ending: &str| out.join(format!("{}.{ending}", m.id));
        pack(from, &to(n333_plugin::ENDING), Some(key))?;
        // The one in English is the plugin's; another language has its own beside it.
        let own = |lang: &str| to(&if lang == "en" { "png".to_string() } else { format!("{lang}.png") });
        let shown: Vec<(&str, &String)> = match &m.picture {
            Text::One(p) => vec![("en", p)],
            Text::Each(by) => by.iter().map(|(lang, p)| (lang.as_str(), p)).collect(),
        };
        for (lang, p) in shown.into_iter().filter(|(_, p)| p.ends_with(".png")) {
            fs::copy(from.join(p), own(lang)).map_err(|e| format!("{p}: {e}"))?;
        }
        let said = serde_json::json!({ "id": m.id, "version": m.version, "name": m.name, "about": m.about });
        list += &format!("{} {said}\n", m.id);
    }
    let at = out.join("333-plugins.txt");
    fs::write(&at, &list).map_err(|e| format!("{}: {e}", at.display()))?;
    Ok(format!("{} plugins -> {}", folders.len(), out.display()))
}

/// The most letters of what a plugin of a release says of itself: most people read
/// nothing else before they press the button.
const TOLD: usize = 240;

/// Whether `m` says what its user will notice, and briefly.
fn told(m: &Manifest) -> Result<(), String> {
    let all: Vec<&str> = match &m.about {
        Text::One(s) => vec![s],
        Text::Each(by) => by.values().map(String::as_str).collect(),
    };
    if all.is_empty() || all.iter().any(|s| s.trim().is_empty()) {
        return Err("its about is empty".into());
    }
    match all.iter().map(|s| s.chars().count()).max() {
        Some(n) if n > TOLD => Err(format!("its about has {n} letters, more than {TOLD}")),
        _ => Ok(()),
    }
}

fn write(to: &Path, files: &[(String, Vec<u8>)]) -> Result<(), zip::result::ZipError> {
    let mut z = zip::ZipWriter::new(File::create(to)?);
    for (name, bytes) in files {
        // What is packed already is not packed again: a plugin inside this one.
        let packed = [".333plugin", ".png", ".jpg", ".jpeg"].iter().any(|e| name.ends_with(e));
        let how = if packed { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
        z.start_file(name.as_str(), SimpleFileOptions::default().compression_method(how).last_modified_time(zip::DateTime::default()))?;
        z.write_all(bytes)?;
    }
    z.finish()?.sync_all()?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_of_a_release_says_briefly_what_it_does() {
        let of = |about: &str| told(&Manifest { about: Text::One(about.into()), ..Manifest::default() });
        assert!(of("Other believers cannot see your IP address.").is_ok());
        assert!(of(" ").is_err() && of(&"a".repeat(TOLD + 1)).is_err() && told(&Manifest::default()).is_err());
    }

    #[test]
    fn a_folder_becomes_a_signed_file_that_opens_and_shows_a_change() {
        let d = std::env::temp_dir().join(format!("333-plugin-pack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("src")).unwrap();
        fs::write(d.join("src/plugin.toml"), "format = 1\nid = \"a\"\nname = \"A\"\n").unwrap();
        let key = new_key(&d.join("key")).unwrap();
        assert!(new_key(&d.join("key")).unwrap_err().contains("already"));
        let to = d.join("a.333plugin");
        pack(&d.join("src"), &to, Some(&d.join("key"))).unwrap();
        assert_eq!(open::open(&to, &d.join("o")).unwrap().key.as_deref(), Some(key.as_str()));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 4, "no text for newer versions without an address: src, key, a.333plugin, o");
        fs::write(d.join("src/plugin.toml"), "format = 1\nid = \"a\"\nname = \"A\"\nupdates = \"https://a.org/b/a.txt\"\n").unwrap();
        assert!(pack(&d.join("src"), &to, Some(&d.join("key"))).unwrap().contains("a.txt"));
        let said = n333_plugin::fresh::Fresh::read(&fs::read(d.join("a.txt")).unwrap()).unwrap();
        assert!(said.key == key && said.file == "a.333plugin" && said.matches(&fs::read(&to).unwrap()));
        // One more file in the archive, the signature as it was.
        let sig = fs::read_to_string(d.join("o").join(mark::FILE)).unwrap();
        let toml = fs::read(d.join("src/plugin.toml")).unwrap();
        write(&to, &[("plugin.toml".into(), toml.clone()), ("x.md".into(), b"x".to_vec()), (mark::FILE.into(), sig.into_bytes())]).unwrap();
        assert!(open::open(&to, &d.join("p")).unwrap_err().contains("not the ones that were signed"));
        fs::write(d.join("src/plugin.toml"), "format = 1").unwrap();
        assert!(pack(&d.join("src"), &d.join("b.333plugin"), None).is_err() && !d.join("b.333plugin").exists() && !d.join("b.new").exists());
        let _ = fs::remove_dir_all(&d);
    }
}
