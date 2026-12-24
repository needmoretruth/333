//! `333-mod-share`: hands 333 itself to the next person as one file.
//!
//! GitHub can be blocked, gone, or out of reach with no internet at all. This
//! module writes a file for whoever wants 333: the very app this computer runs
//! ([`tree`]), made with no connection and nothing downloaded before, or what a
//! release has for one kind of computer, or a whole release (every system's
//! installers, the source, the writings; `n333_modkit::copy`). What it is given it
//! checks against the release keys this program carries, and keeps to hand on.
//!
//! It works as a command (`333-nano share export same FOLDER`) whether its switch is on
//! or off. Switched on, it keeps the copy new by itself: it looks for a newer
//! release once a day and downloads it whole.
//!
//! Settings: `mirror URL` (any number, asked before the official source), `every
//! HOURS` (default 24), `first SECONDS` (the first look after start, default 120).

#![forbid(unsafe_code)]

mod bag;
mod beside;
mod copy;
mod get;
mod guide;
mod hand;
mod places;
mod plugins;
mod say;
mod take;
#[cfg(test)]
mod tests;
mod tree;
mod what;
mod write;
mod writings;

use bag::read_up_to;
use copy::Copy;
use n333_fetch::{Via, route};
use n333_modkit::copy::{APP_SIG_NAME, APP_TEXT_NAME, MAX_SIG, MAX_TEXT};
use n333_modkit::keyset::{KeySet, OFFICIAL_KEYS};
use n333_modkit::link::Order;
use n333_modkit::manifest::{SIG_NAME, SIG_NAME_2, TEXT_NAME, TEXT_NAME_2};
use n333_modkit::{Link, Registry};
use say::{Out, Trouble, at, mb};
use std::fs::File;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use tree::{AppList, Tree};
use what::What;

const USAGE: &str = "usage: 333-nano share COMMAND
  (none)                 Show what this computer can hand on, and drives to put it on.
  export WHAT FOLDER [--folder]
                         Write 333 for somebody else into FOLDER, as one file (--folder: as a folder). WHAT:
                           same     the 333 this computer runs, for one of the same kind; needs no internet
                           windows, mac, linux
                                    333 Standard to install there
                           nano     333-nano and its modules, for a Linux server
                           all      everything: every installer, the source, the writings
  get [WHAT]             Download it now and keep it, to export later with no internet. Without WHAT: all.
  take FILE|FOLDER       Check 333 you were given and keep it, to hand on. Other files in the folder are left alone.
  check FILE|FOLDER      Check it against 333's release keys, with no internet.
  numbers                Show the SHA-256 of each installer, for somebody to compare theirs with.
  give FOLDER [--zip]    Put the whole kept copy into FOLDER, as a folder or as one zip file.
  plugins                Show the plugins needmoretruth made for 333 Standard.
  plugin ID              Download one of them, checked.
  look                   Ask which 333 is the newest, and nothing more.
  read [NAME] [ko]       Read the Scripture or another writing of 333. NAME list shows them.
  forget                 Delete what this computer keeps to hand on.";

/// How long the newest list known is not asked for again.
const ASKED: Duration = Duration::from_secs(24 * 3600);

/// The home a command works for.
struct Share {
    home: PathBuf,
    /// The module's own folder in it.
    dir: PathBuf,
    keys: KeySet,
    out: Out,
    /// The node that ran this, and its version: the 333 to hand on as it is.
    nano: Option<(PathBuf, String)>,
}

/// Whether a list and its signature are the ones wanted.
type Good<'a> = &'a dyn Fn(&[u8], &[u8]) -> bool;

impl Share {
    fn new(home: &Path, keys: KeySet, out: Out) -> Self {
        Self { home: home.to_path_buf(), dir: Registry::of_home(home).data("share"), keys, out, nano: None }
    }

    /// The one file the kept whole copy is.
    fn kept_file(&self) -> PathBuf {
        self.dir.join("copy.zip")
    }

    /// Where files of a release issued at `issued` are kept, laid out as a copy.
    fn part_dir(&self, issued: u64) -> PathBuf {
        self.dir.join("parts").join(issued.to_string())
    }

    /// Where apps handed over as they were installed are kept.
    fn apps_dir(&self) -> PathBuf {
        self.dir.join("apps")
    }

    /// Where signed lists are kept: the newest copy's, and by version what tells
    /// an app's files.
    fn lists_dir(&self) -> PathBuf {
        self.dir.join("lists")
    }

    fn kept(&self) -> Result<Copy, Trouble> {
        let file = self.kept_file();
        if file.is_file() { Copy::open(&file, &self.keys) } else { Err(Trouble::None) }
    }

    /// Every release known here, newest first, each reading its files from
    /// wherever they are.
    fn known(&self) -> Vec<Copy> {
        let parts = std::fs::read_dir(self.dir.join("parts")).into_iter().flatten().flatten().map(|e| e.path());
        let mut out: Vec<Copy> = Vec::new();
        for c in self.kept().ok().into_iter().chain(parts.chain([self.lists_dir()]).filter_map(|p| Copy::open(&p, &self.keys).ok())) {
            match out.iter_mut().find(|o| o.same_list(&c)) {
                Some(o) => o.join(c),
                None => out.push(c),
            }
        }
        out.sort_by_key(|c| std::cmp::Reverse(c.list.issued));
        out
    }

    /// The signed list of the apps' files of `version`, when it is here: among
    /// the lists kept, or where the app that runs here was handed over with it,
    /// so whoever gets it next can check it without the internet too.
    fn app_list(&self, version: &str) -> Option<AppList> {
        let beside = self.nano.iter().flat_map(|(nano, _)| nano.ancestors().skip(1).take(2)).map(Path::to_path_buf);
        std::iter::once(self.lists_dir().join(version)).chain(beside).find_map(|dir| {
            let read = |n: &str, max| read_up_to(File::open(dir.join(n)).ok()?, max).ok();
            AppList::of(read(APP_TEXT_NAME, MAX_TEXT)?, read(APP_SIG_NAME, MAX_SIG)?, &self.keys).filter(|a| a.list.version == version)
        })
    }

    /// The 333 this computer runs.
    fn here(&self) -> Option<Tree> {
        let (nano, version) = self.nano.as_ref()?;
        Tree::here(nano, version, &self.home, &self.keys, Some(&self.lists_dir().join(version)))
    }

    /// Holds the module's folder for one run at a time.
    fn hold(&self) -> Result<File, Trouble> {
        std::fs::create_dir_all(&self.dir).map_err(at(&self.dir))?;
        let path = self.dir.join("lock");
        let f = File::options().write(true).create(true).truncate(false).open(&path).map_err(at(&path))?;
        f.try_lock().map_err(|_| Trouble::Busy)?;
        // A run that was cut short left what it was writing.
        for e in [self.dir.clone(), self.apps_dir()].iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
            if e.file_name().to_string_lossy().ends_with("unfinished.zip") {
                let _ = std::fs::remove_file(e.path());
            }
        }
        Ok(f)
    }

    fn status(&self) {
        match self.kept() {
            Ok(c) => {
                let l = &c.list;
                self.out.say(
                    &format!("copy {} {} {}", l.version, l.size(), l.issued),
                    &format!("This computer keeps all of 333 {} ({}). Hand it on: 333-nano share export all FOLDER", l.version, mb(l.size())),
                );
            }
            Err(e) => self.out.say(if e == Trouble::None { "copy none" } else { "copy bad" }, &if e == Trouble::None { String::new() } else { e.to_string() }),
        }
        self.choices();
        let kept = self.keeps();
        if kept > 0 {
            self.out.say(&format!("keeps {kept}"), &format!("Kept to hand on: {}. Delete it: 333-nano share forget", mb(kept)));
        }
        for p in places::all() {
            let free = places::free(&p.path);
            let line = format!("place {} {} {}", p.kind, free.map_or_else(|| "-".into(), |f| f.to_string()), p.path.display());
            let text = if p.kind == "drive" { format!("Drive {}: {} free", p.path.display(), free.map_or_else(|| "?".into(), mb)) } else { String::new() };
            self.out.say(&line, &text);
            // Only on a drive: what lies in a person's own folders is what they
            // just exported.
            for c in places::candidates(&p.path).into_iter().filter(|_| p.kind == "drive") {
                if let Ok(found) = Copy::open(&c, &self.keys) {
                    self.out.say(
                        &format!("found {} {}", found.list.version, c.display()),
                        &format!("333 {} is at {}. Keep it: 333-nano share take {}", found.list.version, c.display(), c.display()),
                    );
                }
            }
        }
    }

    /// Says each thing that can be handed on: its version, its size, and how
    /// much of it has to be downloaded first.
    fn choices(&self) {
        self.out.say("", "What you can hand on (333-nano share export WHAT FOLDER):");
        match self.here() {
            Some(t) => {
                let size = self.packed(&t);
                self.out.say(
                    &format!("choice same {} {} 0 {}", t.version, size.unwrap_or(0), t.target),
                    &format!("  {:<8} {}{}", What::Same.word(), What::Same.about(), size.map(|s| format!("; about {}", mb(s))).unwrap_or_default()),
                );
            }
            None => self.out.say("choice same", ""),
        }
        let mut known = self.known();
        for w in What::ALL.into_iter().filter(|w| *w != What::Same) {
            let text = |more: String| format!("  {:<8} {}; {more}", w.word(), w.about());
            match known.first_mut() {
                Some(c) => {
                    let (size, lack) = self.lack(c, w);
                    let here = if lack == 0 { "is here".into() } else { format!("{} to download", mb(lack)) };
                    self.out.say(&format!("choice {} {} {size} {lack}", w.word(), c.list.version), &text(format!("{}, {here}", mb(size))));
                }
                None => self.out.say(&format!("choice {}", w.word()), &text("to download".into())),
            }
        }
    }

    /// The bytes of `what` in the release of `c`, and how many must be brought.
    fn lack(&self, c: &mut Copy, what: What) -> (u64, u64) {
        let (size, lack) = c.sizes(what);
        // All of it comes as one file.
        (size, if what == What::All && lack > 0 { size } else { lack })
    }

    /// The bytes this module keeps to hand on.
    fn keeps(&self) -> u64 {
        fn size(p: &Path) -> u64 {
            let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
            if m.is_dir() { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| size(&e.path())).sum() } else { m.len() }
        }
        let downloads = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".part"));
        [self.kept_file(), self.dir.join("parts"), self.apps_dir()].iter().map(|p| size(p)).sum::<u64>() + downloads.map(|e| size(&e.path())).sum::<u64>()
    }

    /// The sources to download from: the user's mirrors, then the official one
    /// unless they turned it off.
    fn bases(&self) -> Vec<String> {
        let settings = std::fs::read_to_string(self.home.join("settings")).unwrap_or_default();
        let mut out: Vec<String> = settings.lines().filter_map(|l| l.strip_prefix("mod.share.mirror ")).map(|u| u.trim().to_string()).collect();
        if !Registry::of_home(&self.home).official_off() {
            out.push(n333_modkit::OFFICIAL_URL.to_string());
        }
        out
    }

    /// The way out the node chose, or why nothing goes out.
    fn via(&self, vpn: Option<SocketAddr>) -> Result<Via, Trouble> {
        route(&self.home, vpn).map_err(|h| Trouble::Held(h.to_string()))
    }

    /// How large the one file of the app that runs here is, once it was measured
    /// ([`Self::measure`]): packing it takes a moment.
    fn packed(&self, app: &Tree) -> Option<u64> {
        let said = std::fs::read_to_string(self.dir.join("same-size")).ok()?;
        said.strip_prefix(&format!("{} {} ", app.version, app.size()))?.trim().parse().ok()
    }

    fn measure(&self) {
        let Some(mut app) = self.here().filter(|a| self.packed(a).is_none()) else { return };
        let line = format!("{} {} ", app.version, app.size());
        if std::fs::create_dir_all(&self.dir).is_ok() {
            let _ = n333_modkit::installed::replace(&self.dir.join("same-size"), format!("{line}{}\n", app.packed()).as_bytes());
        }
    }

    /// Asks which release is the newest, and keeps its list. `now`: even when
    /// that was asked today.
    fn look(&self, via: Via, now: bool) -> Result<(), Trouble> {
        let dir = self.lists_dir();
        std::fs::create_dir_all(&dir).map_err(at(&dir))?;
        let list = dir.join(n333_modkit::copy::TEXT_NAME);
        let today = std::fs::metadata(&list).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t < ASKED);
        let mut looked = Ok(());
        if now || !today {
            looked = get::offers(&self.bases(), &dir, &self.keys, via).and_then(|offered| {
                let Some((c, _)) = offered.first() else { return Ok(()) };
                // An old list a mirror still has does not take a newer one's place.
                if Copy::open(&dir, &self.keys).is_ok_and(|have| have.list.issued > c.list.issued) {
                    return Ok(());
                }
                c.signed().iter().try_for_each(|(n, b)| n333_modkit::installed::replace(&dir.join(n), b).map_err(at(&dir)))
            });
        }
        // What tells the files of the app that runs here, once.
        if looked.is_ok()
            && let Some((_, version)) = &self.nano
        {
            self.learn(version, via);
        }
        looked
    }

    /// Brings the signed lists that tell an installed app's files of `version`,
    /// where they are not here yet. `false` when the release is there and has no
    /// list of its app: those before 0.333.2.
    fn learn(&self, version: &str, via: Via) -> bool {
        let dir = self.lists_dir().join(version);
        if std::fs::create_dir_all(&dir).is_err() {
            return true;
        }
        let first = self.keys.first();
        let old = |t: &[u8], s: &[u8]| first.as_ref().is_some_and(|k| k.verifies(t, s));
        let app = |t: &[u8], s: &[u8]| AppList::of(t.to_vec(), s.to_vec(), &self.keys).is_some_and(|a| a.list.version == version);
        let all: [([&str; 2], Good<'_>); 3] =
            [([TEXT_NAME_2, SIG_NAME_2], &|t, s| self.keys.verifies(t, s)), ([TEXT_NAME, SIG_NAME], &old), ([APP_TEXT_NAME, APP_SIG_NAME], &app)];
        for (names, good) in all {
            if names.iter().all(|n| dir.join(n).is_file()) {
                continue;
            }
            if let Some(got) = get::signed(&self.bases(), version, names, &dir, via, good) {
                for (n, b) in names.iter().zip(got) {
                    let _ = n333_modkit::installed::replace(&dir.join(n), &b);
                }
            }
        }
        dir.join(APP_TEXT_NAME).is_file()
            || get::signed(&self.bases(), version, [TEXT_NAME_2, SIG_NAME_2], &dir, via, |t, s| self.keys.verifies(t, s)).is_none()
    }

    /// Downloads a newer whole copy; its version, or `None` when the kept one is
    /// the newest.
    fn get(&self, vpn: Option<SocketAddr>) -> Result<Option<String>, Trouble> {
        let _held = self.hold()?;
        self.get_all(self.via(vpn)?)
    }

    fn get_all(&self, via: Via) -> Result<Option<String>, Trouble> {
        let have = self.kept().ok().map(|c| c.list.issued);
        // The download is the kept file: room for one copy more.
        let got = get::newest(&self.bases(), have, &self.kept_file(), &self.keys, via, self.out)?;
        if let Some(l) = &got {
            self.tidy(l.issued, What::All);
        }
        Ok(got.map(|l| l.version))
    }

    /// Downloads what is not here of `what` in the newest release; its version.
    fn get_part(&self, what: What, via: Via) -> Result<String, Trouble> {
        self.look(via, false)?;
        let mut known = self.known();
        let c = known.first_mut().ok_or(Trouble::None)?;
        let lack: Vec<_> = c.files_of(what).into_iter().filter(|f| !c.has(f)).collect();
        if !lack.is_empty() {
            let to = self.part_dir(c.list.issued);
            room(&self.dir, lack.iter().map(|f| f.size).sum())?;
            self.begin_part(c)?;
            get::files(&self.bases(), &c.list.version, &lack, &to, via, self.out)?;
        }
        self.tidy(c.list.issued, what);
        Ok(c.list.version.clone())
    }

    /// A folder for files of the release of `c`, with its signed list.
    fn begin_part(&self, c: &Copy) -> Result<PathBuf, Trouble> {
        let to = self.part_dir(c.list.issued);
        std::fs::create_dir_all(&to).map_err(at(&to))?;
        for (n, b) in c.signed() {
            n333_modkit::installed::replace(&to.join(n), b).map_err(at(&to))?;
        }
        Ok(to)
    }

    /// Once `what` of the release issued at `issued` is here, older files for the
    /// same computers are not kept any longer.
    fn tidy(&self, issued: u64, what: What) {
        for e in std::fs::read_dir(self.dir.join("parts")).into_iter().flatten().flatten() {
            let dir = e.path();
            let Ok(mut c) = Copy::open(&dir, &self.keys) else { continue };
            if c.list.issued > issued || (c.list.issued == issued && what != What::All) {
                continue;
            }
            for f in c.files_of(what) {
                let _ = std::fs::remove_file(dir.join(&f.path));
            }
            if !What::PARTS.iter().any(|w| c.files_of(*w).iter().any(|f| what::is_program(&f.path) && c.has(f))) {
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }

    fn check(&self, path: &Path) -> Result<(), Trouble> {
        let r = take::examine(self, path)?;
        r.say(self.out);
        r.trouble(path).map_or(Ok(()), Err)?;
        for c in &r.copies {
            let (l, n) = (&c.copy.list, c.found.good.len());
            let whole = c.found.whole();
            let text = if whole {
                format!("Genuine: 333 {}, all {n} files as 333's release keys signed them.", l.version)
            } else {
                format!("Genuine: 333 {}, {} for: {}", l.version, n, take::words(&c.what))
            };
            self.out.say(&format!("ok {} {n} {}", l.version, if whole { "all".into() } else { take::words(&c.what) }), &text);
        }
        for a in &r.apps {
            self.out.say(
                &format!("ok {} {} app", a.tree.version, a.tree.files.len()),
                &format!("Genuine: 333 {} for {}, ready to run.", a.tree.version, a.tree.target),
            );
        }
        Ok(())
    }

    fn numbers(&self) -> Result<(), Trouble> {
        let known = self.known();
        let apps = self.nano.as_ref().and_then(|(_, v)| self.app_list(v));
        if known.is_empty() && apps.is_none() {
            return Err(Trouble::None);
        }
        let of_copy = known.first().into_iter().flat_map(|c| &c.list.files).filter_map(|f| {
            let name = f.path.strip_prefix("install/").or_else(|| f.path.strip_prefix("nano/").filter(|n| n.starts_with("333-nano-")))?;
            Some((name.to_string(), f.sha256()))
        });
        let of_apps =
            apps.iter().flat_map(|a| &a.list.files).filter(|f| tree::first_program(&f.path)).map(|f| (f.path.replace("Contents/MacOS/", ""), f.sha256()));
        for (name, sha) in of_copy.chain(of_apps) {
            self.out.say(&format!("number {name} {sha}"), &format!("{name}\n  {sha}"));
        }
        Ok(())
    }

    fn forget(&self) -> Result<(), Trouble> {
        let _held = self.hold()?;
        if self.keeps() == 0 {
            return Err(Trouble::None);
        }
        for p in [self.dir.join("parts"), self.apps_dir()] {
            if p.is_dir() {
                std::fs::remove_dir_all(&p).map_err(at(&p))?;
            }
        }
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if e.path() == self.kept_file() || e.file_name().to_string_lossy().ends_with(".part") {
                std::fs::remove_file(e.path()).map_err(at(&e.path()))?;
            }
        }
        self.out.say("forgot", "What this computer kept to hand on is deleted.");
        Ok(())
    }

    fn command(&self, words: &[&str]) -> Result<(), Trouble> {
        match words {
            [] => self.status(),
            ["plugins"] => plugins::list(self)?,
            ["plugin", id] => plugins::get(self, id)?,
            // Beside whatever else runs: it only puts new lists in place, whole.
            ["look"] => {
                self.measure();
                self.look(self.via(None)?, false)?;
            }
            ["get"] | ["get", "all"] => match self.get(None)? {
                Some(v) => self.out.say(&format!("got {v}"), &format!("Downloaded and checked: 333 {v}. Hand it on: 333-nano share export all FOLDER")),
                None => self.out.say("newest", "This computer already keeps the newest copy."),
            },
            ["get", word] => {
                let what = What::of(word).filter(|w| What::PARTS.contains(w)).ok_or_else(|| Trouble::Files(USAGE.into()))?;
                let _held = self.hold()?;
                let v = self.get_part(what, self.via(None)?)?;
                self.out.say(&format!("got {v}"), &format!("333 {v} for {word} is here. Hand it on: 333-nano share export {word} FOLDER"));
            }
            ["export", word, into, rest @ ..] if matches!(rest, [] | ["--folder"]) => {
                let what = What::of(word).ok_or_else(|| Trouble::Files(USAGE.into()))?;
                self.export(what, Path::new(into), rest.is_empty())?;
            }
            ["take", from] => self.take(Path::new(from))?,
            ["give", into] => self.give(Path::new(into), false)?,
            ["give", into, "--zip"] | ["give", "--zip", into] => self.give(Path::new(into), true)?,
            ["check", path] => self.check(Path::new(path))?,
            // Used by the release to make the one file from the signed folder.
            ["pack", from, into] => {
                let mut c = Copy::open(Path::new(from), &self.keys)?;
                c.keep_at(Path::new(into), self.out)?;
            }
            ["numbers"] => self.numbers()?,
            ["read", rest @ ..] => writings::read(rest, self.out)?,
            ["forget"] => self.forget()?,
            _ => return Err(Trouble::Files(USAGE.into())),
        }
        Ok(())
    }
}

/// Refuses a place with too little room for `size` bytes.
fn room(place: &Path, size: u64) -> Result<(), Trouble> {
    // What a drive rounds each file up to, and its folders.
    let need = size + size / 50 + 4_000_000;
    places::free(place).filter(|f| *f < need).map_or(Ok(()), |f| Err(Trouble::Room(f, need)))
}

/// Beside a node, switched on: a newer copy once a day.
async fn as_module(keys: KeySet) -> io::Result<()> {
    let mut link = Link::from_stdio()?;
    let setup = link.hello("share", env!("CARGO_PKG_VERSION"), &["share"]).await?;
    let home = setup.get("node-home").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let vpn: Option<SocketAddr> = setup.get(n333_modkit::VPN_PROXY).and_then(|p| p.parse().ok());
    let hours = setup.get("every").and_then(|h| h.parse::<u64>().ok()).filter(|h| (1..=720).contains(h)).unwrap_or(24);
    let first = setup.get("first").and_then(|s| s.parse::<u64>().ok()).unwrap_or(120);
    let mut notice = String::new();
    link.state(&[("ready", "1")]).await?;
    let mut next = tokio::time::Instant::now() + Duration::from_secs(first);
    let (done, mut ended) = tokio::sync::mpsc::unbounded_channel::<String>();
    let mut looking = false;
    loop {
        tokio::select! {
            () = tokio::time::sleep_until(next), if !looking => {
                looking = true;
                let (home, keys, done) = (home.clone(), keys.clone(), done.clone());
                // On a thread of its own: the node is answered while it downloads.
                std::thread::spawn(move || {
                    // The module's output is its link to the node: progress is not said.
                    let share = Share::new(&home, keys, Out { lines: false, quiet: true });
                    let _ = done.send(match share.get(vpn) {
                        Ok(Some(v)) => format!("a copy of 333 {v} is ready to hand on"),
                        Ok(None) => String::new(),
                        Err(e) => e.to_string(),
                    });
                });
            }
            Some(said) = ended.recv() => {
                looking = false;
                next = tokio::time::Instant::now() + Duration::from_secs(hours * 3600);
                notice = said;
                state(&mut link, &notice).await?;
            }
            order = link.order() => match order {
                Order::Ask => state(&mut link, &notice).await?,
                Order::Stop => return Ok(()),
            },
        }
    }
}

async fn state(link: &mut Link, notice: &str) -> io::Result<()> {
    let mut lines = vec![("ready", "1")];
    if !notice.is_empty() {
        lines.push(("notice", notice));
    }
    link.state(&lines).await
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(keys) = OFFICIAL_KEYS.and_then(KeySet::parse) else {
        n333_modkit::errln!("this build carries no release keys");
        return ExitCode::FAILURE;
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (home, rest) = match words.as_slice() {
        // The node starts a module with no words at all.
        [] => {
            let ran = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build().and_then(|rt| rt.block_on(as_module(keys)));
            return ran.map_or_else(
                |e| {
                    n333_modkit::errln!("{e}\n{USAGE}");
                    ExitCode::FAILURE
                },
                |()| ExitCode::SUCCESS,
            );
        }
        ["--home", home, rest @ ..] => (PathBuf::from(home), rest),
        rest => (n333_modkit::os::user_home().unwrap_or_default().join(".333-nano"), rest),
    };
    let lines = rest.first() == Some(&"--lines");
    let out = Out { lines, quiet: false };
    let mut share = Share::new(&home, keys, out);
    // Said by the node that runs a command; one started by hand says it itself.
    share.nano = std::env::var_os(n333_modkit::NANO).map(PathBuf::from).zip(std::env::var(n333_modkit::NANO_VERSION).ok());
    match share.command(rest.get(usize::from(lines)..).unwrap_or_default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            n333_modkit::errln!("{}", if lines { e.line() } else { e.to_string() });
            ExitCode::FAILURE
        }
    }
}
