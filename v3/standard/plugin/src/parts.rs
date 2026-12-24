//! The pieces a screen is written in: by a plugin's `plugin.toml`, or while it
//! runs by its program. The window draws them with its own controls.

use crate::manifest::{Bad, Text, bad};
use crate::names;
use serde::{Deserialize, Serialize};

/// One piece of a screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "part", rename_all = "lowercase", deny_unknown_fields)]
pub enum Part {
    /// A heading.
    Title {
        /// Its words.
        text: Text,
    },
    /// A paragraph.
    Text {
        /// Its words.
        text: Text,
    },
    /// Small, quiet words.
    Note {
        /// Its words.
        text: Text,
    },
    /// A row with a name and what it is now.
    Value {
        /// The name.
        label: Text,
        /// What it is, with facts of the app in `{ }`.
        value: Text,
    },
    /// A row with a switch.
    Switch {
        /// Its name.
        label: Text,
        /// What it does.
        #[serde(default, skip_serializing_if = "Text::is_empty")]
        about: Text,
        /// The setting of the app it switches.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        setting: Option<String>,
        /// The name the program hears it by.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Whether it is on, for the program's own.
        #[serde(default)]
        on: bool,
    },
    /// A row where one of a few is picked.
    Choice {
        /// Its name.
        label: Text,
        /// What it does.
        #[serde(default, skip_serializing_if = "Text::is_empty")]
        about: Text,
        /// The setting of the app it changes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        setting: Option<String>,
        /// The name the program hears it by.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// The one picked, for the program's own.
        #[serde(default)]
        value: String,
        /// What can be picked.
        options: Vec<Pick>,
    },
    /// A field to write in; the program hears it when it is left.
    Field {
        /// Its name.
        label: Text,
        /// The name the program hears it by.
        id: String,
        /// Shown while it is empty.
        #[serde(default, skip_serializing_if = "Text::is_empty")]
        hint: Text,
        /// What is written in it at first.
        #[serde(default)]
        value: String,
        /// How many lines it shows.
        #[serde(default = "one")]
        lines: u8,
    },
    /// A button.
    Button {
        /// Its words.
        label: Text,
        /// What it does.
        #[serde(default, skip_serializing_if = "Text::is_empty")]
        about: Text,
        /// What stands on the button of a row, one with `about`: "Open" for one that
        /// opens something, and the label otherwise, when left out.
        #[serde(default, skip_serializing_if = "Text::is_empty")]
        button: Text,
        /// What pressing it does ([`Press`]).
        press: String,
        /// Whether it is the one thing the screen asks for.
        #[serde(default)]
        main: bool,
    },
    /// Rows of columns.
    Table {
        /// The names of the columns.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        head: Vec<Text>,
        /// The rows.
        rows: Vec<Vec<Text>>,
    },
    /// A picture of the plugin.
    Picture {
        /// Its file in the plugin: PNG or JPEG.
        file: String,
        /// What it shows, for who does not see it.
        #[serde(default, skip_serializing_if = "Text::is_empty")]
        about: Text,
        /// How wide it is drawn, in points; as wide as the screen when left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<f32>,
    },
    /// How far something is.
    Progress {
        /// Its name.
        #[serde(default, skip_serializing_if = "Text::is_empty")]
        label: Text,
        /// From 0 to 1.
        value: f32,
    },
    /// A place the program draws in itself.
    Drawing {
        /// The name the program knows it by.
        id: String,
        /// Its height in points.
        height: f32,
    },
}

/// Whether the user is asked about this value on its own, which a screen of a
/// plugin cannot do for the app.
fn asked(name: &str, value: &str) -> bool {
    names::setting(name).is_some_and(|s| s.asks == Some(value))
}

const fn one() -> u8 {
    1
}

/// One of a choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    /// The value it stands for.
    pub value: String,
    /// Its words.
    pub label: Text,
}

/// What pressing a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press<'a> {
    /// `open:PLACE`: opens a page of the app ([`names::DOORS`]).
    Open(&'a str),
    /// `web:https://...`: opens a page in the browser.
    Web(&'a str),
    /// `set:NAME=VALUE`: gives a setting this value, as the user's own choice.
    Set(&'a str, &'a str),
    /// `copy:TEXT`: puts the text on the clipboard.
    Copy(&'a str),
    /// `tell:ID`: the program hears that it was pressed.
    Tell(&'a str),
}

impl<'a> Press<'a> {
    /// Reads what a button says it does.
    #[must_use]
    pub fn parse(text: &'a str) -> Option<Self> {
        let (what, rest) = text.split_once(':')?;
        Some(match what {
            "open" => Self::Open(names::DOORS.iter().find(|(d, _)| *d == rest)?.0),
            "web" if rest.starts_with("https://") && !rest.contains(char::is_whitespace) => Self::Web(rest),
            "set" => {
                let (name, value) = rest.split_once('=')?;
                names::fits(name, value).then_some(Self::Set(name, value))?
            }
            "copy" => Self::Copy(rest),
            "tell" if !rest.is_empty() => Self::Tell(rest),
            _ => return None,
        })
    }
}

impl Part {
    /// The file of the plugin it shows.
    #[must_use]
    pub fn file(&self) -> Option<&str> {
        if let Self::Picture { file, .. } = self { Some(file) } else { None }
    }

    /// The settings of the app it changes when it is used.
    #[must_use]
    pub fn setting(&self) -> Option<&str> {
        match self {
            Self::Switch { setting, .. } | Self::Choice { setting, .. } => setting.as_deref(),
            Self::Button { press, .. } => match Press::parse(press) {
                Some(Press::Set(name, _)) => Some(name),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether it says something the window can draw. `whose` is the module, for
    /// the words of the error.
    ///
    /// # Errors
    /// What is wrong with it.
    pub fn check(&self, whose: &str) -> Result<(), Bad> {
        let wrong = |why: String| Err(bad(format!("module {whose}: {why}")));
        match self {
            Self::Switch { setting, id, .. } | Self::Choice { setting, id, .. } if setting.is_some() == id.is_some() => {
                wrong("a switch or a choice has either `setting` (a setting of the app) or `id` (a name your program hears)".into())
            }
            Self::Switch { setting: Some(s), .. } if names::setting(s).is_some_and(|s| s.asks.is_some()) => {
                wrong(format!("`{s}` is asked of the user by the app itself: use a button with press = \"open:connection\""))
            }
            Self::Choice { setting: Some(s), options, .. } if options.iter().any(|o| asked(s, &o.value)) => {
                wrong(format!("a value of `{s}` that others see more with is chosen in the app itself: use a button with press = \"open:connection\""))
            }
            Self::Button { press, .. } if matches!(Press::parse(press), Some(Press::Set(n, v)) if asked(n, v)) => {
                wrong(format!("`{press}` is chosen in the app itself: use press = \"open:connection\""))
            }
            Self::Switch { setting: Some(s), .. } if names::setting(s).is_none_or(|s| s.values != names::Values::Switch) => {
                wrong(format!("`{s}` is not a setting that is on or off"))
            }
            Self::Choice { setting: Some(s), options, .. } => match options.iter().find(|o| !names::fits(s, &o.value)) {
                Some(o) => wrong(format!("`{}` is not a value of the setting `{s}`", o.value)),
                None => Ok(()),
            },
            Self::Choice { options, .. } if options.is_empty() => wrong("a choice needs `options`".into()),
            Self::Button { press, .. } if Press::parse(press).is_none() => {
                wrong(format!("`press = \"{press}\"` is none of open:PLACE, web:https://..., set:NAME=VALUE, copy:TEXT, tell:ID"))
            }
            Self::Drawing { height, .. } if !(1.0..=4000.0).contains(height) => wrong("the height of a drawing is from 1 to 4000".into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_does_only_what_the_window_knows() {
        assert_eq!(Press::parse("open:connection"), Some(Press::Open("connection")));
        assert_eq!(Press::parse("set:theme=dark"), Some(Press::Set("theme", "dark")));
        assert_eq!(Press::parse("web:https://the333.dev"), Some(Press::Web("https://the333.dev")));
        for no in ["open:etc", "web:file:///etc/passwd", "web:http://x", "set:listen=0.0.0.0:1", "set:theme=pink", "run:sh", "tell:", "x"] {
            assert_eq!(Press::parse(no), None, "{no}");
        }
    }
}
