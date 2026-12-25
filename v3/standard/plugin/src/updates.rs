//! What the last look for newer versions of a home's plugins found. `333-mod-update`
//! looks and writes it; the window, a notice and the nano's commands read it.
//!
//! ```text
//! <home>/plugins/updates.toml   what the last look found
//! <home>/plugins/told.toml      the version of each plugin its user was told of
//! ```

use crate::manifest::{Manifest, Text};
use crate::store::{Entry, List, Opened, Store, read};
use n333_modkit::OFFICIAL_KEY;
use n333_modkit::manifest::newer;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;

/// How often newer versions are looked for, unless its user says otherwise.
pub const MINUTES: u64 = 333;

/// What the user set for looking by itself (the module `update`'s settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// Whether newer versions of the app are looked for (`app no`).
    pub app: bool,
    /// Whether newer versions of the plugins are (`plugins no`).
    pub plugins: bool,
    /// Minutes from one look to the next (`minutes N`).
    pub minutes: u64,
    /// Whether a newer app installs itself (`auto yes`).
    pub app_auto: bool,
    /// Whether newer plugins do (`plugins-auto yes`).
    pub plugins_auto: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Self::of(|_| None)
    }
}

impl Rule {
    /// The rule of the settings `get` reads by their name. A home of 0.333.7 and before
    /// may have `every HOURS`: it holds until `minutes` is set.
    #[must_use]
    pub fn of(get: impl Fn(&str) -> Option<String>) -> Self {
        let number = |k: &str, most: u64| get(k).and_then(|v| v.trim().parse::<u64>().ok()).filter(|n| (1..=most).contains(n));
        let is = |k: &str, v: &str| get(k).is_some_and(|w| w.trim() == v);
        Self {
            app: !is("app", "no"),
            plugins: !is("plugins", "no"),
            minutes: number("minutes", 43_200).or_else(|| number("every", 720).map(|h| h * 60)).unwrap_or(MINUTES),
            app_auto: is("auto", "yes"),
            plugins_auto: is("plugins-auto", "yes"),
        }
    }

    /// The rule of the home `home`, from its settings.
    #[must_use]
    pub fn load(home: &std::path::Path) -> Self {
        let text = std::fs::read_to_string(home.join("settings")).unwrap_or_default();
        Self::of(|k| text.lines().find_map(|l| l.strip_prefix("mod.update.")?.strip_prefix(k)?.strip_prefix(' ')).map(str::to_string))
    }
}

/// What went wrong: a word and what it is about.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trouble {
    /// `offline`, `held`, `download`, `unsigned`, `key`, `changed`, `none`.
    pub code: String,
    /// What it is about.
    #[serde(default)]
    pub about: String,
}

/// What the last look said of one plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct One {
    /// The newest version there is, whether or not it is newer than the one here.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// The bytes of its file.
    #[serde(default)]
    pub size: u64,
    /// Why the look got no answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    /// The version that installed itself last, for a user who chose that.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub done: String,
}

/// What the last look found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Looked {
    /// When it last asked, whatever came of it (Unix seconds); 0 for never.
    #[serde(default)]
    pub tried: u64,
    /// When it last got every answer it asked for; 0 for never.
    #[serde(default)]
    pub checked: u64,
    /// Why the last look got no answer at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    /// Each plugin, by its id.
    #[serde(default, rename = "plugin")]
    pub plugins: BTreeMap<String, One>,
}

const FILE: &str = "updates.toml";
const TOLD: &str = "told.toml";

impl Looked {
    /// What the home of `store` has.
    #[must_use]
    pub fn load(store: &Store) -> Self {
        read(&store.dir.join(FILE))
    }

    /// Saves it, whole or not at all.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn save(&self, store: &Store) -> io::Result<()> {
        store.write(FILE, toml::to_string(self))
    }

    /// The version of `id` newer than `here`, if the look found one.
    #[must_use]
    pub fn newer_than(&self, id: &str, here: &str) -> Option<&One> {
        self.plugins.get(id).filter(|o| newer(&o.version, here))
    }
}

/// Where the newer versions of an installed plugin come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// needmoretruth made it: the signed list of 333's release, read whole and compared here.
    Release,
    /// Its maker's own address.
    Site(String),
    /// Only a file its user is given.
    File,
    /// The folder it is being made in.
    Folder,
}

/// Where the newer versions of `entry` come from, when it says `said`.
#[must_use]
pub fn source(entry: &Entry, said: &Manifest) -> Source {
    if entry.making.is_some() {
        Source::Folder
    } else if entry.key.is_some() && entry.key.as_deref() == OFFICIAL_KEY {
        Source::Release
    } else if entry.key.is_some() && !said.updates.is_empty() {
        Source::Site(said.updates.clone())
    } else {
        Source::File
    }
}

/// A newer version of a plugin that is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct New {
    /// The plugin's id.
    pub id: String,
    /// Its name.
    pub name: Text,
    /// The version here.
    pub here: String,
    /// The newer one.
    pub version: String,
    /// The bytes of its file.
    pub size: u64,
}

fn each<'a>(store: &'a Store, list: &'a List) -> impl Iterator<Item = (&'a Entry, Manifest)> + 'a {
    list.plugins.iter().filter(|e| e.on && e.making.is_none()).filter_map(|e| Some((e, Opened::read(&store.open(&e.id)).ok()?.manifest)))
}

/// The newer versions `looked` has for the plugins of `store` that are on, without
/// those their user put off.
#[must_use]
pub fn news(store: &Store, looked: &Looked) -> Vec<New> {
    let list = store.list();
    let one = |(e, m): (&Entry, Manifest)| {
        let o = looked.newer_than(&e.id, &m.version).filter(|o| e.later.as_ref() != Some(&o.version))?;
        Some(New { id: e.id.clone(), name: m.name, here: m.version, version: o.version.clone(), size: o.size })
    };
    each(store, &list).filter_map(one).collect()
}

/// What the user of `store` was not told of yet: the versions that are out, and those
/// that installed themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Untold {
    /// Newer versions.
    pub out: Vec<New>,
    /// Versions that are here now: a name and a version each.
    pub done: Vec<(String, Text, String)>,
}

impl Untold {
    /// What it is now.
    #[must_use]
    pub fn of(store: &Store) -> Self {
        let (told, looked): (BTreeMap<String, String>, Looked) = (read(&store.dir.join(TOLD)), Looked::load(store));
        let new = |id: &String, v: &String| told.get(id) != Some(v);
        let list = store.list();
        let done = each(store, &list).filter_map(|(e, m)| {
            let v = &looked.plugins.get(&e.id)?.done;
            (*v == m.version && new(&e.id, v)).then(|| (e.id.clone(), m.name.clone(), v.clone()))
        });
        Self { out: news(store, &looked).into_iter().filter(|n| new(&n.id, &n.version)).collect(), done: done.collect() }
    }

    /// Whether there is nothing to tell.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.out.is_empty() && self.done.is_empty()
    }

    /// Takes all of it as told, so that no version is told of twice.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn told(&self, store: &Store) -> io::Result<()> {
        let mut told: BTreeMap<String, String> = read(&store.dir.join(TOLD));
        told.extend(self.out.iter().map(|n| (n.id.clone(), n.version.clone())));
        told.extend(self.done.iter().map(|(id, _, v)| (id.clone(), v.clone())));
        store.write(TOLD, toml::to_string(&told))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_told_of_once_and_not_when_it_was_put_off() {
        let dir = std::env::temp_dir().join(format!("333-plugin-updates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::of(&dir);
        for id in ["a", "b", "c"] {
            std::fs::create_dir_all(store.open(id)).unwrap();
            std::fs::write(store.open(id).join("plugin.toml"), format!("format = 1\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"")).unwrap();
        }
        let e = |id: &str, on| Entry { id: id.into(), on, ..Entry::default() };
        let mut list = List { plugins: vec![e("a", true), e("b", true), e("c", false)], ..List::default() };
        store.save_list(&list).unwrap();
        let one = |v: &str| One { version: v.into(), ..One::default() };
        let mut looked = Looked { plugins: ["a", "b", "c"].map(|i| (i.into(), one("1.1.0"))).into(), ..Looked::default() };
        looked.save(&store).unwrap();
        assert_eq!(Looked::load(&store), looked);
        let ids = |s: &Store| Untold::of(s).out.into_iter().map(|n| n.id).collect::<Vec<_>>();
        assert_eq!(ids(&store), ["a", "b"], "one that is off is not told of");
        list.plugins.first_mut().unwrap().later = Some("1.1.0".into());
        store.save_list(&list).unwrap();
        assert_eq!(ids(&store), ["b"]);
        Untold::of(&store).told(&store).unwrap();
        assert!(Untold::of(&store).is_empty());
        looked.plugins.extend([("a".into(), one("1.2.0")), ("b".into(), One { done: "1.0.0".into(), ..one("1.0.0") })]);
        looked.save(&store).unwrap();
        let u = Untold::of(&store);
        assert_eq!((u.out.len(), u.done.len()), (1, 1), "a later version is told of again, and one that installed itself");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_home_that_said_hours_keeps_them_until_it_says_minutes() {
        let of = |all: &'static [(&str, &str)]| Rule::of(|k| all.iter().find(|(n, _)| *n == k).map(|(_, v)| (*v).to_string()));
        let usual = of(&[]);
        assert_eq!((usual.app, usual.plugins, usual.minutes, usual.app_auto, usual.plugins_auto), (true, true, 333, false, false));
        assert_eq!(of(&[("every", "24")]).minutes, 1440);
        assert_eq!(of(&[("every", "24"), ("minutes", "5")]).minutes, 5);
        assert_eq!((of(&[("every", "0")]).minutes, of(&[("minutes", "x")]).minutes), (333, 333));
        assert!(!of(&[("app", "no")]).app && of(&[("app", "no")]).plugins && of(&[("plugins-auto", "yes")]).plugins_auto);
    }

    #[test]
    fn a_plugin_is_updated_from_its_maker_only() {
        let site = Manifest { updates: "https://a.org/a.txt".into(), ..Manifest::default() };
        let signed = |k: Option<&str>| Entry { key: k.map(str::to_string), ..Entry::default() };
        assert_eq!(source(&signed(Some("333key:1:aa")), &site), Source::Site(site.updates.clone()));
        assert_eq!(source(&signed(None), &site), Source::File, "nobody could say who signed the next one");
        assert_eq!(source(&signed(Some("333key:1:aa")), &Manifest::default()), Source::File);
        assert_eq!(source(&signed(OFFICIAL_KEY), &site), Source::Release);
        assert_eq!(source(&Entry { making: Some("/x".into()), ..signed(OFFICIAL_KEY) }, &site), Source::Folder);
    }
}
