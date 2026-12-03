//! The modules Standard has words for, with the defaults of the design (section 6.6):
//! the update notifier on, everything that changes what the node shows of its
//! user or what it costs (Tor, archive, meeting point) off until switched on.

/// A module the window knows by name.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    /// The module's name (`archive` for `333-mod-archive`); also its catalogue key
    /// `mod.<name>` and `mod.<name>.about`.
    pub name: &'static str,
    /// On when first seen.
    pub default_on: bool,
    /// Listed only in expert mode: the Tor module that needs a `tor` program
    /// installed. The built-in one (arti) is in the basic list, off, with the
    /// warning where Tor is blocked.
    pub expert: bool,
}

const fn known(name: &'static str, default_on: bool, expert: bool) -> Known {
    Known { name, default_on, expert }
}

/// The modules the window has words for, in the order shown. Only those the
/// node carries are listed: a module that is not there is not promised.
pub const KNOWN: [Known; 5] =
    [known("update", true, false), known("arti", false, false), known("archive", false, false), known("meet", false, false), known("tor", false, true)];

/// What the window knows of module `name`; a module it has no words for is
/// listed in expert mode under its own name.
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
            }
        }
    }

    #[test]
    fn only_the_update_notifier_starts_on() {
        assert!(default_on("update"));
        assert!(!default_on("archive") && !default_on("meet") && !default_on("tor") && !default_on("unknown"));
    }
}
