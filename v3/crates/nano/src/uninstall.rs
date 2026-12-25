//! `333-nano uninstall`: takes 333 off this computer the way it came on.
//!
//! What it does, in order, so that whatever stops it leaves something whole:
//!
//! 1. every node this program runs is stopped and no longer starts with the machine;
//! 2. the app goes, by what installed it: the system's package manager (as root, which
//!    the system's own window asks for), the folder of an app its user put there, or
//!    this file alone. Where the user says no, or the system cannot, the nodes go on as
//!    before and nothing is changed;
//! 3. with `data`, the home goes too ([`crate::reset`]). It stays unless asked for: a 333
//!    installed again goes on with it.
//!
//! On Windows the last two change places: a program that runs cannot be removed there,
//! so the uninstaller is started last, and waits for this program and the window to end.
//! What this program cannot remove by itself is said before anything begins, with the
//! very command or place.

use crate::catalog::say;
use crate::life;
use crate::reset::{self, Plan, Words, fault, shown_left};
use n333_modkit::app::App;
use n333_modkit::update::{Here, Kind, LINUX_DIR, PROGRAM, as_root, trouble};
use n333_modkit::{kept, os};
use n333_run_std::Home;
use n333_run_std::clear::Fault;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How the 333 this program is part of came to this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Came {
    /// A package of the system's: rpm, deb or Arch.
    Package(Kind),
    /// The Windows installer, whose uninstaller this is.
    Windows(PathBuf),
    /// The macOS app at this place.
    Mac(PathBuf),
    /// The files of an app handed over, which its `install.sh` put into this folder.
    Folder(App),
    /// This program alone.
    Alone(PathBuf),
    /// Some way this program cannot undo.
    Else(Hand),
}

/// What is left to its user.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Hand {
    /// A command to type.
    Type(String),
    /// A folder or file to delete.
    Delete(PathBuf),
    /// A disk image to put away.
    Eject(PathBuf),
    /// The program it was installed with, which this one does not know.
    Manager,
}

impl Hand {
    fn line(&self) -> String {
        match self {
            Self::Type(c) => format!("type {c}"),
            Self::Delete(p) => format!("delete {}", p.display()),
            Self::Eject(p) => format!("eject {}", p.display()),
            Self::Manager => "manager".into(),
        }
    }

    fn told(&self) -> String {
        match self {
            Self::Type(c) => say("uninstall.type", &[c]),
            Self::Delete(p) => say("uninstall.delete", &[&p.display().to_string()]),
            Self::Eject(p) => say("uninstall.eject", &[&p.display().to_string()]),
            Self::Manager => say("uninstall.manager", &[]),
        }
    }
}

/// A path as a shell takes it.
fn quoted(p: &Path) -> String {
    let p = p.display().to_string();
    if p.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)) { p } else { format!("'{}'", p.replace('\'', "'\\''")) }
}

/// Where `install.sh` puts an app.
fn own_place() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    data.or_else(|| Some(os::user_home()?.join(".local/share"))).map(|d| d.join("333-standard"))
}

/// Whether files can be removed from `dir` by this user.
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".333-{}", std::process::id()));
    let made = std::fs::create_dir(&probe).is_ok();
    let _ = std::fs::remove_dir(&probe);
    made
}

impl Came {
    fn of(nano: &Path) -> Self {
        let Some(app) = App::of(nano) else {
            // A folder of the system's that somebody's package may own.
            let system = nano.starts_with("/usr") && !nano.starts_with("/usr/local");
            return if system {
                Self::Else(Hand::Manager)
            } else if cfg!(windows) {
                Self::Else(Hand::Delete(nano.to_path_buf()))
            } else if nano.parent().is_some_and(writable) {
                Self::Alone(nano.to_path_buf())
            } else {
                Self::Else(Hand::Type(format!("sudo rm {}", quoted(nano))))
            };
        };
        match Here::of(nano) {
            Some(Here::Kind(Kind::Windows)) => Self::Windows(app.root.join("unins000.exe")),
            Some(Here::Kind(Kind::Mac)) => Self::Mac(app.root),
            Some(Here::Kind(k)) => Self::Package(k),
            Some(Here::Move) => Self::Else(Hand::Eject(app.root)),
            Some(Here::System) if Path::new("/run/ostree-booted").exists() => Self::Else(Hand::Type("rpm-ostree uninstall 333-standard".into())),
            Some(Here::System) => Self::Else(Hand::Manager),
            Some(Here::Handed) | None => {
                if app.root.extension().is_some_and(|e| e == "app") {
                    Self::Mac(app.root)
                } else if own_place().is_some_and(|p| os::resolved(&p) == os::resolved(&app.root)) {
                    Self::Folder(app)
                } else {
                    Self::Else(Hand::Delete(app.root))
                }
            }
        }
    }

    /// For the window: `app KIND[ PLACE]`, and what is left to the user, if anything.
    fn lines(&self) -> Vec<String> {
        match self {
            Self::Package(k) => vec![format!("app {}", k.word())],
            Self::Windows(_) => vec!["app windows".into()],
            Self::Mac(p) => vec![format!("app mac {}", p.display())],
            Self::Folder(a) => vec![format!("app folder {}", a.root.display())],
            Self::Alone(p) => vec![format!("app alone {}", p.display())],
            Self::Else(h) => vec!["app else".into(), format!("hand {}", h.line())],
        }
    }

    fn told(&self) -> String {
        match self {
            Self::Package(k) => say("uninstall.package", &[k.word()]),
            Self::Windows(_) => say("uninstall.windows", &[]),
            Self::Mac(p) | Self::Alone(p) => say("uninstall.place", &[&p.display().to_string()]),
            Self::Folder(a) => say("uninstall.place", &[&a.root.display().to_string()]),
            Self::Else(h) => h.told(),
        }
    }

    /// Takes the app away. `Err` before anything of it went, as `trouble CODE ABOUT`.
    fn remove(&self, w: Words) -> Result<Vec<PathBuf>, String> {
        match self {
            Self::Package(_) => package(w).map(|()| Vec::new()),
            Self::Windows(uninstaller) => {
                let mut c = Command::new(uninstaller);
                os::apart(c.arg("/SILENT")).spawn().map(|_| Vec::new()).map_err(|e| format!("trouble other {}: {e}", uninstaller.display()))
            }
            Self::Mac(app) => mac(app).map(|()| Vec::new()),
            Self::Folder(app) => Ok(folder(app)),
            Self::Alone(file) => std::fs::remove_file(file).map(|()| Vec::new()).map_err(|e| format!("trouble stuck {}: {e}", file.display())),
            Self::Else(_) => Ok(Vec::new()),
        }
    }
}

/// `333-install remove`, as root: at once for root, through `sudo` in a terminal, else
/// through the system's own window.
fn package(w: Words) -> Result<(), String> {
    #[cfg(unix)]
    let root = std::fs::metadata("/proc/self").is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) == 0);
    #[cfg(not(unix))]
    let root = false;
    let program = Path::new(LINUX_DIR).join(PROGRAM);
    if root {
        let done = Command::new(program).arg("remove").stdin(Stdio::null()).output().map_err(|e| format!("trouble other {e}"))?;
        return if done.status.success() { Ok(()) } else { Err(trouble(&done)) };
    }
    if !w.lines && std::io::stdin().is_terminal() && crate::service::on_path("sudo") {
        let mut c = Command::new("sudo");
        c.arg(program).arg("remove").stdout(Stdio::null()).stderr(Stdio::piped());
        let mut run = c.spawn().map_err(|e| format!("trouble other {e}"))?;
        let why = run.stderr.take().and_then(|e| passed_on(std::io::BufReader::new(e)));
        let done = run.wait().map_err(|e| format!("trouble other {e}"))?;
        return if done.success() { Ok(()) } else { Err(why.unwrap_or_else(|| "trouble cancelled".into())) };
    }
    as_root("remove", &[])
}

/// Shows what `sudo` says as it says it; the last `trouble` line of the remover, which
/// there is only when the password was right.
fn passed_on(said: impl std::io::BufRead) -> Option<String> {
    let mut why = None;
    for line in said.split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line);
        if line.starts_with("trouble ") {
            why = Some(line.trim_end().to_string());
        } else {
            let _ = writeln!(std::io::stderr(), "{line}");
        }
    }
    why
}

/// Takes the macOS app away, asking an administrator where its folder is theirs.
fn mac(app: &Path) -> Result<(), String> {
    let whole = app.extension().is_some_and(|e| e == "app") && app.join("Contents/MacOS/333-standard").is_file();
    if !whole || std::fs::symlink_metadata(app).is_ok_and(|m| m.is_symlink()) {
        return Err(format!("trouble stuck {}", app.display()));
    }
    if app.parent().is_some_and(writable) {
        return std::fs::remove_dir_all(app).map_err(|e| format!("trouble stuck {}: {e}", app.display()));
    }
    // The path comes in as an argument, so it is not read as part of the script.
    let script = ["on run a", "do shell script \"/bin/rm -rf \" & quoted form of item 1 of a with administrator privileges", "end run"];
    let mut c = Command::new("/usr/bin/osascript");
    c.args(script.iter().flat_map(|l| ["-e", l])).arg(app).stdin(Stdio::null());
    let done = c.output().map_err(|e| format!("trouble other {e}"))?;
    match trouble(&done) {
        _ if done.status.success() => Ok(()),
        // AppleScript's number for a window its user closed.
        e if e.contains("(-128)") => Err("trouble cancelled".into()),
        e => Err(e),
    }
}

/// Takes the files of the app away that `install.sh` put there, and its entry in the
/// menu; what is not the app's stays and is named.
fn folder(app: &App) -> Vec<PathBuf> {
    let root = &app.root;
    for p in app.pieces(&n333_modkit::target_here()) {
        let _ = std::fs::remove_file(p.from);
    }
    for f in ["333-app.txt", "333-app.sig"] {
        let _ = std::fs::remove_file(root.join(f));
    }
    for d in ["modules", "esp32", "licenses", ""] {
        let _ = std::fs::remove_dir(root.join(d));
    }
    if let Some(data) = root.parent() {
        for f in ["applications/333-standard.desktop", "icons/hicolor/256x256/apps/333-standard.png"] {
            let _ = std::fs::remove_file(data.join(f));
        }
    }
    if root.exists() { vec![root.clone()] } else { Vec::new() }
}

/// `why` for a person.
fn told(why: &str) -> String {
    let (code, about) = why.strip_prefix("trouble ").unwrap_or(why).split_once(' ').unwrap_or((why.strip_prefix("trouble ").unwrap_or(why), ""));
    match code {
        "cancelled" => say("uninstall.cancelled", &[]),
        "no-agent" => say("uninstall.type", &[about]),
        "busy" => say("uninstall.busy", &[]),
        _ => say("uninstall.failed", &[about]),
    }
}

pub(crate) fn command(home: &Home, words: &[&str]) -> Result<String, String> {
    let w = Words::of(words, &["data", "backups"]).filter(|w| w.data || !w.backups).ok_or_else(|| say("usage", &[]))?;
    let nano = os::this_program().ok_or_else(|| say("error", &["333-nano", "?"]))?;
    let came = Came::of(&nano);
    let nodes = life::homes(&nano, home);
    // Without a home there is only the app to take away.
    let plan = match Plan::of(home) {
        Ok(p) => Some(p),
        Err(Fault::Nothing) => None,
        // One that is no home of 333's keeps the app from nothing, but is not emptied.
        Err(_) if !w.data => None,
        Err(e) => return Err(fault(w, &e)),
    };
    if !w.yes {
        return Ok(asked(home, w, &came, &nodes, plan.as_ref()));
    }
    if reset::window_open(&home.dir) {
        return Err(w.trouble("window", "", say("reset.window", &[])));
    }
    if let Some(p) = plan.as_ref().filter(|_| w.data) {
        reset::keep_backups(p, w)?;
    }
    take(home, w, &came, &nodes, plan.filter(|_| w.data).as_ref()).map(|(left, stuck)| {
        let mut out = done(home, w, &came, &left);
        out.extend(stuck);
        out.join("\n")
    })
}

/// Stops `nodes`, takes the app away, and empties `home` as `plan` says; what stays,
/// and for the window, whose nano is gone then, why the home is not empty.
fn take(home: &Home, w: Words, came: &Came, nodes: &[Home], plan: Option<&Plan>) -> Result<(Vec<PathBuf>, Option<String>), String> {
    // Which of them ran, to go on where the app stays after all.
    let mut ran = Vec::new();
    let back = |why: String, ran: &[Home]| {
        for h in ran {
            let _ = life::start(h);
        }
        why
    };
    for h in nodes {
        match reset::stop(h, w) {
            Ok(on) => ran.extend(on.then(|| h.clone())),
            Err(e) => return Err(back(e, &ran)),
        }
    }
    let empty = || plan.map_or_else(|| Ok(Vec::new()), |p| reset::empty(home, p, w));
    let mut left = Vec::new();
    let last = matches!(came, Came::Windows(_));
    if last {
        left = empty()?;
        // An emptied home has no node to go on with.
        if plan.is_some() {
            ran.retain(|h| h.dir != home.dir);
        }
    }
    match came.remove(w) {
        Ok(l) => left.extend(l),
        Err(why) => return Err(back(if w.lines { why } else { told(&why) }, &ran)),
    }
    if !last {
        match empty() {
            Ok(l) => left.extend(l),
            Err(e) if w.lines => return Ok((left, Some(e))),
            Err(e) => return Err(say("uninstall.app_gone", &[]) + "\n" + &e),
        }
    }
    Ok((left, None))
}

/// What goes and what stays, before anything does.
fn asked(home: &Home, w: Words, came: &Came, nodes: &[Home], plan: Option<&Plan>) -> String {
    let others: Vec<&Home> = nodes.iter().filter(|h| os::resolved(&h.dir) != os::resolved(&home.dir)).collect();
    if w.lines {
        let mut out = came.lines();
        out.extend(others.iter().map(|h| format!("node {}", h.dir.display())));
        out.extend(plan.map(|p| p.lines(home)).unwrap_or_default());
        return out.join("\n");
    }
    let mut out = came.told() + "\n";
    for h in others {
        out.push_str(&(say("uninstall.node", &[&h.dir.display().to_string()]) + "\n"));
    }
    if let Some(p) = plan {
        let (dir, size) = (home.dir.display().to_string(), reset::size(p.found.size));
        let folder = [dir.as_str(), size.as_str()];
        if w.data {
            out.push_str(&(p.told(w) + &say("reset.folder", &folder) + "\n" + &p.left()));
        } else {
            out.push_str(&(say("uninstall.stays", &folder) + "\n"));
        }
    }
    say("uninstall.ask", &[&out])
}

/// What came of it, and what is still on the computer.
fn done(home: &Home, w: Words, came: &Came, left: &[PathBuf]) -> Vec<String> {
    let stays = Some(home.dir.clone()).filter(|d| !w.data && d.is_dir());
    let backups = kept::dir().filter(|d| d.is_dir());
    if w.lines {
        let mut out = Vec::new();
        out.extend(stays.map(|d| format!("folder 0 {}", d.display())));
        out.extend(backups.map(|d| format!("backups {}", d.display())));
        out.extend(left.iter().map(|p| format!("left {}", p.display())));
        out.extend(came.lines().into_iter().filter(|l| l.starts_with("hand ")));
        return out;
    }
    let mut out = vec![match came {
        Came::Else(h) => say("uninstall.stopped", &[]) + "\n" + &h.told(),
        _ => say("uninstall.done", &[]),
    }];
    out.extend(stays.map(|d| say("uninstall.kept", &[&d.display().to_string()])));
    out.extend(backups.map(|d| say("uninstall.backups", &[&d.display().to_string()])));
    out.extend(Some(shown_left(left)).filter(|l| !l.is_empty()));
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn folder_of(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("n333-uninstall-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        os::resolved(&d)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_folder_of_an_app_loses_the_app_and_keeps_what_is_somebody_s() {
        let data = folder_of("folder");
        let root = data.join("333-standard");
        let files = [
            "333-standard",
            "333-nano",
            "333-plugin",
            "install.sh",
            "333-standard.png",
            "333-app.txt",
            "modules/333-manifest.txt",
            "licenses/LICENSE.lyrebird",
        ];
        for f in files.iter().map(|f| root.join(f)).chain([data.join("applications/333-standard.desktop"), data.join("applications/other.desktop")]) {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "x").unwrap();
        }
        let app = App::of(&root.join("333-nano")).unwrap();
        assert_eq!(folder(&app), Vec::<PathBuf>::new());
        assert!(!root.exists() && !data.join("applications/333-standard.desktop").exists() && data.join("applications/other.desktop").is_file());
        // The same with a file of its user in it.
        for f in ["333-standard", "333-nano", "modules/333-manifest.txt", "notes.txt"] {
            std::fs::create_dir_all(root.join("modules")).unwrap();
            std::fs::write(root.join(f), "x").unwrap();
        }
        assert_eq!(folder(&App::of(&root.join("333-nano")).unwrap()), std::slice::from_ref(&root));
        assert!(root.join("notes.txt").is_file() && !root.join("333-nano").exists() && !root.join("modules").exists());
        std::fs::remove_dir_all(data).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_program_alone_and_an_app_on_a_stick_are_told_apart() {
        let d = folder_of("came");
        let nano = d.join("333-nano");
        std::fs::write(&nano, "x").unwrap();
        assert_eq!(Came::of(&nano), Came::Alone(nano.clone()));
        assert_eq!(Came::of(Path::new("/usr/lib/nobody-has-this/333-nano")), Came::Else(Hand::Manager));
        std::fs::create_dir_all(d.join("modules")).unwrap();
        for f in ["333-standard", "modules/333-manifest.txt"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        assert_eq!(Came::of(&nano), Came::Else(Hand::Delete(d.clone())), "where its user unpacked it, it is theirs to delete");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_mac_app_goes_whole_and_nothing_else_does() {
        let d = folder_of("mac");
        let app = d.join("333 Standard.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        assert!(mac(&app).is_err(), "not the app");
        std::fs::write(app.join("Contents/MacOS/333-standard"), "x").unwrap();
        assert!(mac(&d).is_err());
        mac(&app).unwrap();
        assert!(!app.exists() && d.is_dir());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_failure_after_the_password_is_not_a_refusal() {
        assert_eq!(passed_on(&b"Sorry, try again.\nsudo: 3 incorrect password attempts\n"[..]), None);
        assert_eq!(passed_on(&b"note\ntrouble manager rpm: it is locked\n"[..]).as_deref(), Some("trouble manager rpm: it is locked"));
    }

    #[test]
    fn why_it_stopped_is_said_in_words() {
        assert_eq!(told("trouble cancelled"), say("uninstall.cancelled", &[]));
        assert!(told("trouble no-agent sudo /usr/lib/333/remove").contains("sudo /usr/lib/333/remove"));
        assert!(told("trouble manager rpm: it is locked").contains("rpm: it is locked"));
    }
}
