//! 333 plugins: one file that adds to 333 Standard, changes it and takes parts
//! of it away (`spec/plugins.md`).
//!
//! - [`manifest`]: what a plugin's `plugin.toml` says.
//! - [`names`]: the settings and features of the app a plugin can name.
//! - [`layers`]: whose value a setting has: the user's, a plugin's, the app's.
//! - [`store`]: the plugins of a home, and what they come to together.
//! - [`install`]: opens a plugin's file, puts it in, updates it and goes back.
//! - [`fresh`]: what a maker says of the newest version of theirs.
//! - [`updates`]: what the last look for newer versions found.
//! - [`parts`]: the pieces a screen is written in.
//! - [`talk`]: what the window and a plugin's program say to each other.
//! - [`mark`]: the maker's signature over a plugin's files.
//! - [`guide`]: the page that tells an AI, or a person, how to make one.

#![forbid(unsafe_code)]

pub mod fresh;
pub mod guide;
pub mod install;
pub mod layers;
pub mod limits;
pub mod manifest;
pub mod mark;
pub mod names;
pub mod parts;
pub mod store;
pub mod talk;
pub mod updates;

/// The version of the format this build reads. A higher one is said to be newer,
/// and what this build knows of it still works.
pub const FORMAT: u32 = 1;

/// The ending of a plugin's file.
pub const ENDING: &str = "333plugin";

/// The file that says what a plugin is, inside it.
pub const MANIFEST: &str = "plugin.toml";
