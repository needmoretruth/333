//! The window's own choices, in `<home>/standard`: language, theme, expert mode.
//! They live beside the node's settings so one folder is one node and its
//! window; the node reads none of them.

use crate::catalog::Lang;
use crate::ui::theme::Theme;
use std::path::{Path, PathBuf};

/// What the user chose in the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefs {
    /// The language.
    pub lang: Lang,
    /// The theme.
    pub theme: Theme,
    /// Whether expert mode is on.
    pub expert: bool,
    /// Whether the first screen shows this node's own prayers, not everyone's.
    pub mine: bool,
    /// Whether another look is worn, and the folder it is in.
    pub look: Option<(bool, PathBuf)>,
    /// The look of a plugin that one was kept over.
    pub over: Option<PathBuf>,
}

impl Prefs {
    /// The file of the home at `home`.
    #[must_use]
    pub fn path(home: &Path) -> PathBuf {
        home.join("standard")
    }

    /// Reads the file; the desktop's language, its theme and expert mode off
    /// for what it does not say.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        let mut p = Self { lang: Lang::of_desktop(), theme: Theme::System, expert: false, mine: false, look: None, over: None };
        for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
            match line.split_once(' ') {
                Some(("lang", v)) => p.lang = Lang::of_code(v.trim()).unwrap_or(p.lang),
                Some(("theme", v)) => p.theme = Theme::of_word(v.trim()).unwrap_or(p.theme),
                Some(("expert", v)) => p.expert = v.trim() == "1",
                Some(("look", v)) => p.look = v.split_once(' ').filter(|(_, dir)| !dir.is_empty()).map(|(on, dir)| (on == "on", PathBuf::from(dir))),
                Some(("over", v)) => p.over = Some(v).filter(|v| !v.is_empty()).map(PathBuf::from),
                Some(("prayers", v)) => p.mine = v.trim() == "mine",
                _ => {}
            }
        }
        p
    }

    /// Writes the file.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let theme = match self.theme {
            Theme::System => "system",
            Theme::Dark => "dark",
            Theme::Light => "light",
        };
        // The window can be set before the first node exists, when the home is not there yet.
        if let Some(home) = path.parent().filter(|h| !h.as_os_str().is_empty() && !h.exists()) {
            std::fs::create_dir_all(home)?;
            n333_modkit::os::make_private_dir(home)?;
        }
        // A line holds a folder whose name is text without a line break.
        let look = self.look.as_ref().and_then(|(on, dir)| Some((on, dir.to_str().filter(|d| !d.contains(['\n', '\r']))?)));
        let look = look.map_or_else(String::new, |(on, dir)| format!("look {} {dir}\n", if *on { "on" } else { "off" }));
        let over = self.over.as_ref().and_then(|dir| dir.to_str()).filter(|d| !d.contains(['\n', '\r']));
        let over = over.map_or_else(String::new, |dir| format!("over {dir}\n"));
        std::fs::write(
            path,
            format!(
                "lang {}\ntheme {theme}\nexpert {}\nprayers {}\n{look}{over}",
                self.lang.code(),
                u8::from(self.expert),
                if self.mine { "mine" } else { "all" }
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_a_restart() {
        // No home yet, as on the first run.
        let dir = std::env::temp_dir().join(format!("n333-standard-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = Prefs::path(&dir);
        let p = Prefs {
            lang: Lang::Ko,
            theme: Theme::Light,
            expert: true,
            mine: true,
            look: Some((true, PathBuf::from("/a folder/look"))),
            over: Some("/plugins/a/look".into()),
        };
        assert!(p.save(&path).is_ok());
        assert_eq!(Prefs::load(&path), p);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
