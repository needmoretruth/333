//! How the window looks: colours and sizes, fonts, the toolkit's theme, and the
//! controls.

pub mod fonts;
/// The shared design's tokens, written by its `ui build`; kept as written.
#[rustfmt::skip]
pub mod shared;
pub mod theme;
pub mod tokens;
pub mod widgets;
