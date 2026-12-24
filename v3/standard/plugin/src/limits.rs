//! How large a plugin and its pieces may be. They hold what a file of a few
//! kilobytes can make this computer do, and are far above what a plugin needs.

/// Files in one plugin, those of the plugins inside it counted on their own.
pub const FILES: usize = 4096;
/// Bytes of a plugin's file.
pub const PACKED: u64 = 256 << 20;
/// Bytes of all its files, unpacked, with the plugins inside it.
pub const UNPACKED: u64 = 512 << 20;
/// Bytes of one of its files.
pub const FILE: u64 = 128 << 20;
/// Bytes of a text file: `plugin.toml`, a page, a list of words, a script.
pub const TEXT: u64 = 4 << 20;
/// The longest name of a file inside a plugin.
pub const PATH: usize = 200;
/// Plugins inside plugins.
pub const DEEP: usize = 4;
/// Modules of one plugin.
pub const MODULES: usize = 2000;
/// Parts of one screen.
pub const PARTS: usize = 2000;
/// Plugins of a home.
pub const PLUGINS: usize = 333;
/// Pixels along the side of a picture.
pub const PICTURE_SIDE: u32 = 4096;
/// Bytes of a font.
pub const FONT: u64 = 48 << 20;

/// Memory a program may have unless its plugin asks for more, in MB.
pub const MEMORY: u32 = 64;
/// The most it may ask for, in MB.
pub const MEMORY_MOST: u32 = 1024;
/// Bytes a program may keep in its own folder, in MB.
pub const FOLDER: u32 = 64;
/// The most it may ask for, in MB.
pub const FOLDER_MOST: u32 = 4096;
/// Bytes of one message between the window and a program.
pub const MESSAGE: usize = 8 << 20;
/// Bytes of one answer from the internet.
pub const ANSWER: u64 = 4 << 20;
/// Pieces of one drawing.
pub const DRAWN: usize = 20_000;
/// Programs that run at once.
pub const PROGRAMS: usize = 33;
