//! `333-nano start`, `stop` and `update`: the node's life on this machine.

use crate::catalog::say;
use crate::service::{self, Job, Kind};
use n333_run_std::{Home, control};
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
    match (was_running, removed) {
        (_, true) => Ok(say("stop.unregistered", &[shown(kind)])),
        (true, false) => Ok(say("stop.done", &[])),
        (false, false) => Err(say("not_running", &[])),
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
