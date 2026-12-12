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

/// Whether the entry is there (asks Windows).
fn registered(job: &Job) -> bool {
    let mut cmd = std::process::Command::new("reg.exe");
    cmd.args(["query", RUN_KEY, "/v", &job.name]).stdin(std::process::Stdio::null());
    n333_modkit::os::no_window(&mut cmd).output().is_ok_and(|o| o.status.success())
}

pub(super) fn unregister(job: &Job) -> Option<Plan> {
    registered(job).then(|| Plan { files: Vec::new(), steps: vec![run(&["reg.exe", "delete", RUN_KEY, "/v", &job.name, "/f"])], optional: Vec::new() })
}
