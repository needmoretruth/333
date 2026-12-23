//! Who has the board's port: the module the node runs, which carries the
//! board's connections, or a command (`333-nano esp32 flash`).
//!
//! Two files in the module's folder, each locked by the program that has it, so
//! a program that dies lets go by itself. A command locks `claim` for as long
//! as it works; the module sees that within a quarter of a second, closes the
//! port and lets go of `port`, which the command then takes; the module takes
//! the port back when the command ends. The module is never switched off for
//! it, so what a person sees of the board goes on: what the command does and
//! how far it is stands in `job`, which the module reports.

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a command waits for another one to end.
const OTHER: Duration = Duration::from_secs(3);
/// How long the module has to let go of the port. It looks every quarter of a
/// second and can sit in one write to a board that stopped reading (3 s).
const LET_GO: Duration = Duration::from_secs(10);

fn file(dir: &Path, name: &str) -> std::io::Result<File> {
    std::fs::create_dir_all(dir)?;
    OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(name))
}

/// Locks `name` in `dir`, trying again until `wait` is over.
fn lock(dir: &Path, name: &str, wait: Duration) -> std::io::Result<Option<File>> {
    let (f, until) = (file(dir, name)?, Instant::now() + wait);
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(Some(f)),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() >= until => return Ok(None),
            Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
    }
}

/// The board, held by a command until this is dropped.
pub(crate) struct Claim {
    job: PathBuf,
    what: &'static str,
    _claim: File,
    _port: File,
}

impl Claim {
    /// Takes the board for the command `what`.
    ///
    /// # Errors
    /// When another command has it, or the module does not let go.
    pub(crate) fn take(dir: &Path, what: &'static str) -> Result<Self, String> {
        let e = |e: std::io::Error| format!("{}: {e}", dir.display());
        let claim = lock(dir, "claim", OTHER).map_err(e)?.ok_or("Another command is working on the board. Try again when it is done.")?;
        let job = dir.join("job");
        let _ = std::fs::write(&job, format!("{what} -"));
        let port =
            lock(dir, "port", LET_GO).map_err(e)?.ok_or("The ESP32 module did not let go of the board. Switch the module off and on, then try again.")?;
        Ok(Self { job, what, _claim: claim, _port: port })
    }

    /// Says how far the work is, of 100.
    pub(crate) fn percent(&self, done: usize) {
        // Whole in one write, so the module never reads half of it.
        if let Ok(mut f) = OpenOptions::new().write(true).truncate(true).open(&self.job) {
            let _ = f.write_all(format!("{} {}", self.what, done.min(100)).as_bytes());
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.job);
    }
}

/// What a command does to the board now (`flash 40`, or `setup -`); `None` when
/// no command has it.
pub(crate) fn job(dir: &Path) -> Option<String> {
    match file(dir, "claim").ok()?.try_lock() {
        Ok(()) | Err(std::fs::TryLockError::Error(_)) => None,
        Err(std::fs::TryLockError::WouldBlock) => {
            let said = std::fs::read_to_string(dir.join("job")).unwrap_or_default();
            Some(if said.split(' ').count() == 2 { said } else { "work -".into() })
        }
    }
}

/// The port, held by the module until this is dropped; `None` when a command
/// has it.
pub(crate) fn hold(dir: &Path) -> Option<File> {
    lock(dir, "port", Duration::ZERO).ok().flatten()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_command_takes_the_board_from_the_module_and_gives_it_back() {
        let dir = std::env::temp_dir().join(format!("n333-esp32-claim-{}", std::process::id()));
        assert_eq!(job(&dir), None);
        let held = hold(&dir).unwrap();
        let (d, (tx, rx)) = (dir.clone(), std::sync::mpsc::channel());
        let t = std::thread::spawn(move || {
            let c = Claim::take(&d, "flash").unwrap();
            c.percent(40);
            tx.send(c).unwrap();
        });
        // The module sees the claim while it still has the port, and lets go.
        while job(&dir).is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(rx.try_recv().is_err(), "not before the module lets go");
        drop(held);
        let c = rx.recv().unwrap();
        t.join().unwrap();
        assert_eq!(job(&dir).as_deref(), Some("flash 40"));
        assert!(hold(&dir).is_none());
        drop(c);
        assert_eq!(job(&dir), None);
        assert!(hold(&dir).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
