//! Choosing a folder or a file in the system's own window, and dropping one on
//! this one.

use egui::{Id, Ui};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A window that ends this fast most likely never opened: on a busy computer without one
/// the failure alone took longer than 400 ms, and the button seemed to do nothing. Whoever
/// closed a real one this fast sees a field for the path, which is no harm.
const TOO_FAST: Duration = Duration::from_secs(2);

/// What came of the window asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Chosen {
    /// This path.
    Path(String),
    /// Nothing: it was closed.
    Nothing,
    /// The system has no such window.
    NoWindow,
}

type Slot = Arc<Mutex<Option<Chosen>>>;

/// The system's program that shows a folder in its own window.
const SHOWS: &str = if cfg!(windows) {
    "explorer"
} else if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

/// Whether this system can show a folder: Linux may come without `xdg-open`.
pub(super) fn can_show() -> bool {
    static CAN: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        cfg!(any(windows, target_os = "macos")) || std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(SHOWS).is_file()))
    });
    *CAN
}

/// Shows `folder` in the system's own window.
pub(super) fn show(folder: &Path) {
    if let Ok(mut child) = Command::new(SHOWS).arg(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        // Waited for, so what it leaves behind is not kept as a dead process.
        std::thread::spawn(move || child.wait());
    }
}

fn chosen(path: Option<PathBuf>, took: Duration) -> Chosen {
    match path {
        Some(p) => Chosen::Path(p.display().to_string()),
        None if took < TOO_FAST => Chosen::NoWindow,
        None => Chosen::Nothing,
    }
}

/// Opens the system's window for the question `id`, unless it is open: for a
/// folder, or for a file.
pub(super) fn ask(ui: &Ui, id: Id, title: &str, file: bool) {
    if ui.data(|d| d.get_temp::<Slot>(id)).is_some() {
        return;
    }
    let slot = Slot::default();
    ui.data_mut(|d| d.insert_temp(id, Arc::clone(&slot)));
    let dialog = rfd::AsyncFileDialog::new().set_title(title);
    // Made here: macOS opens its windows from the main thread only.
    let folder = (!file).then(|| dialog.clone().pick_folder());
    let file = file.then(|| dialog.pick_file());
    let (ctx, from) = (ui.ctx().clone(), Instant::now());
    std::thread::spawn(move || {
        let got = folder.and_then(pollster::block_on).or_else(|| file.and_then(pollster::block_on));
        let got = chosen(got.map(|h| h.path().to_path_buf()), from.elapsed());
        *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(got);
        ctx.request_repaint();
    });
}

/// The answer to `id`, once.
pub(super) fn answer(ui: &Ui, id: Id) -> Option<Chosen> {
    let slot = ui.data(|d| d.get_temp::<Slot>(id))?;
    let got = slot.lock().unwrap_or_else(PoisonError::into_inner).take()?;
    ui.data_mut(|d| d.remove_temp::<Slot>(id));
    Some(got)
}

/// Whether something can be dropped on the window: the window toolkit does not
/// take a drop on Wayland.
pub(super) fn takes_a_drop() -> bool {
    !cfg!(target_os = "linux") || ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"].iter().all(|v| std::env::var_os(v).is_none_or(|v| v.is_empty()))
}

/// What was dropped on the window in this frame.
pub(super) fn dropped(ui: &Ui) -> Option<String> {
    let p = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()))?;
    (!p.as_os_str().is_empty()).then(|| p.display().to_string())
}

/// Everything dropped on the window in this frame.
pub(super) fn all_dropped(ui: &Ui) -> Vec<String> {
    let all: Vec<_> = ui.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
    all.into_iter().filter(|p| !p.as_os_str().is_empty()).map(|p| p.display().to_string()).collect()
}

/// Whether something is held over the window.
pub(super) fn held_over(ui: &Ui) -> bool {
    ui.input(|i| !i.raw.hovered_files.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_never_opened_is_told_from_one_that_was_closed() {
        assert_eq!(chosen(None, Duration::from_millis(5)), Chosen::NoWindow);
        assert_eq!(chosen(None, Duration::from_secs(2)), Chosen::Nothing);
        assert_eq!(chosen(Some("/a b".into()), Duration::ZERO), Chosen::Path("/a b".into()));
    }
}
