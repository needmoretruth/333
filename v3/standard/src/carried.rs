//! The plugins 333 made that the app arrives with (`spec/plugins.md`, section 9), beside its
//! modules: put into a home switched off, so that one press puts them on without the
//! internet, and made newer when a newer app carries them. What its user removed stays
//! removed until they ask for it again.

use crate::link::{arrived, note};
use crate::plugins::is_ours;
use n333_modkit::manifest::newer;
use n333_plugin::ENDING;
use n333_plugin::install::{self, Found, Wrong};
use n333_plugin::manifest::{Text, is_id};
use n333_plugin::store::{Opened, Store};
use n333_plugin::updates::{Looked, One};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The list of them, which a release signs like every other file of it.
const LIST: &str = "333-plugins.txt";
/// The file of a home with the ones that were put in once.
const NOTED: &str = "standard-bundled-plugins";

/// A plugin the app arrived with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    /// Its id.
    pub id: String,
    /// Its version.
    pub version: String,
    /// Its name.
    pub name: Text,
    /// Its file.
    pub file: PathBuf,
}

/// The plugins that came with the app `nano` belongs to, in the order they are shown.
#[must_use]
pub fn all(nano: &Path) -> Vec<Carried> {
    let Some(dir) = arrived(nano, "plugins", LIST) else { return Vec::new() };
    let one = |l: &str| {
        let (id, said) = l.split_once(' ').filter(|(id, _)| is_id(id, true))?;
        let v: serde_json::Value = serde_json::from_str(said).ok()?;
        let file = Some(dir.join(format!("{id}.{ENDING}"))).filter(|f| f.is_file())?;
        let name = v.get("name").and_then(|t| serde_json::from_value(t.clone()).ok()).unwrap_or_default();
        Some(Carried { id: id.into(), version: v.get("version")?.as_str()?.into(), name, file })
    };
    std::fs::read_to_string(dir.join(LIST)).unwrap_or_default().lines().filter_map(one).collect()
}

/// Opens `c` to be put in: only 333's own signature makes it one of 333's.
///
/// # Errors
/// What is wrong with its file.
pub fn open(nano: &Path, store: &Store, c: &Carried) -> Result<Found, Wrong> {
    let f = install::look_into(nano, store, &c.file, None)?;
    if is_ours(f.key.as_deref()) && f.opened.manifest.id == c.id {
        return Ok(f);
    }
    f.forget();
    Err(Wrong::File("it is not signed by 333".into()))
}

/// Puts what the app carries into `home`: one it never had switched off, and a newer
/// version over an older one that goes on as its user had it. One that is on and would do
/// something new waits for its user, and so does one they went back from.
pub fn put_in(nano: &Path, home: &Path) {
    let store = Store::of(home);
    let had = std::fs::read_to_string(home.join(NOTED)).unwrap_or_default();
    for c in all(nano) {
        let list = store.list();
        let done = match list.plugins.iter().find(|p| p.id == c.id) {
            None if had.lines().any(|l| l == c.id) => continue,
            None => open(nano, &store, &c).ok().is_some_and(|f| install::put_off(&store, &f).is_ok()),
            // Somebody else's by the same name, or one that is being made.
            Some(p) if p.making.is_some() || !is_ours(p.key.as_deref()) => continue,
            Some(p) => {
                let here = Opened::read(&store.open(&c.id)).ok().map(|o| o.manifest.version);
                let wanted = here.is_none_or(|v| newer(&c.version, &v)) && p.later.as_ref() != Some(&c.version);
                if wanted && let Ok(f) = open(nano, &store, &c) {
                    if f.refused.is_none() && (!p.on || f.is_quiet()) {
                        let _ = install::put(&store, &f, &BTreeMap::new(), &BTreeSet::new());
                    } else {
                        f.forget();
                    }
                }
                true
            }
        };
        if done {
            note(home, NOTED, &c.id);
        }
    }
}

/// `looked` with the versions the app carries: a newer one is here already, whatever the
/// last look for newer versions said.
#[must_use]
pub fn with(mut looked: Looked, all: &[Carried]) -> Looked {
    for c in all {
        let known = looked.plugins.entry(c.id.clone()).or_default();
        if known.version.is_empty() || newer(&c.version, &known.version) {
            let size = std::fs::metadata(&c.file).map_or(0, |m| m.len());
            *known = One { version: c.version.clone(), size, trouble: known.trouble.take(), done: std::mem::take(&mut known.done) };
        }
    }
    looked
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// An app in `dir` that carries Anon in `version`, signed with 333's key as its opener says.
    fn app(dir: &Path, version: &str) -> PathBuf {
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(plugins.join(LIST), format!("anon {{\"id\":\"anon\",\"version\":\"{version}\",\"name\":\"Anon\"}}\nnot a line\n")).unwrap();
        let text = format!(
            "format = 1\nid = \"anon\"\nname = \"Anon\"\nversion = \"{version}\"\n[[module]]\nid = \"dark\"\nkind = \"settings\"\nset = {{ theme = \"dark\" }}\n"
        );
        std::fs::write(plugins.join("anon.333plugin"), text).unwrap();
        let opener = dir.join("333-plugin");
        let key = n333_modkit::OFFICIAL_KEY.unwrap();
        std::fs::write(&opener, format!("#!/bin/sh\nmkdir -p \"$3\" && cp \"$2\" \"$3/plugin.toml\" && echo '{{\"key\":\"{key}\"}}'\n")).unwrap();
        std::fs::set_permissions(&opener, std::fs::Permissions::from_mode(0o755)).unwrap();
        dir.join("333-nano")
    }

    #[test]
    fn what_the_app_carries_is_there_switched_off_and_goes_on_as_its_user_had_it() {
        let dir = std::env::temp_dir().join(format!("333-carried-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (home, store) = (dir.join("home"), Store::of(&dir.join("home")));
        std::fs::create_dir_all(&home).unwrap();
        let version = || Opened::read(&store.open("anon")).unwrap().manifest.version;
        let first = || store.list().plugins.first().cloned().unwrap();

        let nano = app(&dir.join("one"), "1.0.0");
        assert_eq!(all(&nano).len(), 1);
        put_in(&nano, &home);
        assert_eq!((first().on, version().as_str()), (false, "1.0.0"), "there and off");

        // A newer app brings a newer one; the switches stay.
        let mut l = store.list();
        l.plugins.first_mut().unwrap().on = true;
        l.plugins.first_mut().unwrap().switched.insert("dark".into(), false);
        store.save_list(&l).unwrap();
        let newer = app(&dir.join("two"), "1.1.0");
        put_in(&newer, &home);
        assert_eq!((first().on, first().switched.get("dark"), version().as_str()), (true, Some(&false), "1.1.0"));
        // The older app, opened again, does not take it back.
        put_in(&nano, &home);
        assert_eq!(version(), "1.1.0");

        // Removed, it stays away until it is asked for.
        store.save_list(&Default::default()).unwrap();
        put_in(&newer, &home);
        assert!(store.list().plugins.is_empty());

        // Somebody else's under the same id is left alone.
        let mut l = store.list();
        l.plugins.push(n333_plugin::store::Entry { id: "anon".into(), key: Some("333key:1:aa".into()), ..Default::default() });
        store.save_list(&l).unwrap();
        put_in(&app(&dir.join("three"), "2.0.0"), &home);
        assert_eq!(first().key.as_deref(), Some("333key:1:aa"));
        assert_eq!(version(), "1.1.0");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_version_in_the_app_counts_as_seen() {
        let c = Carried { id: "anon".into(), version: "1.2.0".into(), ..Carried::default() };
        let looked = with(Looked::default(), std::slice::from_ref(&c));
        assert_eq!(looked.plugins.get("anon").map(|o| o.version.as_str()), Some("1.2.0"));
    }
}
