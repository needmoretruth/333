//! Bringing this 333 Standard to a newer version, or back to the one before
//! (`spec/modules.md`, section 8).
//!
//! The module `update` looks for a version and downloads its installer; the
//! program `333-install` checks that installer against the release keys and
//! installs it, with an administrator's rights where the system wants them,
//! which the system itself asks for. This part runs the one after the other,
//! opens the new window and closes this one once that shows itself, and does the
//! same with no window at all for a user who chose to have it done by itself.

use crate::catalog::{Lang, say, tr};
use crate::link::Snapshot;
use crate::prefs::Prefs;
use n333_modkit::Registry;
use n333_modkit::app::App;
use n333_modkit::os;
use n333_modkit::update::{Here, Kind, LINUX_DIR, Note, PROGRAM, State, dir, previous, version_dir};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// The version of this window and all that came with it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The module that looks and downloads.
pub const MODULE: &str = "update";
/// The job that asks for a newer version.
pub const LOOK: &str = "standard-look";
/// The job files the download writes how far it is into.
pub const GET: &str = "standard-get";
/// How long the new window may take to show itself.
const OPENS: Duration = Duration::from_secs(60);
/// How often a window left open looks by itself.
const EVERY: u64 = 24 * 3600;
/// The file a window holds locked in its home while it is open.
const WINDOW: &str = "standard-window";
/// How long a notice waits for a press before its program ends.
const NOTICE: Duration = Duration::from_secs(12 * 3600);
/// The name of the app for the notices of macOS and Windows.
#[cfg(not(all(unix, not(target_os = "macos"))))]
const APP_ID: &str = "dev.the333.standard";

/// What the user asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Bring the version found here and open it.
    Update,
    /// Put the version before back.
    Back,
    /// Leave this version for later: it is not told of again.
    Later(String),
    /// Have newer versions installed by themselves, or no longer.
    Auto(bool),
}

/// Where a change of version is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The installer is being downloaded.
    Get,
    /// The system installs it, after its password window where it has one.
    Install,
    /// The version before goes back in, after the same window.
    Back,
    /// The system is asked to let newer versions in without its window.
    Allow,
    /// The new window is opening.
    Open,
    /// The new window is there: this one closes.
    Leave,
    /// It did not work: `trouble CODE ABOUT`. The version that ran still runs.
    Failed(String),
}

/// What the window knows of its version.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// What the last look found.
    pub state: State,
    /// The version put off.
    pub later: Option<String>,
    /// Who can bring this app to a newer version; `None` outside an installed app.
    pub here: Option<Here>,
    /// The version to go back to.
    pub previous: Option<String>,
    /// Whether newer versions are installed by themselves.
    pub auto: bool,
    /// The change under way.
    pub stage: Option<Stage>,
    /// What the change before this window opened came to ([`Note::After`]).
    pub after: Option<String>,
}

impl View {
    /// Reads what the home at `home` says into the view.
    pub fn refresh(&mut self, nano: &Path, home: &Path) {
        if self.here.is_none() {
            self.here = Here::of(nano);
        }
        self.state = State::load(home);
        self.later = Note::Later.read(home);
        self.previous = match self.here {
            Some(Here::Kind(k)) => previous(home, k, VERSION),
            _ => None,
        };
        self.auto = setting(home, "auto").as_deref() == Some("yes");
    }

    /// Whether the day's look is due and the user has not switched it off.
    #[must_use]
    pub fn due(&self, on: bool) -> bool {
        let now = UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
        on && self.here.is_some() && now.saturating_sub(self.state.checked) >= EVERY
    }

    /// Whether a change of version is under way.
    #[must_use]
    pub fn busy(&self) -> bool {
        !matches!(self.stage, None | Some(Stage::Failed(_)))
    }
}

/// What the user set for the module.
fn setting(home: &Path, key: &str) -> Option<String> {
    let settings = std::fs::read_to_string(home.join("settings")).ok()?;
    settings.lines().find_map(|l| l.strip_prefix(&format!("mod.{MODULE}.{key} "))).map(|v| v.trim().to_string())
}

/// Holds the home's window file; `None` when another window has it, or before
/// there is a home.
#[must_use]
pub fn hold_window(home: &Path) -> Option<std::fs::File> {
    if !home.is_dir() {
        return None;
    }
    let f = std::fs::File::options().write(true).create(true).truncate(false).open(home.join(WINDOW)).ok()?;
    f.try_lock().ok().map(|()| f)
}

/// Whether a window is open on this home.
pub(crate) fn window_open(home: &Path) -> bool {
    std::fs::File::open(home.join(WINDOW)).is_ok_and(|f| f.try_lock().is_err())
}

/// The `trouble` line of a program that failed, else its last words as one.
fn trouble(done: &Output) -> String {
    let said = String::from_utf8_lossy(&done.stderr).replace('\r', "\n");
    let line = said.lines().rev().find_map(|l| l.find("trouble ").and_then(|at| l.get(at..)));
    // AppleScript puts the exit status after what it was told.
    line.map_or_else(
        || format!("trouble other {}", said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim()),
        |l| l.trim_end().trim_end_matches(" (1)").to_string(),
    )
}

/// Runs a program of the installation and waits for it.
fn run(cmd: &mut Command) -> Result<(), String> {
    let done = os::no_window(cmd.stdin(Stdio::null())).output().map_err(|e| format!("trouble other {}: {e}", cmd.get_program().to_string_lossy()))?;
    if done.status.success() { Ok(()) } else { Err(trouble(&done)) }
}

/// An installed app to change the version of.
struct Change<'a> {
    kind: Kind,
    app: App,
    /// Its window's program.
    window: PathBuf,
    home: &'a Path,
}

impl<'a> Change<'a> {
    fn of(nano: &Path, home: &'a Path) -> Option<Self> {
        let Some(Here::Kind(kind)) = Here::of(nano) else { return None };
        Some(Self { kind, app: App::of(nano)?, window: nano.with_file_name(os::program_name("333-standard")), home })
    }

    /// Installs the version in the folder `new`, with `old` to go back to; `None`
    /// puts the version before back. Windows only starts it: the files of a
    /// running program cannot be replaced, so it goes on when this program ends.
    fn install(&self, put: Option<(&Path, Option<&Path>)>, unseen: bool) -> Result<(), String> {
        match self.kind {
            Kind::Rpm | Kind::Deb | Kind::Arch => {
                let Some((new, old)) = put else { return as_root(PROGRAM, &["back".as_ref()]) };
                let mut words: Vec<&std::ffi::OsStr> = [Some(new), old].into_iter().flatten().map(Path::as_os_str).collect();
                if Path::new(LINUX_DIR).join(MODULE).is_file() {
                    return as_root(MODULE, &words);
                }
                // pacman writes the files one by one, and a power cut can come
                // between them: what `update` runs does without it.
                words.insert(0, "put".as_ref());
                as_root(PROGRAM, &words)
            }
            Kind::Mac => self.mac(put.map(|(new, _)| new)),
            Kind::Windows => self.windows(put, unseen),
        }
    }

    /// The folder of the version before.
    fn before(&self) -> Result<PathBuf, String> {
        previous(self.home, self.kind, VERSION).map(|v| version_dir(self.home, &v)).ok_or_else(|| "trouble no-previous".to_string())
    }

    fn mac(&self, new: Option<&Path>) -> Result<(), String> {
        let program = self.app.root.join("Contents/MacOS").join(PROGRAM);
        let (word, from) = match new {
            Some(n) => ("put", n.to_path_buf()),
            None => ("back", self.before()?),
        };
        let beside = self.app.root.parent().unwrap_or(Path::new("/"));
        let probe = beside.join(format!(".333-{}", std::process::id()));
        let ours = std::fs::create_dir(&probe).is_ok();
        let _ = std::fs::remove_dir(&probe);
        if ours {
            return run(Command::new(program).arg(word).arg(from).arg("--app").arg(&self.app.root));
        }
        // The folder is an administrator's: macOS asks for one in its own window.
        // The paths come in as arguments, so none is read as part of the script.
        let script = [
            "on run a",
            "do shell script (quoted form of item 1 of a) & \" \" & (item 2 of a) & \" \" & (quoted form of item 3 of a) & \" --app \" & (quoted form of item 4 of a) with administrator privileges",
            "end run",
        ];
        let mut c = Command::new("/usr/bin/osascript");
        c.args(script.iter().flat_map(|l| ["-e", l])).arg(program).arg(word).arg(from).arg(&self.app.root);
        // -128 is AppleScript's number for a window its user closed.
        run(&mut c).map_err(|e| if e.contains("(-128)") { "trouble cancelled".into() } else { e })
    }

    fn windows(&self, put: Option<(&Path, Option<&Path>)>, unseen: bool) -> Result<(), String> {
        let other = |e: std::io::Error| format!("trouble other {e}");
        // A copy, which can go on while the app's own files are replaced.
        let copy = dir(self.home).join(os::program_name(PROGRAM));
        std::fs::copy(self.app.root.join(os::program_name(PROGRAM)), &copy).map_err(other)?;
        let mut c = Command::new(copy);
        match put {
            Some((new, old)) => c.arg("put").arg(new).args(old),
            None => c.arg("back").arg(self.before()?),
        };
        c.arg("--home").arg(self.home).arg("--window").arg(&self.window);
        if unseen {
            c.arg("--unseen");
        }
        let mut child = os::apart(&mut c).stdin(Stdio::piped()).spawn().map_err(other)?;
        // Held by this program until it ends, which is what the other waits for.
        std::mem::forget(child.stdin.take());
        Ok(())
    }

    /// Opens the window of the version now installed; whether it showed itself.
    fn open(&self) -> bool {
        Note::Opened.clear(self.home);
        let Ok(mut child) = os::apart(Command::new(&self.window).arg("--home").arg(self.home)).spawn() else { return false };
        let until = Instant::now() + OPENS;
        while Instant::now() < until {
            if Note::Opened.read(self.home).is_some() {
                return true;
            }
            if !matches!(child.try_wait(), Ok(None)) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = child.kill();
        let _ = child.wait();
        false
    }
}

/// Runs `/usr/lib/333/<name> WORDS` as root, once the system's own window has
/// asked who may: `update` for `333-install put`, which installs only what 333
/// signed.
fn as_root(name: &str, words: &[&std::ffi::OsStr]) -> Result<(), String> {
    let program = Path::new(LINUX_DIR).join(name);
    // What a person types where no such window can open.
    let by_hand = || {
        let quoted = |w: &std::ffi::OsStr| {
            let w = w.to_string_lossy();
            if w.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)) { w.into_owned() } else { format!("'{}'", w.replace('\'', "'\\''")) }
        };
        let words: Vec<String> = words.iter().map(|w| quoted(w)).collect();
        format!("trouble no-agent sudo {} {}", program.display(), words.join(" "))
    };
    let mut c = Command::new("/usr/bin/pkexec");
    c.arg("--disable-internal-agent").arg(&program).args(words).stdin(Stdio::null());
    let Ok(done) = c.output() else { return Err(by_hand()) };
    match done.status.code() {
        Some(0) => Ok(()),
        Some(126) => Err("trouble cancelled".into()),
        Some(127) => Err(by_hand()),
        _ => Err(trouble(&done)),
    }
}

/// Downloads what is not here yet; the folders of the new version and, when it is
/// here, of the one that runs.
fn get(nano: &Path, home: &Path) -> Result<(PathBuf, Option<PathBuf>), String> {
    let done = crate::jobs::nano(nano, home, &[MODULE, "--lines", "get"], &[], None, false, &crate::jobs::stem(GET));
    let done = done.map_err(|e| format!("trouble other {e}"))?;
    if !done.status.success() {
        let why = trouble(&done);
        // A change cut short can leave the node's program new and this one old: the
        // installer brought for it finishes it.
        let here = State::load(home).newer_than(VERSION).map(|f| version_dir(home, &f.version)).filter(|d| d.is_dir());
        return here.filter(|_| why.starts_with("trouble newest")).map(|new| (new, None)).ok_or(why);
    }
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    let value = |key: &str| said.lines().rev().find_map(|l| l.strip_prefix(key)).map(str::to_string);
    let new = value("got ").ok_or_else(|| format!("trouble other {}", said.trim()))?;
    let old = value("old ").map(|v| version_dir(home, &v)).filter(|d| d.is_dir());
    Ok((version_dir(home, &new), old))
}

/// Carries out `ask` on a thread of its own, unless a change is under way.
pub fn start(ask: Ask, nano: PathBuf, home: PathBuf, shared: &Arc<Mutex<Snapshot>>) {
    let put = |shared: &Arc<Mutex<Snapshot>>, s: Option<Stage>| shared.lock().unwrap_or_else(PoisonError::into_inner).update.stage = s;
    match &ask {
        Ask::Later(v) => {
            let _ = Note::Later.write(&home, v);
            put(shared, None);
            return;
        }
        _ if shared.lock().unwrap_or_else(PoisonError::into_inner).update.busy() => return,
        Ask::Update => put(shared, Some(Stage::Get)),
        Ask::Back => put(shared, Some(Stage::Back)),
        Ask::Auto(_) => put(shared, Some(Stage::Allow)),
    }
    let shared = Arc::clone(shared);
    std::thread::spawn(move || {
        let done = change(&ask, &nano, &home, &|s| put(&shared, Some(s)));
        put(&shared, done.map_or_else(|e| Some(Stage::Failed(e)), |leave| leave.then_some(Stage::Leave)));
    });
}

/// Does `ask`, saying each stage; whether this window should close.
fn change(ask: &Ask, nano: &Path, home: &Path, stage: &dyn Fn(Stage)) -> Result<bool, String> {
    let c = Change::of(nano, home).ok_or("trouble no-installer")?;
    let to = match ask {
        Ask::Update => {
            let (new, old) = get(nano, home)?;
            stage(Stage::Install);
            c.install(Some((&new, old.as_deref())), false)?;
            format!("new {}", new.file_name().unwrap_or_default().to_string_lossy())
        }
        Ask::Back => {
            let to = previous(home, c.kind, VERSION).ok_or("trouble no-previous")?;
            c.install(None, false)?;
            // The version gone back from is not offered again by itself.
            let _ = Note::Later.write(home, VERSION);
            format!("gone-back {to}")
        }
        Ask::Auto(on) => {
            if matches!(c.kind, Kind::Rpm | Kind::Deb | Kind::Arch) {
                as_root(PROGRAM, &["auto".as_ref(), if *on { "on" } else { "off" }.as_ref()])?;
            }
            let done = crate::jobs::nano(nano, home, &["module", "set", MODULE, "auto", if *on { "yes" } else { "no" }], &[], None, false, "standard-auto");
            return done.map_err(|e| format!("trouble other {e}")).and_then(|d| if d.status.success() { Ok(false) } else { Err(trouble(&d)) });
        }
        Ask::Later(_) => return Ok(false),
    };
    if c.kind == Kind::Windows {
        // The program that installs opens the new window, and says what came of it.
        return Ok(true);
    }
    stage(Stage::Open);
    let _ = Note::After.write(home, &to);
    if c.open() { Ok(true) } else { Err(format!("trouble not-opened {}", to.split(' ').next_back().unwrap_or_default())) }
}

/// `--update-now`: installs the version the module brought, with no window, for a
/// user who chose that. Where that needs more than they allowed, they are told of
/// the version instead.
pub fn unseen(nano: &Path, home: &Path) {
    let state = State::load(home);
    let (Some(found), Some(c), false) = (state.newer_than(VERSION), Change::of(nano, home), window_open(home)) else { return };
    let (new, old) = (version_dir(home, &found.version), Some(version_dir(home, VERSION)).filter(|d| d.is_dir()));
    match c.install(Some((&new, old.as_deref())), true) {
        Ok(()) if c.kind == Kind::Windows => {}
        Ok(()) => {
            let _ = Note::After.write(home, &format!("new {}", found.version));
            let _ = os::apart(Command::new(&c.window).arg("--home").arg(home).arg("--settle")).spawn();
        }
        Err(why) => {
            if ["unfit", "manager"].iter().any(|code| why.starts_with(&format!("trouble {code}"))) {
                // Tried and not possible here: the window says so when it opens next,
                // and it is not tried again every day.
                let _ = Note::After.write(home, &why);
                let _ = Note::Later.write(home, &found.version);
            } else {
                tell(nano, home);
            }
        }
    }
}

/// `--settle`, after a change nobody saw: the node goes on with the new version and
/// its user is told.
pub fn settle(nano: &Path, home: &Path) {
    crate::link::settle(home, nano);
    if Note::After.read(home).as_deref() == Some(&format!("new {VERSION}")) {
        let lang = Prefs::load(&Prefs::path(home)).lang;
        notice(home, &say(lang, "update.done", &[VERSION]), &news(&State::load(home), VERSION, lang).join("\n"), None);
    }
}

/// `--tell`: a notice of the system about the version found, once for each version.
pub fn tell(nano: &Path, home: &Path) {
    let state = State::load(home);
    let Some(found) = state.newer_than(VERSION) else { return };
    // An open window shows it already.
    if window_open(home) || Here::of(nano).is_none() || Note::Told.read(home).as_ref() == Some(&found.version) {
        return;
    }
    let lang = Prefs::load(&Prefs::path(home)).lang;
    let version = found.version.clone();
    let title = say(lang, "update.new", &[&version]);
    let mut lines = news(&state, &version, lang);
    lines.truncate(2);
    if lines.is_empty() {
        lines.push(tr(lang, "update.tell.open").into());
    }
    let _ = Note::Told.write(home, &version);
    if !notice(home, &title, &lines.join("\n"), None) {
        // Nothing here shows notices: the window will.
        Note::Told.clear(home);
    }
}

/// What `version` made better, in `lang`, else in English.
#[must_use]
pub fn news(state: &State, version: &str, lang: Lang) -> Vec<String> {
    let Some(f) = state.found.as_ref().filter(|f| f.version == version) else { return Vec::new() };
    let of = |code: &str| f.news.iter().filter(|(l, _)| l == code).map(|(_, t)| t.clone()).collect::<Vec<_>>();
    Some(of(lang.code())).filter(|n| !n.is_empty()).unwrap_or_else(|| of("en"))
}

/// Shows the notice of a plugin's program, under the plugin's name, on a thread of
/// its own: it waits for a press.
pub(crate) fn notice_of(home: &Path, whose: &n333_plugin::manifest::Text, title: &str, text: &str) {
    let lang = Prefs::load(&Prefs::path(home)).lang;
    let (home, title, text) = (home.to_path_buf(), format!("{}: {title}", whose.get(lang.code())), text.to_string());
    std::thread::spawn(move || notice(&home, &title, &text, None));
}

/// Shows a notice of the system and opens the window when it is pressed; whether
/// it could be shown. `page`: the page the window opens at.
pub(crate) fn notice(home: &Path, title: &str, body: &str, page: Option<&'static str>) -> bool {
    let lang = Prefs::load(&Prefs::path(home)).lang;
    let mut n = notify_rust::Notification::new();
    n.appname("333 Standard").summary(title).body(body);
    #[cfg(all(unix, not(target_os = "macos")))]
    n.icon("333-standard")
        .action("default", tr(lang, "update.open.window"))
        .action("open", tr(lang, "update.open.window"))
        .hint(notify_rust::Hint::DesktopEntry("333-standard".into()));
    #[cfg(target_os = "macos")]
    let _ = notify_rust::set_application(APP_ID);
    #[cfg(windows)]
    n.app_id(APP_ID).action("open", tr(lang, "update.open.window"));
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let _ = lang;
    let Ok(shown) = n.show() else { return false };
    let home = home.to_path_buf();
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = shown.wait_for_response(|r: &notify_rust::NotificationResponse| {
            use notify_rust::NotificationResponse::{Action, Default};
            if matches!(r, Action(_) | Default)
                && !window_open(&home)
                && let Some(me) = os::this_program()
            {
                let _ = os::apart(Command::new(me).arg("--home").arg(&home).args(page.iter().flat_map(|p| ["--page", p]))).spawn();
            }
        });
        let _ = done.send(());
    });
    let _ = ended.recv_timeout(NOTICE);
    true
}

/// Whether another version of the app set `home` up last: which, `Some(None)` when
/// it was one that did not say.
pub(crate) fn changed(home: &Path) -> Option<Option<String>> {
    let last = std::fs::read_to_string(home.join("standard-version")).ok().map(|t| t.trim().to_string());
    (last.as_deref() != Some(VERSION)).then_some(last)
}

/// Notes that this version has set the home up.
pub(crate) fn noted(home: &Path) {
    let _ = std::fs::write(home.join("standard-version"), format!("{VERSION}\n"));
}

/// Whether the user is told of new versions: the module's own switch.
#[must_use]
pub fn tells(home: &Path) -> bool {
    !Registry::of_home(home).off().unwrap_or_default().iter().any(|n| n == MODULE)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use n333_modkit::update::Found;

    fn failed(stderr: &str) -> String {
        #[cfg(unix)]
        let status = std::os::unix::process::ExitStatusExt::from_raw(256);
        #[cfg(windows)]
        let status = std::os::windows::process::ExitStatusExt::from_raw(1);
        trouble(&Output { status, stdout: Vec::new(), stderr: stderr.into() })
    }

    #[test]
    fn a_failed_install_says_why() {
        assert_eq!(failed("Nothing was installed: x.\ntrouble changed 333.rpm\n"), "trouble changed 333.rpm");
        assert_eq!(failed("0:211: execution error: Nothing.\rtrouble unsigned (1)\n"), "trouble unsigned");
        assert_eq!(failed("Segmentation fault\n"), "trouble other Segmentation fault");
    }

    #[test]
    fn news_is_in_the_windows_language_or_english() {
        let news_in = |n: &[(&str, &str)]| State {
            found: Some(Found { version: "0.333.9".into(), issued: 1, size: 1, news: n.iter().map(|(l, t)| ((*l).into(), (*t).into())).collect() }),
            ..State::default()
        };
        let both = news_in(&[("en", "Faster"), ("ko", "빨라졌습니다")]);
        assert_eq!(news(&both, "0.333.9", Lang::Ko), ["빨라졌습니다"]);
        assert_eq!(news(&news_in(&[("en", "Faster")]), "0.333.9", Lang::Ko), ["Faster"]);
        assert!(news(&both, "0.333.8", Lang::Ko).is_empty());
    }

    #[test]
    fn one_window_holds_its_home() {
        let home = std::env::temp_dir().join(format!("n333-standard-window-{}", std::process::id()));
        assert!(hold_window(&home).is_none(), "no home yet, and none is made");
        std::fs::create_dir_all(&home).unwrap();
        assert!(!window_open(&home));
        let held = hold_window(&home).unwrap();
        assert!(window_open(&home) && hold_window(&home).is_none());
        drop(held);
        assert!(!window_open(&home));
        let _ = std::fs::remove_dir_all(&home);
    }
}
