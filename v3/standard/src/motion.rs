//! Whether this desktop asks programs to move less. Read once, off the
//! window's thread: every system keeps it somewhere a program can ask.

use n333_modkit::os;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

static LESS: OnceLock<bool> = OnceLock::new();

/// Asks the desktop, on a thread of its own.
pub fn ask() {
    std::thread::spawn(|| LESS.set(less_here()));
}

/// Whether to stand still. Until the desktop answered, yes only on a failure to ask.
#[must_use]
pub fn less() -> bool {
    LESS.get().copied().unwrap_or(false)
}

fn said(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    let out = os::no_window(&mut cmd).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn less_here() -> bool {
    if cfg!(windows) {
        // "Animation effects": the second bit of the fifth byte of this mask.
        said("reg", &["query", r"HKCU\Control Panel\Desktop", "/v", "UserPreferencesMask"]).as_deref().and_then(mask_moves).is_some_and(|moves| !moves)
    } else if cfg!(target_os = "macos") {
        said("defaults", &["read", "com.apple.universalaccess", "reduceMotion"]).as_deref() == Some("1")
    } else {
        said("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"]).as_deref() == Some("false") || kde_still()
    }
}

/// Whether the mask `reg` printed has the animations of windows' contents on.
fn mask_moves(text: &str) -> Option<bool> {
    let hex = text.split_whitespace().last()?;
    let fifth = u8::from_str_radix(hex.get(8..10)?, 16).ok()?;
    Some(fifth & 2 != 0)
}

/// KDE's animation speed set to none.
fn kde_still() -> bool {
    let Some(home) = os::user_home() else { return false };
    let text = std::fs::read_to_string(home.join(".config/kdeglobals")).unwrap_or_default();
    text.lines().any(|l| l.trim().strip_prefix("AnimationDurationFactor=").is_some_and(|v| v.trim().parse::<f32>() == Ok(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mask_of_windows_tells_whether_it_moves() {
        let line = |hex: &str| format!("\r\nHKEY_CURRENT_USER\\Control Panel\\Desktop\r\n    UserPreferencesMask    REG_BINARY    {hex}\r\n");
        assert_eq!(mask_moves(&line("9E1E078012000000")), Some(true));
        assert_eq!(mask_moves(&line("9012038010000000")), Some(false));
        assert_eq!(mask_moves(""), None);
    }
}
