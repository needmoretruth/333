//! Keeping the node's own log and its modules' logs bounded while they run.
//!
//! A node runs for months. Its output goes to `log` in its home (the service
//! manager or `333-nano start` appends it there), each module's error output to
//! `modules/<name>.log`; nothing read them back, and they grew for as long as
//! the node ran. Past a limit, a log's content now moves to `<log>.old`
//! (replacing the older one) and the log starts again empty: at most twice the
//! limit on disk, the newest lines always at hand.
//!
//! Emptying a file another process writes is safe only when that process
//! appends (each write lands at the end as it is then): systemd's `append:`,
//! launchd, a shell's `>>`, `333-nano start` and the modules' logs all do.
//! Windows' `cmd.exe >>`, which a Windows startup entry writes the node's log
//! through, writes on from where it was instead, so there the node's own log is
//! left alone. A writer found not appending (the emptied log begins with zero
//! bytes) leaves its log alone from then on.

use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// The node's log past this many bytes moves to `log.old` (a week of a busy
/// node's lines, and more than any lab run writes).
const NODE_MAX: u64 = 4 << 20;

/// A module's log past this many bytes moves to `<name>.log.old`.
pub(crate) const MODULE_MAX: u64 = 1 << 20;

/// The `.old` file of a log.
pub(crate) fn old_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    path.with_file_name(name)
}

/// Moves the content of the log at `path` to its `.old` file and empties it,
/// when it is longer than `max`. True when it did.
///
/// # Errors
/// When the files cannot be read or written.
pub(crate) fn trim(path: &Path, max: u64) -> io::Result<bool> {
    if fs::metadata(path)?.len() <= max {
        return Ok(false);
    }
    let old = old_of(path);
    let mut tmp = old.clone().into_os_string();
    tmp.push(".new");
    fs::copy(path, &tmp)?;
    fs::rename(&tmp, &old)?;
    // Lines written between the copy and here are lost: a few at most.
    OpenOptions::new().write(true).open(path)?.set_len(0)?;
    Ok(true)
}

/// Whether the log at `path` begins with a zero byte: its writer did not append
/// after it was emptied, and wrote on past a hole.
fn holed(path: &Path) -> bool {
    let mut first = [1u8; 1];
    fs::File::open(path).and_then(|mut f| f.read_exact(&mut first)).is_ok() && first == [0]
}

/// The logs of one running node.
pub(crate) struct Logs {
    /// Each log, its limit, and whether it is still trimmed.
    logs: Vec<(PathBuf, u64, bool)>,
    modules: PathBuf,
}

impl Logs {
    /// The logs of the node at `home`.
    pub(crate) fn of(home: &crate::home::Home) -> Self {
        let node = (home.log(), NODE_MAX, !cfg!(windows));
        Self { logs: vec![node], modules: n333_modkit::Registry::of_home(&home.dir).dir }
    }

    /// Trims every log past its limit (call it now and then: a minute apart is
    /// plenty).
    pub(crate) fn check(&mut self) {
        // Modules installed since the last check.
        for e in fs::read_dir(&self.modules).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "log") && !self.logs.iter().any(|(l, ..)| *l == p) {
                self.logs.push((p, MODULE_MAX, true));
            }
        }
        for (path, max, on) in &mut self.logs {
            if *on && holed(path) {
                *on = false;
            }
            if *on {
                let _ = trim(path, *max);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn an_appending_writer_goes_on_at_the_start_of_the_emptied_log() {
        let d = std::env::temp_dir().join(format!("n333-logs-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let log = d.join("log");
        let mut writer = OpenOptions::new().create(true).append(true).open(&log).unwrap();
        writer.write_all(&[b'x'; 100]).unwrap();
        assert!(!trim(&log, 100).unwrap());
        writer.write_all(b"\n").unwrap();
        assert!(trim(&log, 100).unwrap());
        assert_eq!(fs::read(old_of(&log)).unwrap().len(), 101);
        writer.write_all(b"next\n").unwrap();
        assert_eq!(fs::read(&log).unwrap(), b"next\n");
        assert!(!holed(&log));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_writer_that_does_not_append_is_left_alone() {
        let d = std::env::temp_dir().join(format!("n333-logs-hole-{}", std::process::id()));
        fs::create_dir_all(d.join("modules")).unwrap();
        let home = crate::home::Home::new(d.clone());
        let mut writer = OpenOptions::new().create(true).write(true).truncate(true).open(home.log()).unwrap();
        writer.write_all(&vec![b'x'; usize::try_from(NODE_MAX).unwrap() + 1]).unwrap();
        let mut logs = Logs::of(&home);
        logs.check();
        writer.write_all(b"on\n").unwrap();
        logs.check();
        assert!(logs.logs.first().is_some_and(|(_, _, on)| !on || cfg!(windows)));
        fs::remove_dir_all(&d).unwrap();
    }
}
