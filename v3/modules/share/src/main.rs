//! `333-mod-share`: hands the whole of 333 to the next person as one folder.
//!
//! GitHub can be blocked, gone, or out of reach with no internet at all. This
//! module keeps one copy of a whole release on this computer (every system's
//! installers, the source, the writings; `n333_modkit::copy`), writes it into a
//! folder or onto a drive, and checks one it is given against the release keys
//! this program carries, all without a connection. The person given it opens
//! `START-HERE.html`, installs, and hands on the same copy.
//!
//! It works as a command (`333-nano share give FOLDER`) whether its switch is on
//! or off. Switched on, it keeps the copy new by itself: it looks for a newer
//! release once a day and downloads it whole.
//!
//! Settings: `mirror URL` (any number, asked before the official source), `every
//! HOURS` (default 24), `first SECONDS` (the first look after start, default 120).

#![forbid(unsafe_code)]

mod beside;
mod copy;
mod get;
mod places;
mod say;
#[cfg(test)]
mod tests;
mod writings;

use copy::{Copy, Given};
use n333_fetch::route;
use n333_modkit::keyset::{KeySet, OFFICIAL_KEYS};
use n333_modkit::link::Order;
use n333_modkit::{Link, Registry};
use say::{Out, Trouble, at, mb};
use std::fs::File;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: 333-nano share COMMAND
  (none)               Show the copy of 333 this computer keeps, drives to put it on, and copies on them.
  get                  Download the newest copy, whole: every system's installers, the source, the writings.
  take FOLDER|FILE     Check a copy you were given and keep it, to hand on.
  give FOLDER [--zip]  Put the copy into FOLDER, as a new folder in it or as one zip file.
  check FOLDER|FILE    Check a copy against 333's release keys, with no internet.
  numbers              Show the SHA-256 of each installer, for the person you hand it to.
  read [NAME] [ko]     Read the Scripture or another writing of 333. NAME list shows them.
  forget               Delete the copy this computer keeps.";

/// The home a command works for.
struct Share {
    home: PathBuf,
    /// The module's own folder in it.
    dir: PathBuf,
    keys: KeySet,
    out: Out,
}

impl Share {
    fn new(home: &Path, keys: KeySet, out: Out) -> Self {
        Self { home: home.to_path_buf(), dir: Registry::of_home(home).data("share"), keys, out }
    }

    /// The one file the kept copy is.
    fn kept_file(&self) -> PathBuf {
        self.dir.join("copy.zip")
    }

    fn kept(&self) -> Result<Copy, Trouble> {
        let file = self.kept_file();
        if file.is_file() { Copy::open(&file, &self.keys) } else { Err(Trouble::None) }
    }

    /// Holds the module's folder for one run at a time.
    fn hold(&self) -> Result<File, Trouble> {
        std::fs::create_dir_all(&self.dir).map_err(at(&self.dir))?;
        let path = self.dir.join("lock");
        let f = File::options().write(true).create(true).truncate(false).open(&path).map_err(at(&path))?;
        f.try_lock().map_err(|_| Trouble::Busy)?;
        // A run that was cut short left what it was writing.
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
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
                    &format!("This computer keeps a copy of 333 {} ({}). Hand it on: 333-nano share give FOLDER", l.version, mb(l.size())),
                );
            }
            Err(e) => self.out.say(if e == Trouble::None { "copy none" } else { "copy bad" }, &e.to_string()),
        }
        for p in places::all() {
            let free = places::free(&p.path);
            let line = format!("place {} {} {}", p.kind, free.map_or_else(|| "-".into(), |f| f.to_string()), p.path.display());
            let text = if p.kind == "drive" { format!("Drive {}: {} free", p.path.display(), free.map_or_else(|| "?".into(), mb)) } else { String::new() };
            self.out.say(&line, &text);
            for c in places::candidates(&p.path) {
                if let Ok(found) = Copy::open(&c, &self.keys) {
                    self.out
                        .say(&format!("found {} {}", found.list.version, c.display()), &format!("A copy of 333 {} is at {}", found.list.version, c.display()));
                }
            }
        }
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

    /// Downloads a newer copy; its version, or `None` when the kept one is the
    /// newest.
    fn get(&self, vpn: Option<SocketAddr>) -> Result<Option<String>, Trouble> {
        let _held = self.hold()?;
        let via = route(&self.home, vpn).map_err(|h| Trouble::Held(h.to_string()))?;
        let have = self.kept().ok().map(|c| c.list.issued);
        // The download is the kept file: room for one copy more.
        let got = get::newest(&self.bases(), have, &self.kept_file(), &self.keys, via, self.out)?;
        Ok(got.map(|l| l.version))
    }

    fn take(&self, from: &Path) -> Result<(), Trouble> {
        let _held = self.hold()?;
        let mut copy = Copy::open(from, &self.keys)?;
        let (version, issued, size) = (copy.list.version.clone(), copy.list.issued, copy.list.size());
        if let Ok(kept) = self.kept()
            && kept.list.issued >= issued
        {
            copy.check(self.out)?;
            let have = &kept.list.version;
            self.out.say(
                &format!("newer {have}"),
                &format!("That copy of 333 {version} is genuine. This computer already keeps {have}, which is as new, and still does."),
            );
            return Ok(());
        }
        copy.unmixed()?;
        room(&self.dir, size)?;
        copy.keep_at(&self.kept_file(), self.out)?;
        self.out
            .say(&format!("took {version}"), &format!("Checked against 333's release keys, and kept: 333 {version}. Hand it on: 333-nano share give FOLDER"));
        Ok(())
    }

    fn give(&self, into: &Path, zip: bool) -> Result<(), Trouble> {
        let mut copy = self.kept()?;
        if !into.is_dir() {
            return Err(Trouble::NoFolder(into.to_path_buf()));
        }
        let place = n333_modkit::os::resolved(into);
        if place.starts_with(n333_modkit::os::resolved(&self.home)) {
            return Err(Trouble::Inside(place));
        }
        room(&place, copy.list.size())?;
        let given = if zip { copy.write_zip(&place, &self.keys, self.out) } else { copy.write_folder(&place, &self.keys, self.out) }?;
        let (word, path, text) = match &given {
            Given::Made(p) => ("gave", p, "Written and checked"),
            Given::There(p) => ("there", p, "The same copy, whole, was there already"),
        };
        self.out.say(
            &format!("{word} {}", path.display()),
            &format!("{text}: {}\nWhoever you hand it to opens START-HERE.html in it. Nothing of yours is in it. Show them the number of their installer: 333-nano share numbers", path.display()),
        );
        Ok(())
    }

    fn check(&self, path: &Path) -> Result<(), Trouble> {
        let mut c = Copy::open(path, &self.keys)?;
        c.check(self.out)?;
        self.out.say(
            &format!("ok {} {}", c.list.version, c.list.files.len()),
            &format!("Genuine: 333 {}, all {} files as 333's release keys signed them.", c.list.version, c.list.files.len()),
        );
        for e in c.others().own {
            self.out.say(&format!("own {e}"), &format!("Not 333's, somebody's own file, and not handed on: {e}"));
        }
        Ok(())
    }

    fn numbers(&self) -> Result<(), Trouble> {
        let c = self.kept()?;
        for f in &c.list.files {
            let name = f.path.strip_prefix("install/").or_else(|| f.path.strip_prefix("nano/").filter(|n| n.starts_with("333-nano-")));
            if let Some(name) = name {
                self.out.say(&format!("number {name} {}", f.sha256()), &format!("{name}\n  {}", f.sha256()));
            }
        }
        Ok(())
    }

    fn forget(&self) -> Result<(), Trouble> {
        let _held = self.hold()?;
        let file = self.kept_file();
        if !file.is_file() {
            return Err(Trouble::None);
        }
        std::fs::remove_file(&file).map_err(at(&file))?;
        self.out.say("forgot", "The copy on this computer is deleted.");
        Ok(())
    }

    fn command(&self, words: &[&str]) -> Result<(), Trouble> {
        match words {
            [] => self.status(),
            ["get"] => match self.get(None)? {
                Some(v) => self.out.say(&format!("got {v}"), &format!("Downloaded and checked: 333 {v}. Hand it on: 333-nano share give FOLDER")),
                None => self.out.say("newest", "This computer already keeps the newest copy."),
            },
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
        eprintln!("this build carries no release keys");
        return ExitCode::FAILURE;
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (home, rest) = match words.as_slice() {
        // The node starts a module with no words at all.
        [] => {
            let ran = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build().and_then(|rt| rt.block_on(as_module(keys)));
            return ran.map_or_else(
                |e| {
                    eprintln!("{e}\n{USAGE}");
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
    match Share::new(&home, keys, out).command(rest.get(usize::from(lines)..).unwrap_or_default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", if lines { e.line() } else { e.to_string() });
            ExitCode::FAILURE
        }
    }
}
