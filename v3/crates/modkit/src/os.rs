//! What differs between Unix and Windows, in one place, so the rest of the node,
//! its modules and the desktop app have one way of doing each thing.
//!
//! - The local API (`spec/stable.md`, section 8): a Unix socket in the home on
//!   Unix; a named pipe named after the home on Windows, which has no socket
//!   files. Only local clients reach either: the pipe refuses remote clients.
//! - Private files: Unix modes on Unix. On Windows a home lives in the user's
//!   profile folder, whose access list already admits only the user, the system
//!   and administrators, and every file made in it inherits that list.
//! - Programs: `.exe` on Windows; on Unix the executable mode bit.
//! - Background programs on Windows start without a console window of their own.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// The file name of program `stem` here (`333-nano` or `333-nano.exe`).
#[must_use]
pub fn program_name(stem: &str) -> String {
    format!("{stem}{}", std::env::consts::EXE_SUFFIX)
}

/// The user's home folder: `HOME`, or on Windows the profile folder.
#[must_use]
pub fn user_home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// Creates a new file only its owner can read (a secret key, an identity).
///
/// # Errors
/// When the file exists or cannot be made.
pub fn create_private(path: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

/// Shortens the file at `path` to its first `len` bytes, by a handle of its own:
/// Windows lets none that was opened to append shorten its file.
///
/// # Errors
/// When there is no such file or it cannot be written.
pub fn shorten(path: &Path, len: u64) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.set_len(len)
}

/// Makes a folder private to its owner (a node's home).
///
/// # Errors
/// When its mode cannot be set.
pub fn make_private_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Makes a file runnable (an installed module, a new `333-nano`).
///
/// # Errors
/// When its mode cannot be set.
pub fn make_executable(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Starts `cmd` without a console window on Windows (a node, a module, the
/// node's manager run by the desktop app); nothing elsewhere.
pub fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        /// `CREATE_NO_WINDOW`: a console program gets a console with no window.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(cmd, CREATE_NO_WINDOW);
    }
    cmd
}

/// Makes `cmd` a program of its own: no console, none of this program's input or
/// output, and not ended with this program's group.
pub fn apart(cmd: &mut Command) -> &mut Command {
    use std::process::Stdio;
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(cmd, 0);
    no_window(cmd)
}

/// Starts the app with `word` so that it outlives this module and the node, which
/// an update starts again: outside the node's service where systemd runs one.
pub fn outlive(app: &Path, home: &Path, word: &str) {
    if cfg!(target_os = "linux") {
        let mut c = Command::new("systemd-run");
        // What it opens in turn, a window or the node's new start, outlives it too.
        c.args(["--user", "--quiet", "--collect", "--property=KillMode=process", "--"]).arg(app).arg("--home").arg(home).arg(word);
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if c.status().is_ok_and(|s| s.success()) {
            return;
        }
    }
    let mut c = Command::new(app);
    c.arg("--home").arg(home).arg(word);
    if let Ok(mut child) = apart(&mut c).spawn() {
        // Reaped when it ends, however long that takes.
        std::thread::spawn(move || child.wait());
    }
}

/// The program that runs, by the path it was started from. Linux says of a file
/// replaced since, by an update, that it is deleted: what lies there now is meant.
#[must_use]
pub fn this_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.to_str().and_then(|p| p.strip_suffix(" (deleted)")).map(PathBuf::from).unwrap_or(exe))
}

/// The folder a Linux desktop keeps for `key` (`XDG_DOWNLOAD_DIR`), in the
/// words of its `user-dirs.dirs`: its name follows the person's language.
fn named(dirs: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let value = dirs.lines().find_map(|l| l.trim().strip_prefix(key)?.trim().strip_prefix('='))?.trim().trim_matches('"');
    Some(match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    })
}

/// A folder of the user's own: the one the desktop keeps for `key`, else `plain` in
/// their home; `None` where there is none.
#[must_use]
pub fn user_folder(key: &str, plain: &str) -> Option<PathBuf> {
    let home = user_home()?;
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    // A folder the desktop does not keep is written there as the home itself.
    Some(named(&dirs, key, &home).unwrap_or_else(|| home.join(plain))).filter(|p| *p != home && p.is_dir())
}

/// `path` made absolute with its links resolved, written as [`plain`] does.
#[must_use]
pub fn resolved(path: &Path) -> PathBuf {
    plain(std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()))
}

/// `p` as people and `cmd.exe` read it: Windows writes a resolved path as
/// `\\?\C:\...`, and the `\\?\` is dropped from a plain drive path.
#[must_use]
pub fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

/// Where the node of `home` answers its local API: `home/control.sock` on Unix,
/// `\\.\pipe\333-nano-<16 hex of the home's path>` on Windows. Windows paths
/// ignore case and take either slash, so the name is made from one spelling.
#[must_use]
pub fn control_path(home: &Path) -> PathBuf {
    if cfg!(windows) {
        let spelled = resolved(home).to_string_lossy().to_lowercase().replace('/', "\\");
        let h = crate::manifest::sha256(spelled.trim_end_matches('\\').as_bytes());
        PathBuf::from(format!(r"\\.\pipe\333-nano-{}", crate::key::hex(h.get(..8).unwrap_or_default())))
    } else {
        home.join("control.sock")
    }
}

/// One request to the local API at `path`, waiting at most `wait` for the
/// answer: the answer without its version line, or `None` when no node answers.
#[must_use]
pub fn request(path: &Path, what: &str, wait: Duration) -> Option<String> {
    let mut s = connect(path, Some(wait))?;
    s.write_all(format!("{what}\n").as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    out.strip_prefix("api 1").map(|r| r.trim_start_matches('\n').to_string())
}

/// Asks `what` of the local API at `path` and hands `each` the lines of the answer as
/// they come, an empty one first when it answers: until the other side closes, or
/// `each` says no. Whether it answered at all.
pub fn follow(path: &Path, what: &str, mut each: impl FnMut(&str) -> bool) -> bool {
    let Some(mut s) = connect(path, None) else { return false };
    if s.write_all(format!("{what}\n").as_bytes()).is_err() {
        return false;
    }
    let (mut lines, mut line) = (std::io::BufReader::new(s), String::new());
    if !matches!(lines.read_line(&mut line), Ok(n) if n > 0) || line.trim_end() != "api 1" {
        return false;
    }
    let mut more = each("");
    while more {
        line.clear();
        match lines.read_line(&mut line) {
            Ok(n) if n > 0 => more = each(line.trim_end_matches(['\r', '\n'])),
            _ => break,
        }
    }
    true
}

/// Waits until no node listens at `path`, at most `within`; whether none does. A
/// node told to stop answers nothing from then on but still closes its router port
/// and ends its modules: only when its local API is gone is it over.
#[must_use]
pub fn gone(path: &Path, within: Duration) -> bool {
    let until = std::time::Instant::now() + within;
    while connect(path, Some(Duration::from_secs(1))).is_some() {
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

#[cfg(unix)]
fn connect(path: &Path, wait: Option<Duration>) -> Option<std::os::unix::net::UnixStream> {
    let s = std::os::unix::net::UnixStream::connect(path).ok()?;
    s.set_read_timeout(wait).ok()?;
    Some(s)
}

/// A pipe client. A pipe whose instances are all busy says so; the node makes a
/// new one at once, so the client tries again a few times.
#[cfg(windows)]
fn connect(path: &Path, _wait: Option<Duration>) -> Option<File> {
    /// `ERROR_PIPE_BUSY`.
    const BUSY: i32 = 231;
    for _ in 0..20 {
        match OpenOptions::new().read(true).write(true).open(path) {
            Ok(f) => return Some(f),
            Err(e) if e.raw_os_error() == Some(BUSY) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Why [`shorten`] is there: on Windows the handle that appends cannot.
    #[test]
    fn a_file_that_is_appended_to_can_be_shortened_on_every_system() {
        let path = std::env::temp_dir().join(format!("n333-shorten-{}", std::process::id()));
        std::fs::write(&path, b"one two").unwrap();
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        assert_eq!(f.set_len(7).is_err(), cfg!(windows));
        shorten(&path, 4).unwrap();
        f.write_all(b"three").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"one three");
        std::fs::remove_file(&path).unwrap();
        assert!(shorten(&path, 0).is_err());
    }

    #[test]
    fn a_desktop_folder_has_the_name_its_language_gives_it() {
        let d = "# c\nXDG_DOWNLOAD_DIR=\"$HOME/다운로드\"\nXDG_DESKTOP_DIR=\"/data/desk\"\n";
        let home = Path::new("/home/u");
        assert_eq!(named(d, "XDG_DOWNLOAD_DIR", home), Some(PathBuf::from("/home/u/다운로드")));
        assert_eq!(named(d, "XDG_DESKTOP_DIR", home), Some(PathBuf::from("/data/desk")));
        assert_eq!(named(d, "XDG_DOCUMENTS_DIR", home), None);
    }

    #[test]
    fn a_home_has_one_address_and_programs_their_suffix() {
        let a = control_path(Path::new("/home/u/.333-nano"));
        assert_eq!(a, control_path(Path::new("/home/u/.333-nano")));
        assert_ne!(a, control_path(Path::new("/home/u/other")));
        assert!(program_name("333-nano").starts_with("333-nano"));
        assert!(request(Path::new("/nonexistent/control.sock"), "status", Duration::from_secs(1)).is_none());
        assert_eq!(resolved(Path::new("/nonexistent/x")), Path::new("/nonexistent/x"));
        assert_eq!(plain(PathBuf::from(r"\\?\C:\Users\sun\a")), Path::new(r"C:\Users\sun\a"));
        assert_eq!(plain(PathBuf::from(r"\\?\UNC\s\a")), Path::new(r"\\?\UNC\s\a"));
    }

    /// A node that is ending takes connections and answers none of them.
    #[cfg(unix)]
    #[test]
    fn a_node_that_answers_nothing_is_not_gone_yet() {
        let path = std::env::temp_dir().join(format!("333-gone-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert!(gone(&path, Duration::ZERO));
        let ending = std::os::unix::net::UnixListener::bind(&path);
        assert!(ending.is_ok());
        assert!(request(&path, "status", Duration::from_millis(50)).is_none());
        assert!(!gone(&path, Duration::from_millis(250)));
        drop(ending);
        assert!(path.exists() && gone(&path, Duration::ZERO), "a socket nobody listens on is what a killed node leaves");
        let _ = std::fs::remove_file(&path);
    }
}
