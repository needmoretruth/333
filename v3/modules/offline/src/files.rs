//! Where this module keeps what it was given, and how it writes a file whole.

use crate::MODULE;
use crate::say::Trouble;
use n333_modkit::Registry;
use n333_msg::{Item, Recovery, open_canonical};
use n333_offline::kit::{self, Kit};
use n333_wire::{Identity, Kind};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

/// This module's folder in `home`.
pub(crate) fn data(home: &Path) -> PathBuf {
    Registry::of_home(home).data(MODULE)
}

/// Makes folder `dir` of this module's own, which only this user reads.
pub(crate) fn folder(dir: &Path) -> Result<(), Trouble> {
    std::fs::create_dir_all(dir).and_then(|()| n333_modkit::os::make_private_dir(dir)).map_err(|e| Trouble::files(dir, &e))
}

/// Writes `bytes` to `path` whole or not at all: under another name first.
pub(crate) fn put(path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
    let fault = |e: std::io::Error| Trouble::files(path, &e);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    let part = path.with_file_name(name);
    let _ = std::fs::remove_file(&part);
    let written = std::fs::File::create_new(&part).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all())).and_then(|()| std::fs::rename(&part, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written.map_err(fault)
}

/// The bytes of `path`, when they are at most `most`.
pub(crate) fn read(path: &Path, most: usize) -> Result<Vec<u8>, Trouble> {
    let fault = |e: std::io::Error| Trouble::files(path, &e);
    let mut out = Vec::new();
    std::fs::File::open(path).map_err(fault)?.take(most as u64 + 1).read_to_end(&mut out).map_err(fault)?;
    if out.len() > most { Err(Trouble::new("broken", path.display())) } else { Ok(out) }
}

/// The first bytes of `path`, by which its kind is known.
pub(crate) fn head(path: &Path) -> Result<Vec<u8>, Trouble> {
    let mut out = Vec::new();
    std::fs::File::open(path).and_then(|f| f.take(8).read_to_end(&mut out)).map_err(|e| Trouble::files(path, &e))?;
    Ok(out)
}

/// Where a file called `name` goes: at `out`, or in it when that is a folder.
pub(crate) fn place(out: Option<&Path>, name: &str) -> PathBuf {
    match out {
        Some(at) if !at.as_os_str().is_empty() && !at.is_dir() => at.to_path_buf(),
        folder => free(&folder.unwrap_or(Path::new("")).join(name)),
    }
}

/// `wanted`, or, when a file has that name, the first of `name-2`, `name-3` ... free.
pub(crate) fn free(wanted: &Path) -> PathBuf {
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let end = wanted.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let numbered = (2..10_000).map(|n| wanted.with_file_name(format!("{stem}-{n}{end}")));
    std::iter::once(wanted.to_path_buf()).chain(numbered).find(|p| !p.exists()).unwrap_or_else(|| wanted.to_path_buf())
}

/// The folder of the kits a node was brought.
fn kits_dir(home: &Path) -> PathBuf {
    data(home).join("kits")
}

/// Each kit there: its name, and when its file came.
pub(crate) fn kits(home: &Path) -> Vec<(Identity, std::time::SystemTime)> {
    let of = |e: std::fs::DirEntry| {
        let name = e.file_name().into_string().ok()?;
        Some((Identity::parse(name.strip_suffix(".json")?)?, e.metadata().ok()?.modified().ok()?))
    };
    let mut out: Vec<_> = std::fs::read_dir(kits_dir(home)).into_iter().flatten().flatten().filter_map(of).collect();
    out.sort_by_key(|(id, _)| *id);
    out
}

/// The kit of `id`, if there is a whole one.
pub(crate) fn kit(home: &Path, id: &Identity) -> Option<kit::Read> {
    let at = kits_dir(home).join(id.text());
    let json = String::from_utf8(read(&at.with_extension("json"), kit::MOST).ok()?).ok()?;
    kit::read(&json, read(&at.with_extension("bin"), kit::MOST).ok()?).filter(|k| k.identity == *id)
}

/// Keeps a kit in place of the one there was.
pub(crate) fn keep_kit(home: &Path, k: &Kit) -> Result<(), Trouble> {
    let dir = kits_dir(home);
    folder(&dir)?;
    let at = dir.join(k.identity.text());
    // The one that names it last: a kit is there once its `.json` is, and the
    // older of the two never reads with the newer.
    let _ = std::fs::remove_file(at.with_extension("json"));
    put(&at.with_extension("bin"), &k.bin)?;
    put(&at.with_extension("json"), k.json.as_bytes())
}

/// Takes the kit of `id` away; whether there was one.
pub(crate) fn drop_kit(home: &Path, id: &Identity) -> bool {
    let at = kits_dir(home).join(id.text());
    let was = std::fs::remove_file(at.with_extension("json")).is_ok();
    std::fs::remove_file(at.with_extension("bin")).is_ok() || was
}

/// The most the records of one name's life take: 30 changes of a key and some moves.
const RECORDS_MOST: usize = 16 * 1024 * 1024;

/// The records the backup signed that this computer keeps: here, what went out in
/// answers; beside a node, what came in them.
pub(crate) fn records(home: &Path) -> Vec<Item> {
    read(&data(home).join("records.bin"), RECORDS_MOST).ok().and_then(|b| kit::records_of(&b)).unwrap_or_default()
}

/// Keeps `new` among them. A key's change that a later one of the same name replaces
/// goes.
pub(crate) fn keep_records(home: &Path, new: &[Item]) -> Result<Vec<Item>, Trouble> {
    let had = records(home);
    let mut all = had.clone();
    all.extend(new.iter().filter(|n| !had.contains(n)).cloned());
    let newest = |of: &Identity| all.iter().filter_map(turn).filter(|(id, _)| id == of).map(|(_, g)| g).max();
    let kept: Vec<Item> = all.iter().filter(|i| turn(i).is_none_or(|(id, g)| newest(&id) == Some(g))).cloned().collect();
    if kept != had {
        folder(&data(home))?;
        put(&data(home).join("records.bin"), &kit::frames_of(&kept))?;
    }
    Ok(kept)
}

/// The name whose key a record changed, and how far: an end is past every change.
fn turn(item: &Item) -> Option<(Identity, u32)> {
    let body = (item.kind == Kind::Recovery.number()).then(|| open_canonical::<Recovery>(&item.bytes).ok()).flatten()?.body;
    Some((body.identity()?, body.leaf()))
}
