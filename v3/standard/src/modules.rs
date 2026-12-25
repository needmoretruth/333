//! The modules Standard carries and has words for, with the defaults of the
//! design (section 6.6): the update notifier on, everything that changes what
//! the node shows of its user or what it costs (Tor, archive, meeting point, the
//! ESP32 board) off until switched on. Standard carries every official module,
//! so a user rarely needs to add one (D-117).

/// A module the window knows by name.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    /// The module's name (`archive` for `333-mod-archive`); also its catalogue key
    /// `mod.<name>` and `mod.<name>.about`.
    pub name: &'static str,
    /// On when first seen.
    pub default_on: bool,
    /// Listed only in expert mode, or while it is on: the Tor module that needs a
    /// `tor` program installed (the built-in one, arti, is a choice of the Connection
    /// card), and the meeting point, which is for who runs a server.
    pub expert: bool,
    /// A setting the module cannot run without, given when it is first seen:
    /// the archive keeps half records unless the user picks full.
    pub first_setting: Option<(&'static str, &'static str)>,
}

const fn known(name: &'static str, default_on: bool, expert: bool) -> Known {
    Known { name, default_on, expert, first_setting: None }
}

/// The archive's modes, each with its catalogue key: `half` keeps a summary of
/// each 333-epoch window, `full` every bit (D-115, D-118).
pub const ARCHIVE_MODES: [(&str, &str); 2] = [("half", "mod.archive.half"), ("full", "mod.archive.full")];

/// The modules the window has words for, in the order shown. Only those the
/// node carries are listed: a module that is not there is not promised.
pub const KNOWN: [Known; 9] = [
    known("update", true, false),
    known("arti", false, false),
    Known { first_setting: Some(("mode", "half")), ..known("archive", false, false) },
    known("meet", false, true),
    known("esp32", false, false),
    known("share", false, false),
    known("mail", false, false),
    known("offline", false, false),
    known("tor", false, true),
];

/// What the window knows of module `name`; a module it has no words for is
/// listed under its own name.
#[must_use]
pub fn of(name: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.name == name)
}

/// The default of module `name`: on only for those the design turns on.
#[must_use]
pub fn default_on(name: &str) -> bool {
    KNOWN.iter().any(|k| k.name == name && k.default_on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Lang, tr};

    #[test]
    fn every_known_module_has_its_words() {
        for k in KNOWN {
            for lang in Lang::ALL {
                for key in [format!("mod.{}", k.name), format!("mod.{}.about", k.name)] {
                    assert_ne!(tr(lang, &key), key, "{key} missing");
                }
                for (_, key) in ARCHIVE_MODES {
                    assert_ne!(tr(lang, key), key, "{key} missing");
                }
            }
        }
    }

    #[test]
    fn only_the_update_notifier_starts_on() {
        assert!(default_on("update"));
        assert!(
            !default_on("archive")
                && !default_on("meet")
                && !default_on("tor")
                && !default_on("esp32")
                && !default_on("share")
                && !default_on("mail")
                && !default_on("offline")
                && !default_on("unknown")
        );
        assert_eq!(of("archive").and_then(|k| k.first_setting), Some(("mode", "half")));
    }
}
