//! The file a name's prayers and answers go in (spec/offline.md 4): a zip whose
//! `kit.json` and `kit.bin` are the kit a Worker reads, so one file does for a node
//! and for a Worker. A further node of the name has its own in a folder `2`, `3`
//! ..., and what the backup signed is in `records.bin`.

use crate::say::Trouble;
use n333_msg::Item;
use n333_offline::ask::Wish;
use n333_offline::kit::{self, Kit};
use n333_wire::{Identity, hex};
use serde::Deserialize;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The first bytes of a zip.
pub(crate) const MAGIC: &[u8] = b"PK\x03\x04";
/// The largest such file read.
pub(crate) const MOST: usize = 3 * kit::MOST;
/// The most nodes of one name a file holds.
const NODES: usize = 64;

/// The version of `answer.json`.
const FORMAT: u32 = 1;

/// Which request a file answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    /// The request's number.
    pub ask: [u8; 16],
    pub wish: Wish,
    /// The names this answer leaves behind: before a move, or ended.
    pub was: Vec<Identity>,
}

/// `answer.json` as it is read back.
#[derive(Deserialize)]
struct Json {
    format: u32,
    ask: String,
    wish: String,
    was: Vec<String>,
}

/// What such a file holds.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pack {
    pub kits: Vec<Kit>,
    pub records: Vec<Item>,
    pub answer: Option<Answer>,
}

/// A wish by its word.
pub(crate) const fn word(w: Wish) -> &'static str {
    match w {
        Wish::Bring => "bring",
        Wish::Prayers => "prayers",
        Wish::Key => "key",
        Wish::Move(_) => "move",
        Wish::End => "end",
    }
}

fn wish(word: &str) -> Option<Wish> {
    [Wish::Bring, Wish::Prayers, Wish::Key, Wish::Move(0), Wish::End].into_iter().find(|w| self::word(*w) == word)
}

/// Gives a file in it by its name, if there is one.
type Named<'a> = &'a mut dyn FnMut(&str) -> Result<Option<Vec<u8>>, Trouble>;

fn dir(n: usize) -> String {
    if n == 0 { String::new() } else { format!("{}/", n + 1) }
}

impl Pack {
    /// The file's bytes.
    pub(crate) fn to_bytes(&self) -> Result<Vec<u8>, Trouble> {
        let broken = |e: &dyn std::fmt::Display| Trouble::new("files", e);
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        // Chain values and signatures do not shrink. No time: the format's first day.
        let how = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).unix_permissions(0o600);
        let mut put = |name: String, bytes: &[u8]| z.start_file(name, how).map_err(|e| broken(&e)).and_then(|()| z.write_all(bytes).map_err(|e| broken(&e)));
        for (n, k) in self.kits.iter().enumerate() {
            put(format!("{}kit.json", dir(n)), k.json.as_bytes())?;
            put(format!("{}kit.bin", dir(n)), &k.bin)?;
        }
        if !self.records.is_empty() {
            put("records.bin".into(), &kit::frames_of(&self.records))?;
        }
        if let Some(a) = &self.answer {
            let was: Vec<String> = a.was.iter().map(|i| format!("\"{}\"", i.text())).collect();
            let json = format!(
                "{{\n  \"format\": {FORMAT},\n  \"ask\": \"{}\",\n  \"wish\": \"{}\",\n  \"was\": [{}]\n}}\n",
                hex::encode(&a.ask),
                word(a.wish),
                was.join(", ")
            );
            put("answer.json".into(), json.as_bytes())?;
        }
        Ok(z.finish().map_err(|e| broken(&e))?.into_inner())
    }

    /// Reads such a file, or a folder of one that was unpacked. `None`: something else.
    pub(crate) fn read(path: &Path) -> Result<Option<Self>, Trouble> {
        if path.is_dir() {
            return Self::of(&mut |name| match path.join(name) {
                p if p.is_file() => crate::files::read(&p, kit::MOST).map(Some),
                _ => Ok(None),
            });
        }
        let broken = || Trouble::new("broken", path.display());
        let bytes = crate::files::read(path, MOST)?;
        let mut z = ZipArchive::new(Cursor::new(bytes)).map_err(|_| broken())?;
        Self::of(&mut |name| {
            let Ok(f) = z.by_name(name) else { return Ok(None) };
            let mut out = Vec::new();
            let whole = f.take(kit::MOST as u64 + 1).read_to_end(&mut out).is_ok() && out.len() <= kit::MOST;
            if whole { Ok(Some(out)) } else { Err(broken()) }
        })
    }

    fn of(file: Named<'_>) -> Result<Option<Self>, Trouble> {
        let broken = || Trouble::new("broken", "");
        let mut out = Self::default();
        for n in 0..NODES {
            let Some(json) = file(&format!("{}kit.json", dir(n)))? else { break };
            let bin = file(&format!("{}kit.bin", dir(n)))?.ok_or_else(broken)?;
            let json = String::from_utf8(json).map_err(|_| broken())?;
            let identity = kit::read(&json, bin.clone()).ok_or_else(broken)?.identity;
            out.kits.push(Kit { identity, json, bin });
        }
        if let Some(r) = file("records.bin")? {
            out.records = kit::records_of(&r).ok_or_else(broken)?;
        }
        if let Some(a) = file("answer.json")? {
            let j: Json = serde_json::from_slice(&a).map_err(|_| broken())?;
            if j.format != FORMAT {
                return Err(Trouble::new("newer", ""));
            }
            let ask = hex::decode(&j.ask).and_then(|b| b.try_into().ok()).ok_or_else(broken)?;
            let was = j.was.iter().map(|n| Identity::parse(n)).collect::<Option<_>>().ok_or_else(broken)?;
            out.answer = Some(Answer { ask, wish: wish(&j.wish).ok_or_else(|| Trouble::new("newer", ""))?, was });
        }
        Ok((!out.kits.is_empty() || out.answer.is_some()).then_some(out))
    }

    /// Its kits read.
    pub(crate) fn reads(&self) -> Vec<kit::Read> {
        self.kits.iter().filter_map(|k| kit::read(&k.json, k.bin.clone())).collect()
    }
}
