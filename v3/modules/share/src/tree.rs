//! The 333 a computer runs, handed on as it is: the installed app, or a node
//! alone with its modules. Its files are chosen by name out of a list the program
//! knows (`n333_modkit::app`), never by what lies in a folder, so a name, a key, a
//! backup or a setting left there stays there.

use crate::bag::{Bag, Name, read_up_to};
use crate::guide::{self, Page};
use crate::say::{Out, Trouble};
use crate::write::{Given, How, Sheaf, free_name};
use n333_modkit::app::{self, App};
use n333_modkit::copy::{APP_SIG_NAME, APP_TEXT_NAME, List};
use n333_modkit::keyset::KeySet;
use n333_modkit::manifest::{Manifest, SIG_NAME, SIG_NAME_2, TEXT_NAME, TEXT_NAME_2, sha256};
use n333_modkit::{PROGRAM_PREFIX, Registry};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Takes bytes and keeps only how many they were.
struct Tally(u64);

impl io::Write for Tally {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 += u64::try_from(bytes.len()).unwrap_or(0);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The most bytes one file of an app has.
const MAX_FILE: u64 = 1 << 30;
/// When files say they were made where no list tells.
const SOME_DAY: u64 = 1_767_225_600;

/// The signed list of the installed apps' files of one release.
#[derive(Clone)]
pub(crate) struct AppList {
    pub(crate) list: List,
    pub(crate) text: Vec<u8>,
    pub(crate) sig: Vec<u8>,
}

impl AppList {
    pub(crate) fn of(text: Vec<u8>, sig: Vec<u8>, keys: &KeySet) -> Option<Self> {
        Some(Self { list: List::signed_app(&text, &sig, keys)?, text, sig })
    }
}

/// Where a tree's files are read from.
enum From {
    /// Each at a place of its own on this computer.
    Here(BTreeMap<String, PathBuf>),
    /// In a bag somebody was given, under this folder of it.
    Bag(Bag, String),
}

/// An app's files, or a node's.
pub(crate) struct Tree {
    pub(crate) version: String,
    pub(crate) target: String,
    /// A node alone.
    pub(crate) node: bool,
    /// Its files as they are handed on, with their sizes.
    pub(crate) files: Vec<(String, u64)>,
    from: From,
}

/// What a file of a tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Is {
    /// As 333 released it.
    Released,
    /// Named like a released file, with other bytes.
    Changed,
    /// The signed list does not have it: it is not handed on.
    NotOurs,
    /// Nothing here can tell.
    Untold,
}

/// What a tree's files are judged by.
struct Proof {
    app: Option<AppList>,
    manifest: Option<Manifest>,
}

/// What handing a tree on came to.
pub(crate) struct Sent {
    pub(crate) given: Given,
    /// Every file is one the release keys signed.
    pub(crate) proven: bool,
    /// The programs a person starts, with their SHA-256.
    pub(crate) numbers: Vec<(String, String)>,
}

/// Whether the file `path` is a program a person starts first.
pub(crate) fn first_program(path: &str) -> bool {
    ["333-standard", "333-nano"].contains(&path.rsplit('/').next().unwrap_or_default().trim_end_matches(".exe"))
}

/// Whether `path` may be part of a node handed on.
fn of_a_node(path: &str) -> bool {
    path == "333-nano"
        || path.strip_prefix(PROGRAM_PREFIX).is_some_and(n333_modkit::valid_name)
        || [TEXT_NAME, SIG_NAME, TEXT_NAME_2, SIG_NAME_2, "THIRD-PARTY.md"].contains(&path)
}

/// The version and system in a module's file name (`333-mod-x-1.2.3-x86_64-linux`).
fn module_of(name: &str) -> Option<(&str, &str)> {
    let rest = name.strip_prefix(PROGRAM_PREFIX)?;
    let (a, os) = rest.rsplit_once('-')?;
    let (b, arch) = a.rsplit_once('-')?;
    let (_, version) = b.rsplit_once('-')?;
    let target = rest.get(rest.len() - arch.len() - os.len() - 1..)?;
    List::versioned(version).then_some((version, target))
}

impl Tree {
    /// The 333 this computer runs: the app the program `nano` is part of, or the
    /// node with the modules its `home` has.
    pub(crate) fn here(nano: &Path, version: &str, home: &Path, keys: &KeySet, signed: Option<&Path>) -> Option<Self> {
        let target = n333_modkit::target_here();
        let mut from: BTreeMap<String, PathBuf> = BTreeMap::new();
        let node = match App::of(nano) {
            Some(a) => {
                from.extend(a.pieces(&target).into_iter().map(|p| (p.path, p.from)));
                false
            }
            None => {
                if !cfg!(unix) || !nano.is_file() {
                    return None;
                }
                from.insert("333-nano".into(), nano.to_path_buf());
                // What lies beside it is what a person was handed with it.
                for e in nano.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name != "333-nano" && of_a_node(&name) && e.file_type().is_ok_and(|t| t.is_file()) {
                        from.insert(name, e.path());
                    }
                }
                // The modules the home has from 333's own source, as they came.
                let modules = Registry::of_home(home);
                for m in modules.modules().unwrap_or_default() {
                    let p = modules.program(&m.name);
                    if keys.first().as_ref() == Some(&m.key) && std::fs::read(&p).is_ok_and(|b| sha256(&b) == m.sha256) {
                        from.insert(format!("{PROGRAM_PREFIX}{}", m.name), p);
                    }
                }
                for name in signed.into_iter().flat_map(|_| [TEXT_NAME, SIG_NAME, TEXT_NAME_2, SIG_NAME_2]) {
                    if let Some(p) = signed.map(|d| d.join(name)).filter(|p| p.is_file()) {
                        from.insert(name.into(), p);
                    }
                }
                true
            }
        };
        // Nothing of a home, wherever a link or a wrong folder may have led.
        let home = n333_modkit::os::resolved(home);
        let own = |p: &Path| !node && n333_modkit::os::resolved(p).starts_with(&home);
        from.retain(|_, p| !own(p));
        let files = from.iter().map(|(n, p)| (n.clone(), std::fs::metadata(p).map_or(0, |m| m.len()))).collect();
        Some(Self { version: version.into(), target, node, files, from: From::Here(from) })
    }

    /// The app or node whose program lies at `program` among the `names` of what
    /// is at `path`.
    pub(crate) fn given(path: &Path, names: &[Name], program: &str) -> Option<Self> {
        let (dir, name) = program.rsplit_once('/').map_or(("", program), |(d, n)| (d, n));
        let mac = dir == "Contents/MacOS" || dir.ends_with("/Contents/MacOS");
        let root = if mac {
            dir.strip_suffix("Contents/MacOS").unwrap_or_default().to_string()
        } else if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let node = name.trim_end_matches(".exe") == "333-nano";
        let inside: Vec<(&str, u64)> = names.iter().filter(|n| n.plain).filter_map(|n| Some((n.path.strip_prefix(root.as_str())?, n.size))).collect();
        let bag = Bag::open(path).ok()?;
        if node {
            let mut t = Self {
                version: String::new(),
                target: String::new(),
                node,
                files: inside.iter().filter(|(p, _)| of_a_node(p)).map(|(p, s)| ((*p).to_string(), *s)).collect(),
                from: From::Bag(bag, root),
            };
            // Its system is the one its program was made for, by the list with it.
            let nano = t.read("333-nano").ok()?;
            let m = t.text("333-manifest-2.txt").or_else(|| t.text(TEXT_NAME))?;
            let e = Manifest::parse(&m)?.files.into_iter().find(|e| e.name == "333-nano" && e.matches(&nano))?;
            (t.version, t.target) = (e.version, e.target);
            return Some(t);
        }
        // The app's version is that of the list with it: a module may be older.
        let modules = if mac { "Contents/Resources/modules/" } else { "modules/" };
        let (version, target) = inside.iter().filter_map(|(p, _)| module_of(p.strip_prefix(modules)?)).max_by_key(|(v, _)| version_key(v))?;
        let files = inside.iter().filter(|(p, _)| app::belongs(p, target)).map(|(p, s)| ((*p).to_string(), *s)).collect();
        Some(Self { version: version.into(), target: target.into(), node, files, from: From::Bag(bag, root) })
    }

    fn read(&mut self, path: &str) -> io::Result<Vec<u8>> {
        match &mut self.from {
            From::Here(at) => at.get(path).ok_or_else(|| io::ErrorKind::NotFound.into()).and_then(std::fs::File::open).and_then(|f| read_up_to(f, MAX_FILE)),
            From::Bag(bag, root) => bag.read(&format!("{root}{path}"), MAX_FILE),
        }
    }

    fn text(&mut self, path: &str) -> Option<String> {
        self.read(path).ok().and_then(|b| String::from_utf8(b).ok())
    }

    /// The path in the bag of a file of it.
    pub(crate) fn in_bag(&self, path: &str) -> String {
        match &self.from {
            From::Here(_) => path.to_string(),
            From::Bag(_, root) => format!("{root}{path}"),
        }
    }

    /// Its size, unpacked.
    pub(crate) fn size(&self) -> u64 {
        self.files.iter().map(|(_, s)| s).sum()
    }

    /// About how many bytes the one file of it has.
    pub(crate) fn packed(&mut self) -> u64 {
        let mut all = 0;
        for (path, _) in self.files.clone() {
            let mut to = flate2::write::DeflateEncoder::new(Tally(0), flate2::Compression::default());
            let done = self.read(&path).and_then(|b| io::Write::write_all(&mut to, &b)).and_then(|()| to.finish());
            all += done.map_or(0, |t| t.0);
        }
        all
    }

    /// What it is called.
    pub(crate) fn name(&self) -> String {
        let (arch, os) = self.target.split_once('-').unwrap_or(("", &self.target));
        let os = if os == "macos" { "mac" } else { os };
        format!("333-{}-{}-{os}-{arch}", self.version, if self.node { "nano" } else { "app" })
    }

    fn proof(&mut self, app: Option<&AppList>, keys: &KeySet) -> Proof {
        let app = app.filter(|a| !self.node && a.list.version == self.version && a.list.files.iter().any(|f| f.path.split('/').next() == Some(&self.target)));
        let dir = match (self.node, self.target.ends_with("-macos")) {
            (true, _) => "",
            (false, true) => "Contents/Resources/modules/",
            (false, false) => "modules/",
        };
        let sig = self.read(&format!("{dir}{SIG_NAME_2}")).unwrap_or_default();
        let manifest = self.text(&format!("{dir}{TEXT_NAME_2}")).filter(|t| keys.verifies(t.as_bytes(), &sig)).and_then(|t| Manifest::parse(&t));
        Proof { app: app.cloned(), manifest }
    }

    fn judge(&self, proof: &Proof, path: &str, bytes: &[u8]) -> Is {
        let told = |m: bool| if m { Is::Released } else { Is::Changed };
        if let Some(a) = &proof.app {
            let full = format!("{}/{path}", self.target);
            return a.list.files.iter().find(|f| f.path == full).map_or(Is::NotOurs, |f| told(f.matches(bytes)));
        }
        let Some(m) = &proof.manifest else { return Is::Untold };
        let name = path.rsplit('/').next().unwrap_or_default();
        let program = name.trim_end_matches(".exe");
        if name.starts_with("333-manifest") {
            // The one read is signed; the older form beside it is for older programs.
            return if name == TEXT_NAME_2 || name == SIG_NAME_2 { Is::Released } else { Is::Untold };
        }
        if name.starts_with(PROGRAM_PREFIX) {
            return if self.node {
                // An update may have brought a newer module than this list knows.
                let known: Vec<_> = m.files.iter().filter(|e| e.name == name && e.target == self.target).collect();
                if known.is_empty() { Is::NotOurs } else { told(known.iter().any(|e| e.matches(bytes))) }
            } else {
                m.by_file_name(name).map_or(Is::NotOurs, |e| told(e.matches(bytes)))
            };
        }
        // The macOS app's node is signed again for the Mac, so its bytes differ.
        if program == "333-nano" && !self.target.ends_with("-macos") {
            return m
                .files
                .iter()
                .find(|e| e.name == program && e.target == self.target && e.version == self.version)
                .map_or(Is::Untold, |e| told(e.matches(bytes)));
        }
        Is::Untold
    }

    /// Reads every file: what was changed, and whether all of it is proven.
    pub(crate) fn look(&mut self, app: Option<&AppList>, keys: &KeySet) -> (Vec<String>, bool) {
        let proof = self.proof(app, keys);
        let (mut changed, mut proven) = (Vec::new(), true);
        for (path, _) in self.files.clone() {
            let is = self.read(&path).map_or(Is::Changed, |b| self.judge(&proof, &path, &b));
            match is {
                Is::Changed => changed.push(path),
                Is::Untold => proven &= path.starts_with("333-manifest") || path == "THIRD-PARTY.md",
                Is::Released | Is::NotOurs => {}
            }
        }
        // One that lacks a listed file does not run as released.
        if let Some(a) = &proof.app {
            let start = format!("{}/", self.target);
            changed.extend(
                a.list.files.iter().filter_map(|f| f.path.strip_prefix(&start)).filter(|p| !self.files.iter().any(|(q, _)| q == p)).map(str::to_string),
            );
        }
        (changed, proven)
    }

    /// Writes it into `into` as a folder or as one zip file.
    ///
    /// # Errors
    /// When a file is named like a released one and is another, or cannot be
    /// written; what was written so far is taken away again.
    pub(crate) fn write(&mut self, into: &Path, zip: bool, app: Option<&AppList>, keys: &KeySet, out: Out) -> Result<Sent, Trouble> {
        let proof = self.proof(app, keys);
        let (name, total) = (self.name(), self.size());
        let issued = proof.app.as_ref().map(|a| a.list.issued).or(proof.manifest.as_ref().map(|m| m.issued)).unwrap_or(SOME_DAY);
        let mut sheaf = Sheaf::new(into, &name, zip, SystemTime::UNIX_EPOCH + Duration::from_secs(issued))?;
        let page = if self.node { Page::Node(&self.target) } else { Page::App(&self.target) };
        let mut put = |path: &str, bytes: &[u8], runs: bool| sheaf.put(path, bytes, How { runs, deflate: true });
        for (n, text) in guide::pages(&self.version, page) {
            put(n, text.as_bytes(), false)?;
        }
        put("LICENSE", crate::copy::LICENSE, false)?;
        put("NOTICE", crate::copy::NOTICE, false)?;
        if let Some(a) = &proof.app {
            put(APP_TEXT_NAME, &a.text, false)?;
            put(APP_SIG_NAME, &a.sig, false)?;
        }
        let dir = if self.node { String::new() } else { format!("{}/", app::folder(&self.target)) };
        let (mut done, mut proven, mut numbers) = (0, true, Vec::new());
        for (path, size) in self.files.clone() {
            let bytes = self.read(&path).map_err(|e| Trouble::Files(format!("{path}: {e}")))?;
            match self.judge(&proof, &path, &bytes) {
                Is::Changed => return Err(Trouble::Changed(path)),
                Is::NotOurs => continue,
                Is::Untold => proven &= path.starts_with("333-manifest") || path == "THIRD-PARTY.md",
                Is::Released => {}
            }
            if first_program(&path) {
                numbers.push((path.rsplit('/').next().unwrap_or_default().to_string(), n333_modkit::key::hex(&sha256(&bytes))));
            }
            let runs = app::runs(&path) || (self.node && path.starts_with(PROGRAM_PREFIX));
            put(&format!("{dir}{path}"), &bytes, runs)?;
            done += size;
            out.at(done, total);
        }
        let given = free_name(into, &name, zip, |p| sheaf.is_as(p));
        if let Given::Made(p) = &given {
            sheaf.finish(p)?;
        }
        Ok(Sent { given, proven, numbers })
    }
}

/// A version as numbers, to tell which is newer.
fn version_key(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Reads the signed app list in the folder `dir` of what lies at `path`.
pub(crate) fn list_in(path: &Path, dir: &str, keys: &KeySet) -> Option<AppList> {
    use n333_modkit::copy::{MAX_SIG, MAX_TEXT};
    let mut bag = Bag::open(path).ok()?;
    let mut read = |n: &str, max| bag.read(&format!("{dir}{n}"), max).ok();
    AppList::of(read(APP_TEXT_NAME, MAX_TEXT)?, read(APP_SIG_NAME, MAX_SIG)?, keys)
}
