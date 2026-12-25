//! Linux: a systemd user unit and linger.

use super::{Job, Plan, Step, run};
use std::path::{Path, PathBuf};

/// The unit file's path: the user's units, or the machine's for root.
pub(super) fn unit_path(job: &Job, system: bool) -> PathBuf {
    let dir = if system { PathBuf::from("/etc/systemd/system") } else { job.user_home.join(".config/systemd/user") };
    dir.join(format!("{}.service", job.name))
}

/// One word of a unit command line: quoted, with systemd's specifiers escaped.
fn word(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%"))
}

/// The first two words of a unit command line that [`word`] wrote, but for what is
/// between them: the program and its home.
fn program_and_home(line: &str) -> Option<(PathBuf, PathBuf)> {
    let quoted = |s: &str| {
        let (mut out, mut it) = (String::new(), s.strip_prefix('"')?.char_indices());
        while let Some((i, c)) = it.next() {
            match c {
                '\\' => out.push(it.next()?.1),
                '"' => return Some((out.replace("%%", "%"), i + 2)),
                c => out.push(c),
            }
        }
        None
    };
    let line = line.strip_prefix("ExecStart=")?;
    let (exe, end) = quoted(line)?;
    let (home, _) = quoted(line.get(end..)?.strip_prefix(" --home ")?)?;
    Some((exe.into(), home.into()))
}

/// The units that run nodes of `exe`: each one's name and its home.
pub(super) fn run_by(user_home: &Path, exe: &Path, system: bool) -> Vec<(String, PathBuf)> {
    let any = Job { name: String::new(), exe: exe.into(), home: PathBuf::new(), path: String::new(), user_home: user_home.into() };
    let dir = unit_path(&any, system).parent().map(Path::to_path_buf).unwrap_or_default();
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.strip_suffix(".service").filter(|n| n.starts_with("333-nano"))?.to_string();
            let text = std::fs::read_to_string(e.path()).ok()?;
            let (program, home) = text.lines().find_map(program_and_home)?;
            (n333_modkit::os::resolved(&program) == n333_modkit::os::resolved(exe)).then_some((name, home))
        })
        .collect();
    all.sort();
    all
}

/// The unit.
///
/// It runs only while its program is there: one the system took away with its package
/// is not tried again every ten seconds for good.
pub(super) fn unit(job: &Job, system: bool) -> String {
    let (exe, home) = (job.exe.display().to_string(), job.home.display().to_string());
    let log = job.home.join("log").display().to_string().replace('%', "%%");
    format!(
        "# Written by `333-nano start`; `333-nano stop` removes it.\n\
         [Unit]\n\
         Description=333 node ({home})\n\
         After=network-online.target\n\
         Wants=network-online.target\n\
         ConditionPathExists={}\n\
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
        exe.replace('%', "%%"),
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
    let steps = vec![systemctl(system, &["daemon-reload"]), systemctl(system, &["restart", &format!("{}.service", job.name)])];
    let path = unit_path(job, system);
    // Written again: what this release says in it is not what an earlier one did.
    path.exists().then(|| Plan { files: vec![(path, unit(job, system).into_bytes())], steps, optional: vec![0] })
}

/// The plan that writes a registered unit of an earlier release as this one does,
/// while its node runs: the package may have been replaced by the system, with nobody
/// to register the node again.
pub(super) fn freshen(job: &Job, system: bool) -> Option<Plan> {
    let (path, new) = (unit_path(job, system), unit(job, system));
    let old = std::fs::read_to_string(&path).ok()?;
    let ours = old.starts_with("# Written by `333-nano start`") && old.lines().find_map(program_and_home) == new.lines().find_map(program_and_home);
    (ours && old != new).then(|| Plan { files: vec![(path, new.into_bytes())], steps: vec![systemctl(system, &["daemon-reload"])], optional: vec![0] })
}
