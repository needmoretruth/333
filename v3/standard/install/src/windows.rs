//! Windows: runs the installer, which works for this user alone and asks for no
//! administrator. The window has to be gone first, since a running program's file
//! cannot be replaced, so this goes on in its place: it waits for the window to
//! end, runs the installer, opens the new window and, when that does not show
//! itself, puts the version before back.
//!
//! The installer is written from the bytes that were checked, opened again so that
//! nobody can write, move or delete it, and compared once more through that handle,
//! which stays open until the installer has ended.

use crate::{Trouble, VERSION, at, keys, says};
use n333_modkit::manifest::newer;
use n333_modkit::os::no_window;
use n333_modkit::update::{Kind, Note, Refused, Release, version_dir};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// `FILE_SHARE_READ`: others may read the file and do nothing else with it.
const SHARE_READ: u32 = 1;
/// How long the new window may take to show itself.
const OPENS: Duration = Duration::from_secs(90);

/// What the command line named.
#[derive(Default)]
struct Named {
    folders: Vec<PathBuf>,
    home: PathBuf,
    /// The app's window program.
    window: Option<PathBuf>,
    /// Nobody is at a window: none opens, the node goes on with the new version.
    unseen: bool,
}

/// Runs the command `args`; `None` when it is none.
pub(crate) fn run(args: &[&str]) -> Option<Result<String, Trouble>> {
    let (what, rest) = args.split_first()?;
    let mut n = Named::default();
    let mut it = rest.iter();
    while let Some(w) = it.next() {
        match *w {
            "--home" => n.home = PathBuf::from(it.next()?),
            "--window" => n.window = Some(PathBuf::from(it.next()?)),
            "--unseen" => n.unseen = true,
            w => n.folders.push(PathBuf::from(w)),
        }
    }
    let first = n.folders.first().filter(|_| !n.home.as_os_str().is_empty())?.clone();
    // Closes when the window that started this ends.
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    let done = match *what {
        "put" => put(&first, &n),
        "back" => set_up(&first, Way::Back).map(|v| (v.clone(), format!("gone-back {v}"))),
        _ => return None,
    };
    let after = match &done {
        Ok((_, after)) => after.clone(),
        Err(e) => e.line(),
    };
    let _ = Note::After.write(&n.home, &after);
    // `put` opened the new window itself and saw it.
    if !matches!(&done, Ok((_, a)) if a.starts_with("new ")) {
        let _ = open(&n);
    }
    Some(done.map(|(v, _)| v))
}

fn put(new: &Path, n: &Named) -> Result<(String, String), Trouble> {
    let version = set_up(new, if whole(n) { Way::Forward } else { Way::Finish })?;
    Note::Opened.clear(&n.home);
    let _ = Note::After.write(&n.home, &format!("new {version}"));
    if n.window.is_none() || opens(n) {
        return Ok((version.clone(), format!("new {version}")));
    }
    set_up(&n.folders.get(1).cloned().unwrap_or_else(|| version_dir(&n.home, VERSION)), Way::Back)?;
    Err(Trouble::Unfit(version))
}

/// Opens the window of `n`.
fn open(n: &Named) -> Option<Child> {
    let mut c = Command::new(n.window.as_ref()?);
    c.arg("--home").arg(&n.home).args(n.unseen.then_some("--settle")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.spawn().ok()
}

/// Whether the new window opens and shows itself; if not, it is ended.
fn opens(n: &Named) -> bool {
    let Some(mut child) = open(n) else { return false };
    if n.unseen {
        // It started: that it runs is what there is to see.
        return !matches!(child.try_wait(), Ok(Some(s)) if !s.success());
    }
    let until = Instant::now() + OPENS;
    while Instant::now() < until {
        if Note::Opened.read(&n.home).is_some() {
            return true;
        }
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

/// Which versions an installer may be of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// A newer one.
    Forward,
    /// A newer one, or this very one: a computer that went off left it half in.
    Finish,
    /// The one before, or this one.
    Back,
}

/// Whether every program of the app is of this version.
fn whole(n: &Named) -> bool {
    n.window.as_ref().is_none_or(|w| says(w, "--version", VERSION) && says(&w.with_file_name("333-nano.exe"), "version", VERSION))
}

/// Runs the installer in the folder `from` to its end; its version.
fn set_up(from: &Path, way: Way) -> Result<String, Trouble> {
    let r = Release::read(from, Kind::Windows, &n333_modkit::target_here(), &keys()?)?;
    let version = r.list.version.clone();
    match way {
        Way::Finish if version == VERSION => {}
        Way::Forward | Way::Finish => r.forward(VERSION, 0)?,
        Way::Back if newer(&version, VERSION) => return Err(Trouble::NoPrevious),
        Way::Back => {}
    }
    let bytes = r.installer(from)?;
    let file = std::env::temp_dir().join(format!("333-install-{}-{version}.exe", std::process::id()));
    std::fs::write(&file, &bytes).map_err(at(&file))?;
    drop(bytes);
    let ran = held(&file, &r).and_then(|_handle| {
        let mut c = Command::new(&file);
        c.args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/NOCANCEL"]).stdin(Stdio::null());
        let status = no_window(&mut c).status().map_err(|e| Trouble::Manager(e.to_string()))?;
        if status.success() { Ok(version.clone()) } else { Err(Trouble::Manager(format!("the installer ended with {status}"))) }
    });
    let _ = std::fs::remove_file(&file);
    ran
}

/// The file `path` open for reading and closed to every change by others, once it
/// is the installer of `r`.
fn held(path: &Path, r: &Release) -> Result<std::fs::File, Trouble> {
    let mut f = std::fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(path).map_err(at(path))?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).map_err(at(path))?;
    if r.file.matches(&bytes) { Ok(f) } else { Err(Trouble::Refused(Refused::Changed(r.name().into()))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use n333_modkit::copy::{File, List};

    #[test]
    fn an_installer_held_open_cannot_be_changed() {
        let path = std::env::temp_dir().join(format!("333-held-{}.exe", std::process::id()));
        std::fs::write(&path, b"setup").unwrap();
        let file = File::of("install/setup.exe", b"setup");
        let r = Release { list: List { version: "0.333.3".into(), issued: 1, files: vec![file.clone()] }, file, signed: [Vec::new(), Vec::new()] };
        let f = held(&path, &r).unwrap();
        assert!(std::fs::write(&path, b"evil").is_err() && std::fs::remove_file(&path).is_err() && std::fs::rename(&path, path.with_extension("x")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"setup");
        drop(f);
        std::fs::write(&path, b"evil").unwrap();
        assert_eq!(held(&path, &r).err(), Some(Trouble::Refused(Refused::Changed("setup.exe".into()))));
        let _ = std::fs::remove_file(&path);
    }
}
