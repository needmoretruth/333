//! A node's directory: its settings, its identities and its journal.
//!
//! ```text
//! <home>/settings          key value lines (see `Settings`)
//! <home>/identities/<n>    32-byte seed (mode 0600) followed by the 146-byte document
//! <home>/journal/          the journal (n333-store-fs)
//! <home>/control.sock      the local API while the node runs
//! <home>/log               the log of a node started in the background
//! ```

use n333_crypto::Seed;
use n333_wire::{INCEPTION_LEN, Inception};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

/// The user's settings. Program defaults apply to what the file does not say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Epoch length in seconds (the main network's unless testing).
    pub net: u32,
    /// The address others dial, or none behind a router.
    pub listen: Option<String>,
    /// Presence batch height for new identities.
    pub height: u8,
    /// An invitation still to be used (`<pin>@<host:port>`).
    pub join: Option<String>,
    /// Identities (texts) to reconcile with first.
    pub pinned: Vec<String>,
    /// How many identities this node watches (K).
    pub watch: usize,
    /// Whether to take seen periods from the contact an invitation named.
    pub inherit_age: bool,
    /// The genesis (identity text) this node keeps to; none means the network its
    /// first contact names.
    pub genesis: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            net: n333_rules::MAIN_EPOCH_SECONDS,
            listen: None,
            height: u8::try_from(n333_presence::DEFAULT_HEIGHT).unwrap_or(20),
            join: None,
            pinned: Vec::new(),
            watch: n333_engine::WATCH_PC,
            inherit_age: true,
            genesis: None,
        }
    }
}

/// A node's directory.
#[derive(Clone, Debug)]
pub struct Home {
    /// Where it is.
    pub dir: PathBuf,
}

impl Home {
    /// The home at `dir`.
    #[must_use]
    pub const fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The journal directory.
    #[must_use]
    pub fn journal(&self) -> PathBuf {
        self.dir.join("journal")
    }

    /// The local API socket.
    #[must_use]
    pub fn control(&self) -> PathBuf {
        self.dir.join("control.sock")
    }

    /// The log file of a background node.
    #[must_use]
    pub fn log(&self) -> PathBuf {
        self.dir.join("log")
    }

    /// Reads the settings; defaults when there is no file.
    ///
    /// # Errors
    /// When the file exists but cannot be read.
    pub fn settings(&self) -> io::Result<Settings> {
        let text = match fs::read_to_string(self.dir.join("settings")) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(e),
        };
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once(' ') else {
                continue;
            };
            let v = v.trim();
            match k {
                "net" => s.net = v.parse().map_err(|_| io::ErrorKind::InvalidData)?,
                "listen" => s.listen = Some(v.to_string()),
                "height" => s.height = v.parse().map_err(|_| io::ErrorKind::InvalidData)?,
                "join" => s.join = Some(v.to_string()),
                "pin" => s.pinned.push(v.to_string()),
                "watch" => s.watch = v.parse().map_err(|_| io::ErrorKind::InvalidData)?,
                "inherit-age" => s.inherit_age = v != "0",
                "genesis" => s.genesis = Some(v.to_string()),
                _ => {}
            }
        }
        Ok(s)
    }

    /// Writes the settings.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut out = format!("net {}\nheight {}\nwatch {}\ninherit-age {}\n", s.net, s.height, s.watch, u8::from(s.inherit_age));
        if let Some(g) = &s.genesis {
            out.push_str(&format!("genesis {g}\n"));
        }
        if let Some(l) = &s.listen {
            out.push_str(&format!("listen {l}\n"));
        }
        if let Some(j) = &s.join {
            out.push_str(&format!("join {j}\n"));
        }
        for p in &s.pinned {
            out.push_str(&format!("pin {p}\n"));
        }
        fs::write(self.dir.join("settings"), out)
    }

    /// Stores a new identity. The file is readable by its owner only.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn save_identity(&self, seed: &Seed, inception: &Inception) -> io::Result<()> {
        let dir = self.dir.join("identities");
        fs::create_dir_all(&dir)?;
        let n = fs::read_dir(&dir)?.count();
        let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(dir.join(n.to_string()))?;
        let mut bytes = seed.as_bytes().to_vec();
        bytes.extend_from_slice(&inception.to_bytes());
        f.write_all(&bytes)
    }

    /// Every stored identity, in the order made.
    ///
    /// # Errors
    /// When the directory cannot be read or a file is damaged.
    pub fn identities(&self) -> io::Result<Vec<(Seed, Inception)>> {
        let dir = self.dir.join("identities");
        let mut names: Vec<u32> = match fs::read_dir(&dir) {
            Ok(r) => r.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        names.sort_unstable();
        let mut out = Vec::new();
        for n in names {
            let bytes = fs::read(dir.join(n.to_string()))?;
            let (seed, doc) = bytes.split_at_checked(32).ok_or(io::ErrorKind::InvalidData)?;
            let seed: [u8; 32] = seed.try_into().map_err(|_| io::ErrorKind::InvalidData)?;
            let inc = Inception::from_bytes(doc.get(..INCEPTION_LEN).ok_or(io::ErrorKind::InvalidData)?).ok_or(io::ErrorKind::InvalidData)?;
            out.push((Seed::from_bytes(seed), inc));
        }
        Ok(out)
    }
}
