//! `333-nano start`, `stop` and `update`: the node's life on this machine.

use crate::catalog::say;
use crate::service::{self, Job, Kind};
use n333_run_std::{Home, control};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Asks the running node.
pub(crate) fn ask(home: &Home, what: &str) -> Option<String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_io().enable_time().build().ok()?;
    rt.block_on(control::request(&home.control(), what))
}

/// Whether the node of `home` answers its local API now.
fn answers(home: &Home) -> bool {
    n333_modkit::os::request(&home.control(), "status", std::time::Duration::from_secs(2)).is_some()
}

/// Runs the node in the background until the next boot; the old way, and the one
/// left when there is no service manager.
fn background(home: &Home) -> Result<String, String> {
    let pid = spawn(home, &["run"])?;
    Ok(say("start.done", &[&pid.to_string(), &home.log().display().to_string()]))
}

/// The log at `path`, empty, for a node to write: appended to, so the node may
/// empty it while it runs (`n333_run_std`'s logs).
fn new_log(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let log = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    n333_modkit::os::shorten(path, 0)?;
    Ok(log)
}

/// Starts `333-nano --home HOME WORDS...` in the background, its output in the
/// home's log, and returns its process id once it answers its local API.
pub(crate) fn spawn(home: &Home, words: &[&str]) -> Result<u32, String> {
    let log = new_log(&home.log()).map_err(|e| crate::io_error(&home.log(), &e))?;
    let err = log.try_clone().map_err(|e| crate::io_error(&home.log(), &e))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--home").arg(&home.dir).args(words).stdin(Stdio::null()).stdout(log).stderr(err);
    let mut child = n333_modkit::os::no_window(&mut cmd).spawn().map_err(|e| e.to_string())?;
    // A node that cannot run (a broken home, a port in use) ends within moments:
    // say so with its last words instead of a start that did not happen.
    for _ in 0..50 {
        if answers(home) {
            break;
        }
        if child.try_wait().ok().flatten().is_some() {
            let log = std::fs::read_to_string(home.log()).unwrap_or_default();
            let tail: Vec<&str> = log.lines().rev().take(5).collect();
            return Err(say("start.ended", &[&tail.into_iter().rev().collect::<Vec<_>>().join("\n")]));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(child.id())
}

/// Whether `home` is the default home (`~/.333-nano`): its service has the plain name.
fn is_default(home: &Home) -> bool {
    n333_modkit::os::user_home().is_some_and(|h| h.join(".333-nano") == home.dir)
}

/// How the user names each kind of service.
fn shown(kind: Kind) -> &'static str {
    match kind {
        Kind::Systemd | Kind::SystemdRoot => "systemd",
        Kind::Launchd => "launchd",
        Kind::Wsl => "Windows Task Scheduler",
        Kind::Windows => "Windows startup",
        Kind::None => "-",
    }
}

/// `start`: registers the node with the machine's service manager, so it runs
/// again after every reboot, and starts it; says so when it starts held back.
pub(crate) fn start(home: &Home) -> Result<String, String> {
    launch(home).map(|out| out + &crate::direct::held_line(home))
}

fn launch(home: &Home) -> Result<String, String> {
    if ask(home, "status").is_some() {
        return Ok(say("start.running", &[]));
    }
    if home.offline() {
        return Err(say("start.offline", &[]));
    }
    if home.identities().unwrap_or_default().is_empty() {
        return Err(say("no_identity", &[]));
    }
    let kind = service::kind();
    if kind == Kind::None {
        return background(home).map(|m| format!("{m}\n{}", say("start.no_service", &[])));
    }
    let job = Job::here(&home.dir, is_default(home))?;
    let done = service::register(kind, &job).and_then(|p| service::execute(&p));
    match done {
        // A startup entry runs at the next login only: start the node now as well.
        Ok(_) if kind == Kind::Windows => background(home).map(|_| say("start.service", &[&job.name, shown(kind), &home.log().display().to_string()])),
        Ok(warnings) => {
            let mut out = say("start.service", &[&job.name, shown(kind), &home.log().display().to_string()]);
            for w in warnings {
                out.push('\n');
                out.push_str(&say("start.warning", &[&w]));
            }
            Ok(out)
        }
        Err(e) => background(home).map(|m| format!("{m}\n{}", say("start.service_failed", &[shown(kind), &e]))),
    }
}

/// `stop`: stops the node and removes its registration, so it no longer starts
/// with the machine.
pub(crate) fn stop(home: &Home) -> Result<String, String> {
    match end(home)? {
        (_, true) => Ok(say("stop.unregistered", &[shown(service::kind())])),
        (true, false) => Ok(say("stop.done", &[])),
        (false, false) => Err(say("not_running", &[])),
    }
}

/// Stops the node of `home` and takes its registration away; whether it ran, and
/// whether it had one.
pub(crate) fn end(home: &Home) -> Result<(bool, bool), String> {
    let was_running = ask(home, "stop").is_some();
    // Return once it is gone: an installer replaces or removes the program next,
    // which Windows refuses while it runs.
    wait_gone(home);
    let kind = service::kind();
    let job = Job::here(&home.dir, is_default(home))?;
    let removed = match service::unregister(kind, &job)? {
        Some(p) => {
            let warnings = service::execute(&p)?;
            // The node ended by itself when it was asked to; one that still answers
            // is one the service manager was to stop and did not.
            if !warnings.is_empty() && ask(home, "status").is_some() {
                return Err(warnings.join("\n"));
            }
            true
        }
        None => false,
    };
    Ok((was_running, removed))
}

/// The homes whose nodes run with the program `exe` or start with the machine, and
/// `here`, when its node does.
pub(crate) fn homes(exe: &Path, here: &Home) -> Vec<Home> {
    let mut all = service::run_by(service::kind(), exe);
    all.extend(running(exe));
    // Its registration may be one no list can be read from (a task of Windows).
    let registered = || Job::here(&here.dir, is_default(here)).and_then(|j| service::unregister(service::kind(), &j)).is_ok_and(|p| p.is_some());
    if answers(here) || registered() {
        all.insert(0, here.dir.clone());
    }
    let mut out: Vec<Home> = Vec::new();
    for h in all {
        if out.iter().all(|o| n333_modkit::os::resolved(&o.dir) != n333_modkit::os::resolved(&h)) {
            out.push(Home::new(h));
        }
    }
    out
}

/// The homes of the user's running nodes of `exe`, from the list of processes: where no
/// service manager runs them, nothing else names them.
fn running(exe: &Path) -> Vec<PathBuf> {
    if !cfg!(target_os = "linux") {
        return Vec::new();
    }
    let of = |p: PathBuf| {
        // The kernel says so of a program an update replaced while it ran.
        let program = std::fs::read_link(p.join("exe")).ok()?.display().to_string();
        let program = Path::new(program.strip_suffix(" (deleted)").unwrap_or(&program));
        let line = std::fs::read(p.join("cmdline")).ok()?;
        let words: Vec<String> = line.split(|b| *b == 0).filter(|w| !w.is_empty()).map(|w| String::from_utf8_lossy(w).into_owned()).collect();
        match words.as_slice() {
            [_, home, dir, .., run] if program == exe && home == "--home" && run == "run" => Some(PathBuf::from(dir)),
            _ => None,
        }
    };
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| of(e.path())).collect()
}

/// `stop all`: stops every node this program runs on this computer, and has none of
/// them start with it.
pub(crate) fn stop_all(here: &Home) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for h in homes(&exe, here) {
        end(&h)?;
        out.push(say("stop.one", &[&h.dir.display().to_string()]));
    }
    if out.is_empty() { Err(say("not_running", &[])) } else { Ok(out.join("\n")) }
}

/// How often a node looks whether its program is still there, and how many times in a
/// row it is gone before the node ends: an update takes it away for a moment.
const LOOKS: (std::time::Duration, u32) = (std::time::Duration::from_secs(60), 3);

/// Beside a node: ends it once its program was taken away (an app thrown in the bin, a
/// package removed by hand), with what starts it again, so nothing of a 333 that was
/// removed goes on. The home stays.
pub(crate) fn watch_program(home: &Home) {
    let Some(exe) = n333_modkit::os::this_program().filter(|p| p.is_file()) else { return };
    let home = home.clone();
    std::thread::spawn(move || {
        let mut gone = 0;
        while gone < LOOKS.1 {
            std::thread::sleep(LOOKS.0);
            gone = if exe.exists() { 0 } else { gone + 1 };
        }
        // The registration first: once told to stop, this process ends at any moment.
        // Its files alone, for the service manager would end this process with it. A
        // program on a disk that was taken out comes back with its disk.
        if !exe.starts_with("/Volumes")
            && let Ok(job) = Job::here(&home.dir, is_default(&home))
            && let Ok(Some(p)) = service::unregister(service::kind(), &Job { exe, ..job })
        {
            for step in p.steps {
                if let service::Step::Remove(file) = step {
                    let _ = std::fs::remove_file(file);
                }
            }
        }
        let _ = n333_modkit::os::request(&home.control(), "stop", std::time::Duration::from_secs(10));
    });
}

/// As a node starts: its registration says what this release's does, where a package
/// manager put a new program in the place of the one that wrote it.
pub(crate) fn freshen(home: &Home) {
    let plan = Job::here(&home.dir, is_default(home)).ok().and_then(|j| service::freshen(service::kind(), &j));
    if let Some(p) = plan {
        let _ = service::execute(&p);
    }
}

/// Restarts a running node (after a new program or a new transport): through its
/// service when it has one, else as a background process again.
pub(crate) fn restart(home: &Home) -> Result<(), String> {
    let kind = service::kind();
    let job = Job::here(&home.dir, is_default(home))?;
    // A service manager that cannot be reached restarts nothing: this program does.
    if service::restart(kind, &job)?.is_some_and(|p| service::execute(&p).is_ok()) {
        return Ok(());
    }
    let _ = ask(home, "stop");
    wait_gone(home);
    background(home).map(|_| ())
}

/// Runs `f`, which writes the node's files, with the node stopped: a running
/// node is stopped first (two processes never write one journal) and started
/// again after; a node that was not running is to be started by the user.
pub(crate) fn paused(home: &Home, f: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    let running = ask(home, "status").is_some();
    if running && let Err(e) = stop(home) {
        // Whatever of it was stopped runs again: nothing was changed.
        let _ = start(home);
        return Err(e);
    }
    // Started again even when `f` failed: it changed nothing then.
    let done = f();
    if running {
        start(home)?;
        return done;
    }
    Ok(done? + "\n" + &say("rotate.start", &[]))
}

/// Waits, up to fifteen seconds, until a node asked to stop is gone: its journal
/// and its port are free then.
pub(crate) fn wait_gone(home: &Home) {
    let _ = n333_modkit::os::gone(&home.control(), std::time::Duration::from_secs(15));
}

/// `update`: replaces this program with a newer signed release and restarts a
/// running node with it.
pub(crate) fn update(home: &Home, rollback: bool) -> Result<String, String> {
    let (mut out, changed) = if rollback { crate::manage::rollback_self(home)? } else { crate::manage::update_self(home)? };
    if changed && ask(home, "status").is_some() {
        restart(home)?;
        out.push('\n');
        out.push_str(&say("update.restarted", &[]));
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::new_log;
    use std::io::Write;

    #[test]
    fn a_node_starts_with_an_empty_log_that_can_be_emptied_while_it_writes() {
        let path = std::env::temp_dir().join(format!("n333-new-log-{}", std::process::id()));
        std::fs::write(&path, "what the run before said").unwrap();
        let mut log = new_log(&path).unwrap();
        log.write_all(b"one ").unwrap();
        n333_modkit::os::shorten(&path, 0).unwrap();
        log.write_all(b"two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        std::fs::remove_file(&path).unwrap();
    }
}
