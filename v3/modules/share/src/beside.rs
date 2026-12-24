//! What lies in a copy beside 333's own files. None of it is ever taken or handed
//! on; it is only named, so nobody takes it for 333's. A person may put a photo or a
//! note into the folder they carry, and that is theirs. A program somebody
//! slipped in is not: whoever is handed the folder opens the installer that
//! catches their eye. So only files that cannot run, lying apart from 333's own
//! and not named like them, are a person's own.

/// The folders of a copy. Nobody else's file belongs in one.
const FOLDERS: [&str; 7] = ["app", "board", "install", "nano", "plugins", "read", "source"];

/// How the files of a copy that a person reads or trusts are named, as
/// [`plain`] writes them. Another file named so poses as one of them.
const NAMES: [&str; 6] = ["333", "license", "notice", "sha256", "starthere", "thirdparty"];

/// Kinds of files that only show or play something.
const HARMLESS: [&str; 41] = [
    "aac", "avi", "avif", "bmp", "csv", "docx", "epub", "flac", "gif", "gpx", "heic", "heif", "hwp", "hwpx", "jpeg", "jpg", "json", "m4a", "m4v", "md", "mkv",
    "mov", "mp3", "mp4", "odp", "ods", "odt", "ogg", "opus", "pdf", "png", "pptx", "rtf", "srt", "tif", "tiff", "txt", "wav", "webm", "webp", "xlsx",
];

/// What was found beside 333's own files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Others {
    /// What a person could run or take for 333's.
    pub(crate) planted: Vec<String>,
    /// A person's own files.
    pub(crate) own: Vec<String>,
}

impl Others {
    /// Files `path`, a plain file or not (`file`).
    pub(crate) fn add(&mut self, path: String, file: bool) {
        if file && own(&path) { &mut self.own } else { &mut self.planted }.push(path);
    }
}

/// `name` in small letters and digits alone.
fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether the file `name` is named like one of 333's.
pub(crate) fn poses(name: &str) -> bool {
    NAMES.iter().any(|k| plain(name).starts_with(k))
}

/// Whether the file at `path` can only be a person's own.
fn own(path: &str) -> bool {
    let first = path.split(['/', '\\']).next().unwrap_or_default();
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    // Letters that turn the writing around hide what a name ends with.
    let honest = !path.chars().any(|c| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'));
    let kind = name.rsplit_once('.').map(|(_, k)| k.to_lowercase()).unwrap_or_default();
    honest && !FOLDERS.contains(&first.trim_end().to_lowercase().as_str()) && !poses(first) && !poses(name) && HARMLESS.contains(&kind.as_str())
}

/// Whether a desktop left the file at `path` in a folder it showed.
pub(crate) fn of_a_desktop(path: &str, head: impl FnOnce() -> Vec<u8>) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    // The Mac keeps what a drive has no room for in a second file, `._` before
    // its name; one that is not such a file is only named like it.
    [".DS_Store", ".directory", ".localized", "Thumbs.db", "desktop.ini"].contains(&name) || (name.starts_with("._") && head() == [0, 5, 0x16, 7])
}

/// Whether a system keeps the folder `name` at the top of every drive.
pub(crate) fn of_the_drive(name: &str) -> bool {
    ["$RECYCLE.BIN", ".Spotlight-V100", ".Trashes", ".fseventsd", "System Volume Information", "lost+found"].contains(&name) || name.starts_with(".Trash-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_is_a_persons_own_and_a_program_is_not() {
        for p in ["holiday.JPG", "a note.txt", "Photos/2026/sea.heic", "메모.hwp", "photo 333.png"] {
            assert!(own(p), "{p}");
        }
        for p in [
            "333-Standard-NEW-setup.exe",
            "setup.exe",
            "photo.jpg.exe",
            "photo\u{202e}gpj.exe",
            "photo\u{202e}exe.jpg",
            "run-me",
            "open.html",
            "open.lnk",
            "install/note.txt",
            "Install/note.txt",
            "nano/more/x.png",
            "333 new numbers.txt",
            "START HERE.txt",
            "SHA256SUMS.txt",
            "Photos/setup.msi",
            "Photos/333.pdf",
        ] {
            assert!(!own(p), "{p}");
        }
    }

    #[test]
    fn what_a_desktop_leaves_is_nobodys() {
        let none = Vec::new;
        assert!(of_a_desktop("install/.DS_Store", none) && of_a_desktop("Thumbs.db", none));
        assert!(of_a_desktop("install/._x.dmg", || vec![0, 5, 0x16, 7]));
        assert!(!of_a_desktop("install/._setup.exe", || b"MZ..".to_vec()));
        assert!(of_the_drive("System Volume Information") && !of_the_drive("New"));
    }
}
