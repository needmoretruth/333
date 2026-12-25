//! Linux: a systemd user unit and linger.

use super::{Job, Plan, Step, run};
use std::path::PathBuf;

/// The unit file's path: the user's units, or the machine's for root.
pub(super) fn unit_path(job: &Job, system: bool) -> PathBuf {
    let dir = if system { PathBuf::from("/etc/systemd/system") } else { job.user_home.join(".config/systemd/user") };
    dir.join(format!("{}.service", job.name))
}

/// One word of a unit command line: quoted, with systemd's specifiers escaped.
fn word(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%"))
}

/// The unit.
pub(super) fn unit(job: &Job, system: bool) -> String {
    let (exe, home) = (job.exe.display().to_string(), job.home.display().to_string());
    let log = job.home.join("log").display().to_string().replace('%', "%%");
    format!(
        "# Written by `333-nano start`; `333-nano stop` removes it.\n\
         [Unit]\n\
         Description=333 node ({home})\n\
         After=network-online.target\n\
         Wants=network-online.target\n\
         \n\
         [Service]\n\
         ExecStart={} --home {} run\n\
         Environment={}\n\
         StandardOutput=append:{log}\n\
         StandardError=append:{log}\n\
         Restart=on-failure\n\
         RestartSec=10\n\
         \n\
         [Install]\n\
         WantedBy={}\n",
        word(&exe),
        word(&home),
        word(&format!("PATH={}", job.path)),
        if system { "multi-user.target" } else { "default.target" },
    )
}

fn systemctl(system: bool, args: &[&str]) -> Step {
    let scope: &[&str] = if system { &["systemctl"] } else { &["systemctl", "--user"] };
    Step::Run(scope.iter().chain(args).map(|s| (*s).to_string()).collect())
}

pub(super) fn register(job: &Job, system: bool) -> Plan {
    let unit_name = format!("{}.service", job.name);
    // Not `enable --now`: to systemd a node that was told to stop runs until its
    // process ends, so starting it then does nothing and it stays off.
    let mut steps = vec![systemctl(system, &["daemon-reload"]), systemctl(system, &["enable", &unit_name]), systemctl(system, &["restart", &unit_name])];
    if !system {
        steps.push(run(&["loginctl", "enable-linger"]));
    }
    Plan { files: vec![(unit_path(job, system), unit(job, system).into_bytes())], steps, optional: if system { Vec::new() } else { vec![3] } }
}

pub(super) fn unregister(job: &Job, system: bool) -> Option<Plan> {
    let path = unit_path(job, system);
    if !path.exists() {
        return None;
    }
    let unit_name = format!("{}.service", job.name);
    // The link `enable` made: systemd takes it away itself, but where the user's
    // systemd cannot be reached (`su`, a container without a login) nobody else
    // does, and the node would come back at the next login.
    let wanted = path.with_file_name(if system { "multi-user.target.wants" } else { "default.target.wants" }).join(&unit_name);
    Some(Plan {
        files: Vec::new(),
        steps: vec![systemctl(system, &["disable", "--now", &unit_name]), Step::Remove(path), Step::Remove(wanted), systemctl(system, &["daemon-reload"])],
        optional: vec![0, 3],
    })
}

pub(super) fn restart(job: &Job, system: bool) -> Option<Plan> {
    let step = systemctl(system, &["restart", &format!("{}.service", job.name)]);
    unit_path(job, system).exists().then(|| Plan { files: Vec::new(), steps: vec![step], optional: Vec::new() })
}
