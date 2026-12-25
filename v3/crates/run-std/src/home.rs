//! A node's directory: its settings, its identities and its journal.
//!
//! ```text
//! <home>/settings          key value lines (see `Settings`)
//! <home>/identities/<n>    32-byte seed (mode 0600), the document (146 bytes in
//!                          version 1, 242 in version 2), then the newest
//!                          recovery or retirement record, if any
//! <home>/identities/<n>.bridges  the roots of its bridges, 64 bytes (mode 0600;
//!                          spec/stable.md 12)
//! <home>/journal/          the journal (n333-store-fs)
//! <home>/offline           there when the home is kept without a network
//! <home>/control.sock      the local API while the node runs
//! <home>/log               the log of a node started in the background
//! ```

use n333_crypto::Seed;
use n333_crypto::bridge::Roots;
use n333_wire::Inception;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// One identity as its file holds it.
#[derive(Debug)]
pub struct Stored {
    /// The seed the node runs on: the first one, or the newest rotation's.
    pub seed: Seed,
    /// The identity document.
    pub inception: Inception,
    /// The newest rotation or retirement record its owner made, if any.
    pub rotation: Option<Vec<u8>>,
    /// The roots of its bridges, if the file beside it holds them.
    pub roots: Option<Roots>,
    /// The file.
    pub file: PathBuf,
}

/// The user's settings. Program defaults apply to what the file does not say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Epoch length in seconds (the main network's unless testing).
    pub net: u32,
    /// The address others dial, or none behind a router.
    pub listen: Option<String>,
    /// The local address the listening socket binds, when the address others dial
    /// is not one of this machine's own (a container behind its host's port, a
    /// 1:1 NAT): `listen` stays what others are told. None binds `listen`.
    pub bind: Option<String>,
    /// The local address of the node's WebSocket gateway for browser tabs
    /// (`crate::gateway`), or none. Only beside `listen`, never with a Tor
    /// transport (whose node is reached by no address of this machine).
    pub websocket: Option<String>,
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
    /// How many neighbours the node keeps (pinned ones count).
    pub neighbours: usize,
    /// Same-network beacons: listen for them, and send them if others can dial
    /// this node.
    pub nearby: bool,
    /// DHT seed addresses (`IP:PORT`) to walk from while the node has no contact.
    pub seeds: Vec<String>,
    /// Meeting points (`HOST:PORT` or `IP:PORT`) besides the built-in ones. Each
    /// learns this node's address.
    pub meets: Vec<String>,
    /// Mainline DHT bootstrap nodes (`HOST:PORT` or `IP:PORT`) besides the
    /// built-in ones.
    pub mainline: Vec<String>,
    /// Whether the built-in meeting points and mainline bootstrap nodes are used
    /// (`crate::entry::DEFAULT_MEETS`, `crate::entry::DEFAULT_MAINLINE`).
    pub default_sources: bool,
    /// Whether the mainline DHT rendezvous runs.
    pub mainline_dht: bool,
    /// A contact file: lines `[IDENTITY@]IP:PORT`.
    pub contacts: Option<String>,
    /// Module settings, `mod.<module>.<key> <value>` lines in file order (a key
    /// may repeat, like Tor bridges); each module gets its own in its Setup.
    pub modules: Vec<(String, String)>,
    /// Whether connections are sealed (`encrypt on|off|only`, `crate::seal`).
    pub encrypt: crate::seal::Encrypt,
    /// Whether the node serves what it observed to archives (spec/archive.md).
    pub serve: bool,
    /// Expert switches, all on by default (spec/stable.md 8 "Switches"): push
    /// this node's own leaves (`push`), pass on others' leaves (`relay`), answer
    /// DHT lookups for others (`lookups`). Off, the node is still recognised
    /// while its leaves arrive.
    pub push: bool,
    /// See [`Settings::push`].
    pub relay: bool,
    /// See [`Settings::push`].
    pub lookups: bool,
    /// Windows of what the node observed it keeps after they leave its
    /// attendance window, and serves (`history N`; the nano keeps none, 333
    /// Standard [`n333_engine::HISTORY_STANDARD`]).
    pub history: u32,
    /// The affiliation this node's identities say, as the place list's code and
    /// a number (`CN-3`, `EARTH`, `7`), empty for none (spec/stable.md 11).
    pub affiliation: String,
    /// The message they say, a code of the word list (`TRUTH`), empty for none.
    pub message: String,
    /// The switch this node keeps when no release named one (`switch EPOCH
    /// SUITE`): a lab rehearses a switch with it before a release names the
    /// real one ([`crate::node::RELEASED_SWITCH`], spec/stable.md 12).
    pub switch: Option<n333_engine::Switch>,
    /// The VPN lock (`vpn NAME [ADDRESS]`, `crate::vpn`): the node connects only
    /// through that VPN, and while it is off nothing of the node leaves.
    pub vpn: Option<crate::vpn::Choice>,
    /// The resolvers names are asked of through the VPN (`vpn-dns IP:PORT`, may
    /// repeat); none means `crate::egress::VPN_RESOLVERS`.
    pub vpn_dns: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            net: n333_rules::MAIN_EPOCH_SECONDS,
            listen: None,
            bind: None,
            websocket: None,
            height: u8::try_from(n333_presence::DEFAULT_HEIGHT).unwrap_or(20),
            join: None,
            pinned: Vec::new(),
            watch: n333_engine::WATCH_PC,
            inherit_age: true,
            genesis: None,
            neighbours: 8,
            nearby: true,
            seeds: Vec::new(),
            meets: Vec::new(),
            mainline: Vec::new(),
            default_sources: true,
            mainline_dht: true,
            contacts: None,
            modules: Vec::new(),
            encrypt: crate::seal::Encrypt::default(),
            serve: true,
            push: true,
            relay: true,
            lookups: true,
            history: 0,
            affiliation: String::new(),
            message: String::new(),
            vpn: None,
            vpn_dns: Vec::new(),
            switch: None,
        }
    }
}

impl Settings {
    /// The settings of module `name`: `(key, value)` without the `mod.<name>.` prefix.
    #[must_use]
    pub fn module(&self, name: &str) -> Vec<(String, String)> {
        let prefix = format!("mod.{name}.");
        self.modules.iter().filter_map(|(k, v)| Some((k.strip_prefix(&prefix)?.to_string(), v.clone()))).collect()
    }

    /// The tag the settings say; none when they name what the lists this build
    /// has do not hold (the node then says nothing rather than something else).
    #[must_use]
    pub fn tag(&self) -> n333_msg::Tag {
        n333_tags::tag_of(&self.affiliation, &self.message, &n333_tags::places(), &n333_tags::words()).unwrap_or_default()
    }

    /// The meeting points to visit: the user's, then the built-in ones unless the
    /// user dropped them.
    #[must_use]
    pub fn meet_points(&self) -> Vec<String> {
        let builtin = crate::entry::DEFAULT_MEETS.iter().filter(|_| self.default_sources).map(|s| (*s).to_string());
        self.meets.iter().cloned().chain(builtin).collect()
    }

    /// The mainline bootstrap nodes: none when the rendezvous is off, else the
    /// user's, then the built-in ones unless the user dropped them.
    #[must_use]
    pub fn mainline_bootstrap(&self) -> Vec<String> {
        if !self.mainline_dht {
            return Vec::new();
        }
        let builtin = crate::entry::DEFAULT_MAINLINE.iter().filter(|_| self.default_sources).map(|s| (*s).to_string());
        self.mainline.iter().cloned().chain(builtin).collect()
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
        n333_modkit::os::control_path(&self.dir)
    }

    /// Whether this home is kept without a network (spec/offline.md): its names sign
    /// here and no node of it ever runs.
    #[must_use]
    pub fn offline(&self) -> bool {
        self.dir.join(n333_modkit::way::OFFLINE).exists()
    }

    /// Makes this home one kept without a network, or one like any other again.
    ///
    /// # Errors
    /// When its mark cannot be written or taken away.
    pub fn set_offline(&self, on: bool) -> io::Result<()> {
        let mark = self.dir.join(n333_modkit::way::OFFLINE);
        if on {
            fs::create_dir_all(&self.dir)?;
            return fs::write(mark, b"");
        }
        fs::remove_file(mark).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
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
                "bind" => s.bind = Some(v.to_string()),
                "websocket" => s.websocket = Some(v.to_string()),
                "height" => s.height = v.parse().map_err(|_| io::ErrorKind::InvalidData)?,
                "join" => s.join = Some(v.to_string()),
                "pin" => s.pinned.push(v.to_string()),
                "watch" => s.watch = v.parse().map_err(|_| io::ErrorKind::InvalidData)?,
                "inherit-age" => s.inherit_age = v != "0",
                "genesis" => s.genesis = Some(v.to_string()),
                "neighbours" => s.neighbours = v.parse().map_err(|_| io::ErrorKind::InvalidData)?,
                "nearby" => s.nearby = v != "0",
                "seed" => s.seeds.push(v.to_string()),
                "meet" => s.meets.push(v.to_string()),
                "mainline" => s.mainline.push(v.to_string()),
                "default-sources" => s.default_sources = v != "0",
                "mainline-dht" => s.mainline_dht = v != "0",
                "contacts" => s.contacts = Some(v.to_string()),
                "encrypt" => s.encrypt = crate::seal::Encrypt::parse(v).ok_or(io::ErrorKind::InvalidData)?,
                "serve" => s.serve = v != "0",
                "push" => s.push = v != "0",
                "relay" => s.relay = v != "0",
                "lookups" => s.lookups = v != "0",
                "history" => s.history = v.parse().map_err(|_| io::ErrorKind::InvalidData)?,
                "affiliation" => s.affiliation = v.to_string(),
                "message" => s.message = v.to_string(),
                // Never read as no VPN: the node would connect outside it.
                "vpn" => s.vpn = Some(crate::vpn::Choice::parse(v).ok_or(io::ErrorKind::InvalidData)?),
                "vpn-dns" => s.vpn_dns.push(v.to_string()),
                "switch" => s.switch = Some(parse_switch(v).ok_or(io::ErrorKind::InvalidData)?),
                _ if k.starts_with("mod.") => s.modules.push((k.to_string(), v.to_string())),
                _ => {}
            }
        }
        Ok(s)
    }

    /// Writes the settings, whole or not at all: a power cut leaves the old file or
    /// the new one, never one that lost its last lines.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut out = format!("net {}\nheight {}\nwatch {}\ninherit-age {}\n", s.net, s.height, s.watch, u8::from(s.inherit_age));
        out.push_str(&format!("neighbours {}\nnearby {}\n", s.neighbours, u8::from(s.nearby)));
        out.push_str(&format!("default-sources {}\nmainline-dht {}\nserve {}\n", u8::from(s.default_sources), u8::from(s.mainline_dht), u8::from(s.serve)));
        out.push_str(&format!("push {}\nrelay {}\nlookups {}\n", u8::from(s.push), u8::from(s.relay), u8::from(s.lookups)));
        out.push_str(&format!("encrypt {}\n", s.encrypt.word()));
        for (k, v) in [("affiliation", &s.affiliation), ("message", &s.message)] {
            if !v.is_empty() {
                out.push_str(&format!("{k} {v}\n"));
            }
        }
        out.push_str(&format!("history {}\n", s.history));
        if let Some(w) = s.switch {
            out.push_str(&format!("switch {} {}\n", w.epoch, w.suite.number()));
        }
        let one =
            [("genesis", &s.genesis), ("listen", &s.listen), ("bind", &s.bind), ("websocket", &s.websocket), ("join", &s.join), ("contacts", &s.contacts)];
        for (k, v) in one {
            if let Some(v) = v {
                out.push_str(&format!("{k} {v}\n"));
            }
        }
        if let Some(v) = &s.vpn {
            out.push_str(&format!("vpn {}\n", v.word()));
        }
        let many = [("pin", &s.pinned), ("seed", &s.seeds), ("meet", &s.meets), ("mainline", &s.mainline), ("vpn-dns", &s.vpn_dns)];
        for (k, vs) in many {
            for v in vs {
                out.push_str(&format!("{k} {v}\n"));
            }
        }
        for (k, v) in &s.modules {
            out.push_str(&format!("{k} {v}\n"));
        }
        // The file itself where a link leads to it, with its own permissions.
        let to = self.dir.join("settings");
        let to = fs::canonicalize(&to).unwrap_or(to);
        let next = to.with_extension("new");
        let mut f = fs::File::create(&next)?;
        if let Ok(m) = fs::metadata(&to) {
            fs::set_permissions(&next, m.permissions())?;
        }
        f.write_all(out.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&next, to)
    }

    /// Stores a new identity. The file is readable by its owner only.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn save_identity(&self, seed: &Seed, inception: &Inception, roots: Option<&Roots>) -> io::Result<()> {
        let dir = self.dir.join("identities");
        fs::create_dir_all(&dir)?;
        // After the last one: a node taken away in between leaves its number free.
        let n = fs::read_dir(&dir)?.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok()).max().map_or(0, |n| n.saturating_add(1));
        let file = dir.join(n.to_string());
        if let Some(roots) = roots {
            save_roots(&file, roots)?;
        }
        let mut f = n333_modkit::os::create_private(&file)?;
        let mut bytes = seed.as_bytes().to_vec();
        bytes.extend_from_slice(&inception.to_bytes());
        f.write_all(&bytes)
    }

    /// Every stored identity's seed and document, in the order made.
    ///
    /// # Errors
    /// When the directory cannot be read or a file is damaged.
    pub fn identities(&self) -> io::Result<Vec<(Seed, Inception)>> {
        Ok(self.stored()?.into_iter().map(|s| (s.seed, s.inception)).collect())
    }

    /// Replaces an identity's file after a rotation or retirement: the seed the
    /// node runs on from now on and the record. Written beside it and renamed
    /// over it, so a crash leaves the old file or the new one, whole.
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn replace_identity(&self, file: &Path, seed: &Seed, inception: &Inception, record: &[u8]) -> io::Result<()> {
        write_identity(file, seed, inception, record)
    }

    /// The bytes of each stored identity's files, in the order made, read from the
    /// folder alone: no seed is read for it.
    #[must_use]
    pub fn identity_sizes(&self) -> Vec<u64> {
        let dir = self.dir.join("identities");
        let mut files: Vec<(u32, u64)> = Vec::new();
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Some(n) = e.file_name().to_str().and_then(|n| n.parse().ok()) else { continue };
            let bridges = fs::metadata(roots_file(&e.path())).map_or(0, |m| m.len());
            files.push((n, e.metadata().map_or(0, |m| m.len()) + bridges));
        }
        files.sort_unstable();
        files.into_iter().map(|(_, bytes)| bytes).collect()
    }

    /// Every stored identity, in the order made.
    ///
    /// # Errors
    /// When the directory cannot be read or a file is damaged.
    pub fn stored(&self) -> io::Result<Vec<Stored>> {
        let dir = self.dir.join("identities");
        let mut names: Vec<u32> = match fs::read_dir(&dir) {
            Ok(r) => r.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        names.sort_unstable();
        names.into_iter().map(|n| read_identity(&dir.join(n.to_string()))).collect()
    }
}

/// Reads an identity file: the seed, the identity document and the newest
/// rotation record, if any (the files under `identities/`, and the file
/// `333-nano node copy` writes for another computer).
///
/// # Errors
/// When the file cannot be read or is damaged.
pub fn read_identity(file: &Path) -> io::Result<Stored> {
    let bytes = fs::read(file)?;
    let (seed, doc) = bytes.split_at_checked(32).ok_or(io::ErrorKind::InvalidData)?;
    let seed: [u8; 32] = seed.try_into().map_err(|_| io::ErrorKind::InvalidData)?;
    let len = doc.first().and_then(|v| Inception::encoded_len(*v)).ok_or(io::ErrorKind::InvalidData)?;
    let (doc, rest) = doc.split_at_checked(len).ok_or(io::ErrorKind::InvalidData)?;
    let inception = Inception::from_bytes(doc).ok_or(io::ErrorKind::InvalidData)?;
    let rotation = (!rest.is_empty()).then(|| rest.to_vec());
    let roots = match fs::read(roots_file(file)) {
        Ok(b) => Some(Roots::from_bytes(&b).filter(|_| b.len() == 64).ok_or(io::ErrorKind::InvalidData)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    Ok(Stored { seed: Seed::from_bytes(seed), inception, rotation, roots, file: file.to_path_buf() })
}

/// The file the roots of `file`'s identity's bridges are kept in.
fn roots_file(file: &Path) -> PathBuf {
    file.with_extension("bridges")
}

/// Writes the roots of the bridges of the identity in `file`, readable by its
/// owner only, whole or not at all: as secret as the seed, and what crosses the
/// identity to the next suite on the switch day (spec/stable.md 12).
///
/// # Errors
/// When the file cannot be written.
pub fn save_roots(file: &Path, roots: &Roots) -> io::Result<()> {
    let to = roots_file(file);
    let next = to.with_extension("bridges-new");
    let _ = fs::remove_file(&next);
    let mut f = n333_modkit::os::create_private(&next)?;
    f.write_all(roots.to_bytes().as_slice())?;
    f.sync_all()?;
    fs::rename(&next, to)
}

/// Writes an identity file readable by its owner only, whole or not at all
/// (written beside it and renamed over it).
///
/// # Errors
/// When the file cannot be written.
pub fn write_identity(file: &Path, seed: &Seed, inception: &Inception, record: &[u8]) -> io::Result<()> {
    let next = file.with_extension("new");
    let _ = fs::remove_file(&next);
    let mut f = n333_modkit::os::create_private(&next)?;
    let mut bytes = seed.as_bytes().to_vec();
    bytes.extend_from_slice(&inception.to_bytes());
    bytes.extend_from_slice(record);
    f.write_all(&bytes)?;
    f.sync_all()?;
    fs::rename(&next, file)
}

/// `EPOCH SUITE` of a `switch` line.
fn parse_switch(v: &str) -> Option<n333_engine::Switch> {
    let (epoch, suite) = v.split_once(' ')?;
    Some(n333_engine::Switch { epoch: epoch.parse().ok()?, suite: n333_crypto::Suite::from_number(suite.trim().parse().ok()?)? })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_bound_address_is_kept_apart_from_the_stated_one() {
        let home = Home::new(std::env::temp_dir().join(format!("n333-home-bind-{}", std::process::id())));
        let switch = Some(n333_engine::Switch { epoch: 28_200_000, suite: n333_crypto::Suite::Two });
        let s = Settings { listen: Some("203.0.113.7:3333".into()), bind: Some("[::]:3333".into()), switch, ..Settings::default() };
        home.save_settings(&s).unwrap();
        assert_eq!(home.settings().unwrap(), s);
        let _ = fs::remove_dir_all(&home.dir);
    }

    /// An identity file holds a document of any version: one made before
    /// 0.12, one with bridges, and one made after a switch in the new suite.
    #[test]
    fn identity_files_of_every_document_version_read_back() {
        use n333_engine::Local;
        let home = Home::new(std::env::temp_dir().join(format!("n333-home-docs-{}", std::process::id())));
        let seed = || Seed::from_bytes([3; 32]);
        let made = [Local::create_v1(seed(), 100, 4), Local::create(seed(), 100, 4), Local::create_in(seed(), 100, 4, n333_crypto::Suite::Two)];
        for (k, (local, _)) in made.into_iter().map(Option::unwrap).enumerate() {
            home.save_identity(local.seed(), &local.inception, local.roots()).unwrap();
            let read = home.identities().unwrap();
            assert_eq!(read.get(k).map(|(_, i)| *i), Some(local.inception), "version {}", local.inception.version());
        }
        let _ = fs::remove_dir_all(&home.dir);
    }
}
