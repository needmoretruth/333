//! Starting the node with the machine: `333-nano start` registers it with the
//! system's own service manager and starts it; `333-nano stop` stops it and
//! takes the registration away.
//!
//! - Linux: a systemd user unit, plus linger so it runs from boot, not only from
//!   login (for root, as on a server: a system unit). Without systemd the node
//!   runs in the background until the next boot.
//! - WSL2: a Windows task at logon that starts WSL and the node in it (a WSL
//!   machine runs only while a Windows process holds it open, so a unit inside
//!   WSL would not survive the terminal closing).
//! - macOS: a launchd agent of the user.
//! - Windows: a startup entry of the user.
//!
//! Each home has its own registration, named after the home, so two nodes on one
//! machine do not replace each other's.

mod linux;
mod macos;
mod windows;
mod wsl;

use n333_modkit::manifest::sha256;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A registration: files to write and commands to run, in order. Kept as data so
/// a test can read exactly what would happen without touching the machine.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub files: Vec<(PathBuf, Vec<u8>)>,
    pub steps: Vec<Step>,
    /// Steps whose failure is only a warning (linger needs polkit on some systems).
    pub optional: Vec<usize>,
}

/// One step of a plan.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Run a program with arguments.
    Run(Vec<String>),
    /// Remove a file.
    Remove(PathBuf),
}

/// A [`Step::Run`] of string slices.
pub(crate) fn run(words: &[&str]) -> Step {
    Step::Run(words.iter().map(|s| (*s).to_string()).collect())
}

/// The machine's kind of service manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A systemd user unit (a normal user).
    Systemd,
    /// A systemd system unit (the machine's real root, as on a server).
    SystemdRoot,
    Wsl,
    Launchd,
    /// A startup entry of a Windows user.
    Windows,
    /// None found: a background process until the next boot.
    None,
}

/// Whether this process runs in a user namespace (a container, or the test bed's
/// `unshare -r`) whose service manager it does not share: a service registered
/// from there would run outside it, so none is. A container that runs its own
/// systemd as its first process (the same namespace as ours) keeps its services
/// inside, so that one counts as a machine. Its first process is ours when its
/// owner is a user of our namespace: from inside, a user outside shows as the
/// overflow user (and its namespace link cannot be read without being root).
#[cfg(unix)]
fn in_user_namespace() -> bool {
    use std::os::unix::fs::MetadataExt;
    let mapped = std::fs::read_to_string("/proc/self/uid_map").is_ok_and(|m| m.split_whitespace().collect::<Vec<_>>() != ["0", "0", "4294967295"]);
    let overflow = std::fs::read_to_string("/proc/sys/kernel/overflowuid").ok().and_then(|s| s.trim().parse::<u32>().ok());
    let init_ours = overflow.is_some() && std::fs::metadata("/proc/1").is_ok_and(|m| Some(m.uid()) != overflow);
    mapped && !(init_ours && std::fs::read_to_string("/proc/1/comm").is_ok_and(|c| c.trim() == "systemd"))
}

#[cfg(not(unix))]
const fn in_user_namespace() -> bool {
    false
}

/// Whether this process is root (the owner of `/proc/self` is its user).
#[cfg(unix)]
fn root() -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

#[cfg(not(unix))]
const fn root() -> bool {
    false
}

/// What this machine has.
pub(crate) fn kind() -> Kind {
    if cfg!(target_os = "macos") {
        return Kind::Launchd;
    }
    if cfg!(windows) {
        return Kind::Windows;
    }
    if in_user_namespace() {
        return Kind::None;
    }
    if wsl::detected() {
        return Kind::Wsl;
    }
    let systemd = Path::new("/run/systemd/system").is_dir() && on_path("systemctl");
    match (systemd, root()) {
        (true, false) => Kind::Systemd,
        (true, true) => Kind::SystemdRoot,
        (false, _) => Kind::None,
    }
}

/// Whether `name` is a program on `PATH`.
pub(crate) fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}

/// The registration's name for `home`: plain for the default home, else with 8
/// hex digits of the home's path.
pub(crate) fn name(home: &Path, default: bool) -> String {
    if default {
        return "333-nano".into();
    }
    let h = sha256(home.as_os_str().as_encoded_bytes());
    format!("333-nano-{}", n333_modkit::key::hex(h.get(..4).unwrap_or_default()))
}

/// What a service runs: this program, the home, `run`; and the user's `PATH`, so
/// a module finds the programs it attaches to (`tor`, `lyrebird`) the way it does
/// in the user's terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    pub name: String,
    pub exe: PathBuf,
    pub home: PathBuf,
    pub path: String,
    /// The user's home directory (for the unit and agent folders).
    pub user_home: PathBuf,
}

impl Job {
    /// The job of `home` run by this program.
    pub(crate) fn here(home: &Path, default: bool) -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let home = n333_modkit::os::resolved(home);
        let user_home = n333_modkit::os::user_home().ok_or("HOME is not set")?;
        let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".into());
        Ok(Self { name: name(&home, default), exe, home, path, user_home })
    }
}

/// Runs a plan. Stops at the first failing step that is not optional.
pub(crate) fn execute(plan: &Plan) -> Result<Vec<String>, String> {
    for (path, bytes) in &plan.files {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let mut warnings = Vec::new();
    for (i, step) in plan.steps.iter().enumerate() {
        let words = match step {
            Step::Remove(p) => {
                let _ = std::fs::remove_file(p);
                continue;
            }
            Step::Run(w) => w,
        };
        let Some((program, args)) = words.split_first() else { continue };
        let mut cmd = Command::new(program);
        cmd.args(args).stdin(Stdio::null());
        let out = n333_modkit::os::no_window(&mut cmd).output();
        let ok = out.as_ref().is_ok_and(|o| o.status.success());
        if !ok {
            let why = match &out {
                Ok(o) => String::from_utf8_lossy(&o.stderr).trim().to_string(),
                Err(e) => e.to_string(),
            };
            let line = format!("{}: {why}", words.join(" "));
            if plan.optional.contains(&i) {
                warnings.push(line);
            } else {
                return Err(line);
            }
        }
    }
    Ok(warnings)
}

/// The plan that registers and starts `job` on `kind`.
pub(crate) fn register(kind: Kind, job: &Job) -> Result<Plan, String> {
    match kind {
        Kind::Systemd => Ok(linux::register(job, false)),
        Kind::SystemdRoot => Ok(linux::register(job, true)),
        Kind::Launchd => macos::register(job),
        Kind::Wsl => wsl::register(job),
        Kind::Windows => Ok(windows::register(job)),
        Kind::None => Err("no service manager".into()),
    }
}

/// The plan that stops `job` and removes its registration; `None` when it is not
/// registered.
pub(crate) fn unregister(kind: Kind, job: &Job) -> Result<Option<Plan>, String> {
    Ok(match kind {
        Kind::Systemd => linux::unregister(job, false),
        Kind::SystemdRoot => linux::unregister(job, true),
        Kind::Launchd => macos::unregister(job)?,
        Kind::Wsl => wsl::unregister(job),
        Kind::Windows => windows::unregister(job),
        Kind::None => None,
    })
}

/// The homes whose nodes this machine starts with the program `exe`.
pub(crate) fn run_by(kind: Kind, exe: &Path) -> Vec<PathBuf> {
    let Some(user) = n333_modkit::os::user_home() else { return Vec::new() };
    let homes = |v: Vec<(String, PathBuf)>| v.into_iter().map(|(_, h)| h).collect();
    match kind {
        Kind::Systemd => homes(linux::run_by(&user, exe, false)),
        Kind::SystemdRoot => homes(linux::run_by(&user, exe, true)),
        Kind::Launchd => macos::run_by(&user, exe),
        Kind::Windows => windows::run_by(exe),
        Kind::Wsl | Kind::None => Vec::new(),
    }
}

/// The plan that writes the registration of the running `job` as this release does.
pub(crate) fn freshen(kind: Kind, job: &Job) -> Option<Plan> {
    match kind {
        Kind::Systemd => linux::freshen(job, false),
        Kind::SystemdRoot => linux::freshen(job, true),
        _ => None,
    }
}

/// The plan that restarts a registered `job` (after `333-nano update`).
pub(crate) fn restart(kind: Kind, job: &Job) -> Result<Option<Plan>, String> {
    Ok(match kind {
        Kind::Systemd => linux::restart(job, false),
        Kind::SystemdRoot => linux::restart(job, true),
        Kind::Launchd => macos::restart(job)?,
        Kind::Wsl => wsl::restart(job),
        // A startup entry is not a running service: the node is stopped and
        // started in the background again, as without one.
        Kind::Windows | Kind::None => None,
    })
}

#[cfg(test)]
mod tests;
