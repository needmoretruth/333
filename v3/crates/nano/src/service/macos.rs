//! macOS: a launchd agent of the user.

use super::{Job, Plan, Step, run};
use std::path::{Path, PathBuf};

/// The agent's label: `dev.the333.nano`, plus the home's digits for another home.
fn label(job: &Job) -> String {
    match job.name.strip_prefix("333-nano-") {
        Some(h) => format!("dev.the333.nano.{h}"),
        None => "dev.the333.nano".into(),
    }
}

pub(super) fn plist_path(job: &Job) -> PathBuf {
    job.user_home.join("Library/LaunchAgents").join(format!("{}.plist", label(job)))
}

/// Text for an XML element.
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The homes of the nodes of `exe` that the user's agents run.
pub(super) fn run_by(user_home: &Path, exe: &Path) -> Vec<PathBuf> {
    let plain = |s: &str| s.replace("&quot;", "\"").replace("&gt;", ">").replace("&lt;", "<").replace("&amp;", "&");
    let mut all: Vec<PathBuf> = std::fs::read_dir(user_home.join("Library/LaunchAgents"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("dev.the333.nano"))
        .filter_map(|e| {
            let text = std::fs::read_to_string(e.path()).ok()?;
            let words = text.split_once("<array>")?.1.split_once("</array>")?.0;
            let words: Vec<String> = words.split("<string>").skip(1).filter_map(|w| Some(plain(w.split_once("</string>")?.0))).collect();
            match words.as_slice() {
                [program, _, home, ..] if n333_modkit::os::resolved(Path::new(program)) == n333_modkit::os::resolved(exe) => Some(PathBuf::from(home)),
                _ => None,
            }
        })
        .collect();
    all.sort();
    all
}

/// The agent: runs at login and again whenever it ends with an error.
pub(super) fn plist(job: &Job) -> String {
    let (exe, home, log) = (xml(&job.exe.display().to_string()), xml(&job.home.display().to_string()), xml(&job.home.join("log").display().to_string()));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \t<key>Label</key><string>{}</string>\n\
         \t<key>ProgramArguments</key>\n\t<array><string>{exe}</string><string>--home</string><string>{home}</string><string>run</string></array>\n\
         \t<key>EnvironmentVariables</key>\n\t<dict><key>PATH</key><string>{}</string></dict>\n\
         \t<key>RunAtLoad</key><true/>\n\
         \t<key>KeepAlive</key>\n\t<dict><key>SuccessfulExit</key><false/></dict>\n\
         \t<key>ThrottleInterval</key><integer>10</integer>\n\
         \t<key>ProcessType</key><string>Background</string>\n\
         \t<key>StandardOutPath</key><string>{log}</string>\n\
         \t<key>StandardErrorPath</key><string>{log}</string>\n\
         </dict>\n</plist>\n",
        xml(&label(job)),
        xml(&job.path),
    )
}

/// `gui/<uid>`: the user's login session. The uid is the owner of the user's home,
/// read from the file system rather than a system call.
#[cfg(unix)]
fn domain(job: &Job) -> Result<String, String> {
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata(&job.user_home).map_err(|e| e.to_string())?.uid();
    Ok(format!("gui/{uid}"))
}

/// Never reached off Unix: [`super::kind`] says launchd on macOS only.
#[cfg(not(unix))]
fn domain(_: &Job) -> Result<String, String> {
    Err("launchd is macOS only".into())
}

pub(super) fn register(job: &Job) -> Result<Plan, String> {
    let (path, d) = (plist_path(job), domain(job)?);
    let target = format!("{d}/{}", label(job));
    Ok(Plan {
        files: vec![(path.clone(), plist(job).into_bytes())],
        // A stale registration of the same label would make bootstrap fail.
        steps: vec![run(&["launchctl", "bootout", &target]), run(&["launchctl", "bootstrap", &d, &path.display().to_string()])],
        optional: vec![0],
    })
}

pub(super) fn unregister(job: &Job) -> Result<Option<Plan>, String> {
    let path = plist_path(job);
    if !path.exists() {
        return Ok(None);
    }
    let target = format!("{}/{}", domain(job)?, label(job));
    Ok(Some(Plan { files: Vec::new(), steps: vec![run(&["launchctl", "bootout", &target]), Step::Remove(path)], optional: vec![0] }))
}

pub(super) fn restart(job: &Job) -> Result<Option<Plan>, String> {
    if !plist_path(job).exists() {
        return Ok(None);
    }
    let target = format!("{}/{}", domain(job)?, label(job));
    Ok(Some(Plan { files: Vec::new(), steps: vec![run(&["launchctl", "kickstart", "-k", &target])], optional: Vec::new() }))
}
