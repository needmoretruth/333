//! What a home has installed: `<home>/modules/`.
//!
//! ```text
//! modules/installed        module <name> <version> <sha-256 hex> <source key>
//! modules/sources          source <url> <source key>
//! modules/seen             issued <source key short> <unix seconds>
//! modules/off              off <name>, a module installed but switched off
//! modules/333-mod-<name>   the program
//! modules/<name>/          the module's own files (its Tor keys, its state)
//! modules/<name>.log       what it printed
//! modules/previous/        the version each update replaced (for rollback),
//!                          laid out as modules/ itself
//! modules/staged/          checked files 333-mod-update brought, not installed
//! ```
//!
//! Each installed module remembers the key it was checked with, so an update comes
//! from the same source and no other source can take a module over by offering a
//! newer version under the same name.

use crate::key::{SourceKey, hex, unhex};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

/// One installed module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// Its name (`tor` for `333-mod-tor`).
    pub name: String,
    /// Its version.
    pub version: String,
    /// The SHA-256 of the program as installed.
    pub sha256: [u8; 32],
    /// The key its manifest was signed with.
    pub key: SourceKey,
}

/// The modules folder of a home.
#[derive(Clone, Debug)]
pub struct Registry {
    /// `<home>/modules`.
    pub dir: PathBuf,
}

fn read_lines(path: &PathBuf) -> io::Result<Vec<Vec<String>>> {
    match fs::read(path) {
        // A line that is no text any more is no module, and no reason to start no node:
        // `way` stops the node whose Tor was on it, and says so.
        Ok(b) => Ok(String::from_utf8_lossy(&b).lines().map(|l| l.split(' ').map(str::to_string).collect()).collect()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Writes `text` to `path` by a new file and a rename, so a crash leaves the old
/// file or the new one.
///
/// # Errors
/// When the file cannot be written.
pub fn replace(path: &PathBuf, text: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("new");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(text)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, path)
}

impl Registry {
    /// The modules folder of the home at `home`.
    #[must_use]
    pub fn of_home(home: &std::path::Path) -> Self {
        Self { dir: home.join("modules") }
    }

    /// The program of module `name`.
    #[must_use]
    pub fn program(&self, name: &str) -> PathBuf {
        self.dir.join(crate::os::program_name(&format!("{}{name}", crate::PROGRAM_PREFIX)))
    }

    /// The module's own folder.
    #[must_use]
    pub fn data(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// The module's log.
    #[must_use]
    pub fn log(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.log"))
    }

    /// Every installed module, in the order installed.
    ///
    /// # Errors
    /// When the file cannot be read.
    pub fn modules(&self) -> io::Result<Vec<Installed>> {
        Ok(read_lines(&self.dir.join("installed"))?
            .iter()
            .filter_map(|w| match w.as_slice() {
                [m, name, version, sha, key] if m == "module" && crate::valid_name(name) => {
                    Some(Installed { name: name.clone(), version: version.clone(), sha256: unhex(sha)?.try_into().ok()?, key: SourceKey::parse(key)? })
                }
                _ => None,
            })
            .collect())
    }

    /// Whether a transport module (Tor mode) is installed and switched on. A Tor
    /// module that is switched off does not carry the node's connections: the
    /// node would otherwise wait for a SOCKS port nobody opens.
    ///
    /// # Errors
    /// When a file cannot be read.
    pub fn transport(&self) -> io::Result<Option<String>> {
        let off = self.off()?;
        Ok(self.modules()?.into_iter().map(|m| m.name).find(|n| crate::TRANSPORTS.contains(&n.as_str()) && !off.contains(n)))
    }

    /// The modules the user switched off. They stay installed (program, data and
    /// settings on disk) and the node does not run them, so an app can carry
    /// many modules and switch each on and off without fetching it again.
    ///
    /// # Errors
    /// When the file cannot be read.
    pub fn off(&self) -> io::Result<Vec<String>> {
        Ok(read_lines(&self.dir.join("off"))?
            .into_iter()
            .filter_map(|w| match w.as_slice() {
                [o, name] if o == "off" && crate::valid_name(name) => Some(name.clone()),
                _ => None,
            })
            .collect())
    }

    /// Switches module `name` off (`true`) or on; whether that changed anything.
    /// A name not installed yet may be switched off, so it starts off once added.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn set_off(&self, name: &str, off: bool) -> io::Result<bool> {
        let mut all = self.off()?;
        if all.iter().any(|n| n == name) == off {
            return Ok(false);
        }
        all.retain(|n| n != name);
        if off {
            all.push(name.to_string());
        }
        fs::create_dir_all(&self.dir)?;
        let text: String = all.iter().map(|n| format!("off {n}\n")).collect();
        replace(&self.dir.join("off"), text.as_bytes())?;
        Ok(true)
    }

    fn save_modules(&self, all: &[Installed]) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let text: String = all.iter().map(|m| format!("module {} {} {} {}\n", m.name, m.version, hex(&m.sha256), m.key.text())).collect();
        replace(&self.dir.join("installed"), text.as_bytes())
    }

    /// Records `m` as installed, replacing an earlier record of the same name.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn record(&self, m: Installed) -> io::Result<()> {
        let mut all = self.modules()?;
        match all.iter_mut().find(|o| o.name == m.name) {
            Some(slot) => *slot = m,
            None => all.push(m),
        }
        self.save_modules(&all)
    }

    /// Forgets module `name`; whether it was installed.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn forget(&self, name: &str) -> io::Result<bool> {
        let mut all = self.modules()?;
        let before = all.len();
        all.retain(|m| m.name != name);
        self.save_modules(&all)?;
        Ok(all.len() != before)
    }

    /// The sources the user added, in order.
    ///
    /// # Errors
    /// When the file cannot be read.
    pub fn sources(&self) -> io::Result<Vec<(String, SourceKey)>> {
        Ok(read_lines(&self.dir.join("sources"))?
            .iter()
            .filter_map(|w| match w.as_slice() {
                [s, url, key] if s == "source" => Some((url.clone(), SourceKey::parse(key)?)),
                _ => None,
            })
            .collect())
    }

    /// Adds a source (or gives an existing URL a new key).
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn add_source(&self, url: &str, key: SourceKey) -> io::Result<()> {
        let mut all = self.sources()?;
        all.retain(|(u, _)| u != url);
        all.push((url.to_string(), key));
        self.write_sources(&all, self.official_off())
    }

    /// Whether the user stopped trusting the official source (`official off` in
    /// the sources file): a user may take programs only from sources they chose.
    #[must_use]
    pub fn official_off(&self) -> bool {
        read_lines(&self.dir.join("sources")).unwrap_or_default().iter().any(|w| matches!(w.as_slice(), [a, b] if a == "official" && b == "off"))
    }

    /// Trusts the official source again, or stops trusting it.
    ///
    /// # Errors
    /// When the file cannot be read or written.
    pub fn set_official(&self, on: bool) -> io::Result<()> {
        self.write_sources(&self.sources()?, !on)
    }

    fn write_sources(&self, all: &[(String, SourceKey)], official_off: bool) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut text: String = all.iter().map(|(u, k)| format!("source {u} {}\n", k.text())).collect();
        if official_off {
            text.push_str("official off\n");
        }
        replace(&self.dir.join("sources"), text.as_bytes())
    }

    /// The sources to ask, in order: the user's, then the official one unless
    /// the user turned it off.
    #[must_use]
    pub fn trusted_sources(&self) -> Vec<(String, SourceKey)> {
        let mut out = self.sources().unwrap_or_default();
        if let Some(key) = crate::OFFICIAL_KEY.and_then(SourceKey::parse).filter(|_| !self.official_off()) {
            out.push((crate::OFFICIAL_URL.into(), key));
        }
        out
    }

    /// Where the versions that updates replaced are kept, one per module.
    #[must_use]
    pub fn previous(&self) -> Self {
        Self { dir: self.dir.join("previous") }
    }

    /// Where a checked but not installed file named `file_name` waits.
    #[must_use]
    pub fn staged(&self, file_name: &str) -> PathBuf {
        self.dir.join("staged").join(file_name)
    }

    /// The highest `issued` seen from `key`.
    ///
    /// # Errors
    /// When the file cannot be read.
    pub fn seen(&self, key: &SourceKey) -> io::Result<u64> {
        let short = key.short();
        Ok(read_lines(&self.dir.join("seen"))?
            .iter()
            .filter_map(|w| match w.as_slice() {
                [i, k, n] if i == "issued" && *k == short => n.parse().ok(),
                _ => None,
            })
            .max()
            .unwrap_or(0))
    }

    /// Remembers that `key` issued a manifest at `issued`.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn set_seen(&self, key: &SourceKey, issued: u64) -> io::Result<()> {
        let short = key.short();
        let mut lines: Vec<Vec<String>> = read_lines(&self.dir.join("seen"))?.into_iter().filter(|w| w.get(1) != Some(&short)).collect();
        lines.push(vec!["issued".into(), short, issued.to_string()]);
        fs::create_dir_all(&self.dir)?;
        let text: String = lines.iter().map(|w| format!("{}\n", w.join(" "))).collect();
        replace(&self.dir.join("seen"), text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_crypto::Seed;

    #[test]
    fn the_registry_remembers_modules_sources_and_issue_times() {
        let dir = std::env::temp_dir().join(format!("n333-modkit-reg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let r = Registry { dir: dir.clone() };
        let key = SourceKey::of_seed(&Seed::from_bytes([1; 32]));
        assert!(r.modules().unwrap().is_empty() && r.transport().unwrap().is_none());
        r.record(Installed { name: "meet".into(), version: "0.1.0".into(), sha256: [2; 32], key }).unwrap();
        r.record(Installed { name: "tor".into(), version: "0.1.0".into(), sha256: [3; 32], key }).unwrap();
        r.record(Installed { name: "meet".into(), version: "0.2.0".into(), sha256: [4; 32], key }).unwrap();
        let all = r.modules().unwrap();
        assert_eq!(all.iter().map(|m| (m.name.as_str(), m.version.as_str())).collect::<Vec<_>>(), [("meet", "0.2.0"), ("tor", "0.1.0")]);
        assert_eq!(r.transport().unwrap().as_deref(), Some("tor"));
        assert!(r.set_off("tor", true).unwrap() && !r.set_off("tor", true).unwrap());
        assert_eq!(r.off().unwrap(), ["tor"]);
        assert!(r.transport().unwrap().is_none(), "a Tor module switched off carries nothing");
        assert!(r.set_off("tor", false).unwrap() && r.off().unwrap().is_empty());
        assert_eq!(r.transport().unwrap().as_deref(), Some("tor"));
        assert!(r.forget("tor").unwrap() && !r.forget("tor").unwrap());
        r.add_source("https://a.example/m", key).unwrap();
        r.add_source("https://a.example/m", key).unwrap();
        assert_eq!(r.sources().unwrap().len(), 1);
        assert_eq!(r.seen(&key).unwrap(), 0);
        r.set_seen(&key, 9).unwrap();
        r.set_seen(&key, 12).unwrap();
        assert_eq!(r.seen(&key).unwrap(), 12);
        let _ = fs::remove_dir_all(&dir);
    }
}
