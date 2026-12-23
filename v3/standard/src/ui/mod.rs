//! How the window looks: colours and sizes, fonts, the toolkit's theme, and the
//! controls.

pub mod anon;
pub mod face;
pub mod fonts;
pub mod logo;
pub mod look;
/// The shared design's tokens, written by its `ui build`; kept as written.
#[rustfmt::skip]
pub mod shared;
pub mod theme;
pub mod tokens;
pub mod widgets;
