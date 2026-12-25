//! One window for each home. An app started again while its window is open hands that
//! window what it was asked for (a page, a plugin) and ends, and the window comes to
//! the front. Windows that open on purpose beside the old one, after an update or a
//! reset, are marked with [`NEXT`].

use crate::link::Order;
use n333_modkit::update::window_open;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Set for a window that takes the place of one that is still open.
const NEXT: &str = "N333_WINDOW_NEXT";

/// What the second app leaves in the home for the window that is open.
const ASKED: &str = "standard-front";

/// How long the open window has to take it. One that hangs, or that is of a version
/// that knows nothing of this, does not, and a window opens as before.
const TAKES: Duration = Duration::from_secs(5);

/// How often the window looks for it.
const LOOKS: Duration = Duration::from_millis(250);

/// The home's window file, held from before the window opens until the link has it.
static HELD: Mutex<Option<File>> = Mutex::new(None);

/// What an app was started for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asks {
    /// A page of the window.
    pub page: Option<String>,
    /// A page of the manual.
    pub manual: Option<String>,
    /// A plugin's file.
    pub plugin: Option<PathBuf>,
}

impl Asks {
    fn text(&self) -> String {
        // The other app may have been started in another folder.
        let file = self.plugin.as_ref().map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()).display().to_string());
        let lines = [("page", self.page.clone()), ("manual", self.manual.clone()), ("plugin", file)];
        lines.into_iter().filter_map(|(key, v)| Some(format!("{key} {}\n", v?))).collect()
    }

    fn read(text: &str) -> Self {
        let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).map(str::to_string);
        Self { page: get("page"), manual: get("manual"), plugin: get("plugin").map(PathBuf::from) }
    }

    /// Opens what was asked for in the window of `ctx`.
    pub fn open(self, ctx: &egui::Context, orders: &Sender<Order>) {
        if let Some(page) = self.manual {
            crate::screen::manual::open_at(ctx, &page);
        }
        if let Some(page) = self.page {
            crate::screen::pages::open_at(ctx, &page);
        }
        if let Some(file) = self.plugin {
            crate::screen::pages::open_at(ctx, "plugins");
            let _ = orders.send(Order::Plugin(crate::plugins::Ask::Look(file)));
        }
    }
}

/// Marks `window` as one that opens beside the one it follows.
pub fn next(window: &mut Command) -> &mut Command {
    window.env(NEXT, "1")
}

/// Whether the window that is open on `home` took what this app was asked for: then
/// there is nothing left for this one to do. Else the home's window file is this one's.
#[must_use]
pub fn handed(home: &Path, asks: &Asks) -> bool {
    // Made before its name is, so that a second app finds the first one in it.
    if std::fs::create_dir_all(home).is_ok() {
        let _ = n333_modkit::os::make_private_dir(home);
    }
    let took = std::env::var_os(NEXT).is_none() && give(home, asks, TAKES);
    if !took {
        *HELD.lock().unwrap_or_else(PoisonError::into_inner) = crate::update::hold_window(home);
    }
    took
}

fn give(home: &Path, asks: &Asks, takes: Duration) -> bool {
    let at = home.join(ASKED);
    if !window_open(home) || n333_modkit::kept::save(&at, &asks.text()).is_err() {
        return false;
    }
    let until = Instant::now() + takes;
    while Instant::now() < until {
        if !at.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // Taken at the last moment, it is gone.
    std::fs::remove_file(&at).is_err()
}

/// Whether this program has the home's window file already.
pub(crate) fn ours() -> bool {
    HELD.lock().unwrap_or_else(PoisonError::into_inner).is_some()
}

/// The window file, for the link, which holds it from here on.
pub(crate) fn held() -> Option<File> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// What a second app left in `home`, taken away.
fn taken(home: &Path) -> Option<Asks> {
    let at = home.join(ASKED);
    let text = std::fs::read_to_string(&at).ok()?;
    std::fs::remove_file(&at).ok().map(|()| Asks::read(&text))
}

/// Looks for what a second app leaves in `home`, and brings the window of `ctx` to the front.
pub fn answer(ctx: egui::Context, home: PathBuf, orders: Sender<Order>) {
    let _ = std::fs::remove_file(home.join(ASKED));
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(LOOKS);
            let Some(asks) = taken(&home) else { continue };
            asks.open(&ctx, &orders);
            for command in [
                egui::ViewportCommand::Minimized(false),
                egui::ViewportCommand::Focus,
                // Where a program may not take the front by itself (Wayland), the desktop says it asks.
                egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational),
            ] {
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, command);
            }
            ctx.request_repaint();
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_second_app_is_taken_in_by_the_window_that_is_open() {
        let home = std::env::temp_dir().join(format!("n333-second-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let asks = Asks { page: Some("updates".into()), manual: None, plugin: Some(home.join("a b.333p")) };
        let short = Duration::from_millis(200);
        assert!(!give(&home, &asks, short), "no window is open");
        let held = crate::update::hold_window(&home).unwrap();
        assert!(!give(&home, &asks, short) && !home.join(ASKED).exists(), "a window that hangs takes nothing");
        let first = home.clone();
        let window = std::thread::spawn(move || {
            loop {
                if let Some(a) = taken(&first) {
                    return a;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        assert!(give(&home, &asks, Duration::from_secs(5)));
        assert_eq!(window.join().unwrap(), asks);
        drop(held);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
