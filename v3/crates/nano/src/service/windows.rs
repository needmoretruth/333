//! Windows: a startup entry of the user (the `Run` key of the user's registry),
//! which Windows runs at each login.
//!
//! A startup entry rather than a task: any user may add one without asking an
//! administrator, and the desktop app's users are not expected to be one. The
//! entry runs the node inside a console without a window (`conhost.exe
//! --headless`, as the WSL task does), through `cmd.exe` only to add its output
//! to the home's log. The node of a startup entry is not started again if it ends;
//! the desktop app starts it when it is opened.

use super::{Job, Plan, run};
use std::path::{Path, PathBuf};

/// The user's startup entries.
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// The command line the entry runs.
pub(super) fn line(job: &Job) -> String {
    let (exe, home) = (job.exe.display().to_string(), job.home.display().to_string());
    let log = job.home.join("log").display().to_string();
    format!("conhost.exe --headless cmd.exe /d /s /c \"\"{exe}\" --home \"{home}\" run >>\"{log}\" 2>&1\"")
}

pub(super) fn register(job: &Job) -> Plan {
    Plan { files: Vec::new(), steps: vec![run(&["reg.exe", "add", RUN_KEY, "/v", &job.name, "/t", "REG_SZ", "/d", &line(job), "/f"])], optional: Vec::new() }
}

/// The homes in what `reg query` said of the startup entries of nodes of `exe`.
/// Windows writes a path outside the console's own letters as it can, so one with
/// such letters may not be found here; the home at hand is stopped by its own name.
fn homes_in(said: &str, exe: &str) -> Vec<PathBuf> {
    let of = |l: &str| {
        let l = l.trim();
        let line = l.strip_prefix("333-nano")?.split_once("REG_SZ")?.1;
        let (program, rest) = line.split_once("\"\"")?.1.split_once("\" --home \"")?;
        program.eq_ignore_ascii_case(exe).then(|| PathBuf::from(rest.split("\" run ").next().unwrap_or(rest)))
    };
    said.lines().filter_map(of).collect()
}

/// The homes of the nodes of `exe` the user's startup entries run.
pub(super) fn run_by(exe: &Path) -> Vec<PathBuf> {
    let mut cmd = std::process::Command::new("reg.exe");
    cmd.args(["query", RUN_KEY]).stdin(std::process::Stdio::null());
    let said = n333_modkit::os::no_window(&mut cmd).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    homes_in(&said, &exe.display().to_string())
}

/// Whether the entry is there (asks Windows).
fn registered(job: &Job) -> bool {
    let mut cmd = std::process::Command::new("reg.exe");
    cmd.args(["query", RUN_KEY, "/v", &job.name]).stdin(std::process::Stdio::null());
    n333_modkit::os::no_window(&mut cmd).output().is_ok_and(|o| o.status.success())
}

pub(super) fn unregister(job: &Job) -> Option<Plan> {
    registered(job).then(|| Plan { files: Vec::new(), steps: vec![run(&["reg.exe", "delete", RUN_KEY, "/v", &job.name, "/f"])], optional: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_homes_are_read_from_the_startup_entries() {
        let job = |name: &str, home: &str| Job {
            name: name.into(),
            exe: r"C:\Users\sun\AppData\Local\Programs\333 Standard\333-nano.exe".into(),
            home: home.into(),
            path: String::new(),
            user_home: PathBuf::new(),
        };
        let entry = |j: &Job| format!("    {}    REG_SZ    {}\r\n", j.name, line(j));
        let (a, b) = (job("333-nano", r"C:\Users\sun\.333-nano"), job("333-nano-0a1b2c3d", r"D:\my 333"));
        let said = format!("\r\n{}\r\n    OneDrive    REG_SZ    \"C:\\o.exe\" /background\r\n{}{}", RUN_KEY, entry(&a), entry(&b));
        let exe = a.exe.display().to_string();
        assert_eq!(homes_in(&said, &exe), [a.home, b.home]);
        assert_eq!(homes_in(&said, r"C:\other\333-nano.exe"), Vec::<PathBuf>::new());
    }
}
