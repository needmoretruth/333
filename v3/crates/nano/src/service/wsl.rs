//! WSL2: a Windows task that starts at logon and runs the node inside WSL.
//!
//! WSL keeps its machine running only while a Windows process holds it, so the
//! task's own process is what keeps the node alive: `wsl.exe` runs the node in the
//! foreground of the distribution, inside a console without a window
//! (`conhost.exe --headless`, Windows 10 21H2 and later). The task has no time
//! limit and starts again a minute after the node ends with an error.

use super::{Job, Plan, Step, run};
use std::path::PathBuf;

/// Whether this Linux is WSL.
pub(super) fn detected() -> bool {
    std::path::Path::new("/proc/sys/fs/binfmt_misc/WSLInterop").exists()
        || std::fs::read_to_string("/proc/sys/kernel/osrelease").is_ok_and(|v| v.to_lowercase().contains("microsoft"))
}

/// Where the task's XML is written before Windows reads it.
fn xml_path(job: &Job) -> PathBuf {
    job.home.join(format!("{}.task.xml", job.name))
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// One argument of a Windows command line: quoted when it has a space or a quote.
fn arg(s: &str) -> String {
    if s.contains([' ', '"']) { format!("\"{}\"", s.replace('"', "\\\"")) } else { s.to_string() }
}

/// The shell line the task runs inside WSL: the node, its output added to the
/// home's log (`wsl.exe --exec` has no redirection of its own).
const SCRIPT: &str = r#"exec "$0" --home "$1" run >>"$1/log" 2>&1"#;

/// The task, as Task Scheduler's XML (UTF-16 with a byte order mark, which
/// `schtasks /XML` expects).
pub(super) fn task(job: &Job, distro: &str) -> String {
    let args = format!(
        "--headless wsl.exe -d {} --exec /bin/sh -c {} {} {}",
        arg(distro),
        arg(SCRIPT),
        arg(&job.exe.display().to_string()),
        arg(&job.home.display().to_string())
    );
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
         <Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
         \x20 <RegistrationInfo><Description>333 node in WSL ({})</Description></RegistrationInfo>\r\n\
         \x20 <Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>\r\n\
         \x20 <Principals><Principal id=\"Author\"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>\r\n\
         \x20 <Settings>\r\n\
         \x20   <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
         \x20   <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
         \x20   <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
         \x20   <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\r\n\
         \x20   <RestartOnFailure><Interval>PT1M</Interval><Count>999</Count></RestartOnFailure>\r\n\
         \x20   <StartWhenAvailable>true</StartWhenAvailable>\r\n\
         \x20 </Settings>\r\n\
         \x20 <Actions Context=\"Author\"><Exec><Command>conhost.exe</Command><Arguments>{}</Arguments></Exec></Actions>\r\n\
         </Task>\r\n",
        xml(&job.home.display().to_string()),
        xml(&args),
    )
}

/// The text as UTF-16LE with a byte order mark.
pub(super) fn utf16(text: &str) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

/// The Windows path of a file in WSL (`\\wsl.localhost\<distro>\...`), from
/// `wslpath`, which every WSL distribution has.
fn windows_path(p: &std::path::Path) -> Result<String, String> {
    let out = std::process::Command::new("wslpath").arg("-w").arg(p).output().map_err(|e| format!("wslpath: {e}"))?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && !s.is_empty() { Ok(s) } else { Err(format!("wslpath -w {}: failed", p.display())) }
}

pub(super) fn register(job: &Job) -> Result<Plan, String> {
    let distro = std::env::var("WSL_DISTRO_NAME").map_err(|_| "WSL_DISTRO_NAME is not set; run this inside a WSL terminal".to_string())?;
    let path = xml_path(job);
    // The file must exist before wslpath can name it; it is written again by the plan.
    std::fs::write(&path, b"").map_err(|e| e.to_string())?;
    let win = windows_path(&path)?;
    Ok(Plan {
        files: vec![(path.clone(), utf16(&task(job, &distro)))],
        steps: vec![
            run(&["schtasks.exe", "/Create", "/TN", &job.name, "/XML", &win, "/F"]),
            Step::Remove(path),
            run(&["schtasks.exe", "/Run", "/TN", &job.name]),
        ],
        optional: Vec::new(),
    })
}

/// Whether the task is registered (asks Windows).
fn registered(job: &Job) -> bool {
    std::process::Command::new("schtasks.exe").args(["/Query", "/TN", &job.name]).output().is_ok_and(|o| o.status.success())
}

pub(super) fn unregister(job: &Job) -> Option<Plan> {
    registered(job).then(|| Plan {
        files: Vec::new(),
        steps: vec![run(&["schtasks.exe", "/End", "/TN", &job.name]), run(&["schtasks.exe", "/Delete", "/TN", &job.name, "/F"])],
        optional: vec![0],
    })
}

pub(super) fn restart(job: &Job) -> Option<Plan> {
    registered(job).then(|| Plan {
        files: Vec::new(),
        steps: vec![run(&["schtasks.exe", "/End", "/TN", &job.name]), run(&["schtasks.exe", "/Run", "/TN", &job.name])],
        optional: vec![0],
    })
}
