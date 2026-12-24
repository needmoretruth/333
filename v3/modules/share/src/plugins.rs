//! The plugins needmoretruth made for 333 Standard. A release carries them beside the
//! installers, named by its signed list like every other file: `333-plugins.txt`
//! with a line for each (what it is, as JSON), and `ID.333plugin` and `ID.png`.
//! They come the way everything here comes: from a copy that is kept, or over
//! the way out the node chose.

use crate::copy::Copy;
use crate::get;
use crate::say::{Trouble, mb};
use crate::what::What;
use crate::{Share, room};
use n333_modkit::copy::File as Entry;
use std::path::PathBuf;

/// The list of them in a copy.
const LIST: &str = "plugins/333-plugins.txt";

fn listed(c: &Copy) -> bool {
    c.list.files.iter().any(|f| f.path == LIST)
}

fn file(c: &Copy, path: &str) -> Option<Entry> {
    c.list.files.iter().find(|f| f.path == path).cloned()
}

/// The newest release with plugins, by its signed list.
fn release(share: &Share) -> Result<Copy, Trouble> {
    let known = || share.known().into_iter().find(listed);
    let looked = share.via(None).and_then(|via| share.look(via, known().is_none()));
    match known() {
        Some(c) => Ok(c),
        None => Err(looked.err().unwrap_or(Trouble::None)),
    }
}

/// Brings those of `files` that are not here.
fn bring(share: &Share, c: &mut Copy, files: Vec<Entry>) -> Result<(), Trouble> {
    let lack: Vec<Entry> = files.into_iter().filter(|f| !c.has(f)).collect();
    if lack.is_empty() {
        return Ok(());
    }
    let via = share.via(None)?;
    let _held = share.hold()?;
    room(&share.dir, lack.iter().map(|f| f.size).sum())?;
    let to = share.begin_part(c)?;
    get::files(&share.bases(), &c.list.version, &lack, &to, via, share.out)?;
    c.join(Copy::open(&to, &share.keys)?);
    share.tidy(c.list.issued, What::Plugins);
    Ok(())
}

/// The file `f` of `c` in a place of its own, for the window to read.
fn laid(share: &Share, c: &mut Copy, f: &Entry) -> Result<PathBuf, Trouble> {
    let bytes = c.read(f)?;
    let dir = share.dir.join("plugins");
    let to = dir.join(f.path.rsplit('/').next().unwrap_or_default());
    std::fs::create_dir_all(&dir).map_err(crate::say::at(&dir))?;
    if std::fs::read(&to).is_ok_and(|b| b == bytes) {
        return Ok(to);
    }
    n333_modkit::installed::replace(&to, &bytes).map_err(crate::say::at(&to))?;
    Ok(to)
}

/// The id a line of the list is about: its first word.
fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|l| l.split_once(' '))
        .filter(|(id, said)| said.starts_with('{') && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b)))
}

/// The language the picture at `path` shows the plugin `id` in, if it is one of it:
/// `ID.png` is in English, `ID.ko.png` in Korean.
fn language<'a>(path: &'a str, id: &str) -> Option<&'a str> {
    match path.strip_prefix("plugins/")?.strip_prefix(id)?.strip_suffix(".png")? {
        "" => Some("en"),
        rest => rest.strip_prefix('.').filter(|l| (2..=8).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')),
    }
}

/// Says each plugin, with where its picture is.
///
/// # Errors
/// When no list of them could be had.
pub(crate) fn list(share: &Share) -> Result<(), Trouble> {
    let mut c = release(share)?;
    let list = file(&c, LIST).ok_or(Trouble::None)?;
    let pictures: Vec<Entry> = c.files_of(What::Plugins).into_iter().filter(|f| f.path.ends_with(".png")).collect();
    // Without the pictures the list is still worth showing.
    let brought = bring(share, &mut c, std::iter::once(list.clone()).chain(pictures.iter().cloned()).collect());
    if !c.has(&list) {
        brought?;
    }
    let text = String::from_utf8_lossy(&c.read(&list)?).into_owned();
    for (id, said) in lines(&text) {
        let Some(f) = file(&c, &format!("plugins/{id}.333plugin")) else { continue };
        share.out.say(&format!("plugin {} {said}", f.size), &format!("{id}  {}", mb(f.size)));
        for p in &pictures {
            if let Some(lang) = language(&p.path, id)
                && let Ok(at) = laid(share, &mut c, p)
            {
                share.out.say(&format!("picture {id} {lang} {}", at.display()), "");
            }
        }
    }
    Ok(())
}

/// Brings the plugin `id`; says where it is.
///
/// # Errors
/// When there is none, or it could not be had.
pub(crate) fn get(share: &Share, id: &str) -> Result<(), Trouble> {
    let mut c = release(share)?;
    let f = file(&c, &format!("plugins/{id}.333plugin")).ok_or(Trouble::None)?;
    bring(share, &mut c, vec![f.clone()])?;
    let at = laid(share, &mut c, &f)?;
    share.out.say(&format!("got {}", at.display()), &format!("Downloaded and checked: {}", at.display()));
    Ok(())
}
