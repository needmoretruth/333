//! Nano commands that take a while (writing a board's firmware, adding a module
//! from a source), each on a thread of its own so the window and its status go
//! on meanwhile. One job of a kind at a time; the last result of each kind
//! stays in the snapshot until the next.

use crate::link::Snapshot;
use n333_modkit::os;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

/// One step of a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// `333-nano --home HOME <words>`.
    Nano(Vec<String>),
}

/// A job the window asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// What it is, for the window (`esp32.flash`, `install`).
    pub kind: String,
    /// Done in order until one fails.
    pub steps: Vec<Step>,
    /// Done afterwards whatever happened (switching a module back on).
    pub after: Vec<Step>,
    /// Given to the nano's environment (a Wi-Fi name and password), never shown.
    pub env: Vec<(String, String)>,
    /// Typed into each nano step's standard input (a backup), never shown.
    pub input: Option<Secret>,
    /// Keeps each nano step's standard input open while it runs, closed only as
    /// the window ends: a name search then stops (`entry::SEARCH`).
    pub held: bool,
}

/// Text the user typed that must not be shown or logged: its `Debug` shows
/// only its length.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Secret({} characters)", self.0.chars().count())
    }
}

/// A job as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// The job's kind.
    pub kind: String,
    /// Still running.
    pub running: bool,
    /// Whether every step succeeded (once it ended).
    pub ok: bool,
    /// What the nano said last: its output, or why it failed.
    pub said: String,
    /// Which run of its kind this is, from 1.
    pub run: u64,
}

/// Runs `333-nano --home HOME <words>` without a console window, with `env`
/// and, given one, `input` typed into it (a line, through a pipe closed after).
/// With `held` its input stays open until it ends, or until the window does.
///
/// Its words come back through the files `stem.out` and `stem.err` in the home,
/// not pipes: on Windows the node that `start` leaves running inherits the
/// nano's pipe handles, so a pipe would stay open, and the window wait, until
/// that node ends. What `enter`, `join` and `backup` print holds the backup, so
/// it comes through a pipe and is never in a file of the home; none of the three
/// leaves a node running.
///
/// # Errors
/// When the nano cannot be run or its files cannot be read.
pub fn nano(nano: &Path, home: &Path, words: &[&str], env: &[(String, String)], input: Option<&str>, held: bool, stem: &str) -> std::io::Result<Output> {
    // On the first run the home does not exist yet: the files below go into it, so it
    // is made first, private as the nano makes it. (0.11.0 and 0.11.1 failed here, so
    // the window's first button never reached `enter`.)
    std::fs::create_dir_all(home)?;
    os::make_private_dir(home)?;
    let (out, err) = (home.join(format!("{stem}.out")), home.join(format!("{stem}.err")));
    let mut cmd = Command::new(nano);
    cmd.arg("--home").arg(home).args(words).envs(env.iter().map(|(k, v)| (k, v)));
    cmd.stdin(if input.is_some() || held { Stdio::piped() } else { Stdio::null() });
    let secret = says_the_backup(words);
    cmd.stdout(if secret { Stdio::piped() } else { std::fs::File::create(&out)?.into() }).stderr(std::fs::File::create(&err)?);
    let mut child = os::no_window(&mut cmd).spawn()?;
    let mut pipe = child.stdin.take();
    if let (Some(text), Some(p)) = (input, pipe.as_mut()) {
        use std::io::Write;
        // The nano reads one line.
        p.write_all(format!("{text}\n").as_bytes())?;
    }
    if !held {
        drop(pipe.take());
    }
    let mut said = Vec::new();
    if let Some(mut p) = child.stdout.take() {
        std::io::Read::read_to_end(&mut p, &mut said)?;
    }
    let status = child.wait()?;
    drop(pipe);
    let done = Output { status, stdout: if secret { said } else { std::fs::read(&out)? }, stderr: std::fs::read(&err)? };
    // On Windows a node that `start` left running still holds the files open;
    // they go with the next run.
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&err);
    Ok(done)
}

/// Whether what the nano prints for `words` can hold the backup.
fn says_the_backup(words: &[&str]) -> bool {
    words.iter().any(|w| matches!(*w, "enter" | "join" | "begin" | "backup"))
}

/// The name of the files in the home a job of `kind` writes its words to while
/// it runs.
#[must_use]
pub fn stem(kind: &str) -> String {
    format!("standard-job-{}", kind.replace('.', "-"))
}

/// What a nano run said: its output when it succeeded, else its errors.
fn said(nano_path: &Path, done: std::io::Result<Output>) -> Result<String, String> {
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    match done {
        Ok(o) if o.status.success() => Ok(text(&o.stdout)),
        Ok(o) => Err(Some(text(&o.stderr)).filter(|e| !e.is_empty()).unwrap_or_else(|| text(&o.stdout))),
        Err(e) => Err(format!("{}: {e}", nano_path.display())),
    }
}

/// Starts `job` unless one of its kind runs. Its result goes into the snapshot.
pub fn start(nano_path: PathBuf, home: PathBuf, job: Job, shared: &Arc<Mutex<Snapshot>>) {
    let put = |shared: &Arc<Mutex<Snapshot>>, d: Done| {
        let mut s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let before = s.jobs.iter().find(|j| j.kind == d.kind).map_or(0, |j| j.run);
        let d = Done { run: before + u64::from(d.running), ..d };
        s.jobs.retain(|j| j.kind != d.kind);
        s.jobs.push(d);
    };
    {
        let s = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if s.jobs.iter().any(|j| j.kind == job.kind && j.running) {
            return;
        }
    }
    put(shared, Done { kind: job.kind.clone(), running: true, ..Done::default() });
    let shared = Arc::clone(shared);
    std::thread::spawn(move || {
        let stem = stem(&job.kind);
        let run = |step: &Step| {
            let Step::Nano(words) = step;
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            said(&nano_path, nano(&nano_path, &home, &words, &job.env, job.input.as_ref().map(|s| s.0.as_str()), job.held, &stem))
        };
        let mut result = Ok(String::new());
        for step in &job.steps {
            result = run(step);
            if result.is_err() {
                break;
            }
        }
        for step in &job.after {
            let _ = run(step);
        }
        let (ok, said) = match result {
            Ok(s) => (true, s),
            Err(s) => (false, s),
        };
        put(&shared, Done { kind: job.kind, running: false, ok, said, ..Done::default() });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first run, as a new user meets it: no home yet. The job makes the home
    /// and the nano runs in it.
    #[cfg(unix)]
    #[test]
    #[allow(clippy::unwrap_used)]
    fn the_first_run_makes_the_home_the_nano_runs_in() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("n333-standard-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("333-nano");
        std::fs::write(&fake, "#!/bin/sh\nls \"$2\"\necho \"entered $3\"\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let home = dir.join("home");
        let out = nano(&fake, &home, &["enter"], &[], None, false, "standard-job-enter").unwrap();
        assert!(out.status.success());
        // While it runs, no file waits for what it prints: that holds the backup.
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "standard-job-enter.err\nentered enter");
        assert_eq!(std::fs::metadata(&home).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_run_says_its_errors_else_its_output() {
        let p = Path::new("333-nano");
        assert_eq!(said(p, Err(std::io::Error::other("gone"))), Err("333-nano: gone".into()));
    }
}
