//! Whose value a setting has. What the user chose by hand wins over every
//! plugin, whenever they chose it; then the plugin highest in the list; then what
//! was there before any plugin came. A plugin that goes takes only its own values
//! with it.
//!
//! Which values are the user's is seen, not asked: the record keeps what a
//! plugin put in each setting, and a setting that says something else since was
//! changed by its user, in the window, on the command line or in the file.

use crate::names::{self, CONNECTION, KILL_SWITCH, LANGUAGE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The settings of a home by their names ([`names::SETTINGS`]).
pub type Values = BTreeMap<String, String>;

/// A value a plugin gives a setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    /// The setting.
    pub name: String,
    /// The value.
    pub value: String,
    /// The module that gives it (`plugin/module`).
    pub by: String,
    /// Whether it is given over what the user had set before the plugin came: a
    /// feature that goes away, or a value the user was asked about.
    pub over: bool,
}

/// What a plugin put in a setting, and what goes back when it goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// What was there before.
    pub before: String,
    /// What was put there.
    pub put: String,
    /// The module that did.
    pub by: String,
}

/// What came of every setting a plugin touched.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// By the setting's name.
    #[serde(default)]
    pub held: BTreeMap<String, Held>,
    /// The settings the user changed by hand while a plugin wanted them its way.
    #[serde(default)]
    pub hand: BTreeSet<String>,
    /// What programs gave settings while they ran, by their path.
    #[serde(default)]
    pub said: BTreeMap<String, Values>,
}

/// Whether a value stays when the plugin that gave it goes: a node that went
/// through Tor is not taken off it by a switch that says nothing of it, nor is
/// its kill switch turned off.
#[must_use]
pub fn stays(name: &str, value: &str) -> bool {
    (name == CONNECTION && value == "tor") || (name == KILL_SWITCH && value == "on")
}

fn default_of(name: &str) -> &'static str {
    names::setting(name).map_or("", |s| s.default)
}

impl Record {
    /// Sees what the user changed by hand since the last look: a setting that no
    /// longer says what a plugin put there. Whether anything was.
    pub fn look(&mut self, now: &Values) -> bool {
        let changed: Vec<String> = self.held.iter().filter(|(name, h)| now.get(*name).is_some_and(|v| *v != h.put)).map(|(n, _)| n.clone()).collect();
        for name in &changed {
            self.held.remove(name);
            self.hand.insert(name.clone());
        }
        !changed.is_empty()
    }

    /// Lets a plugin's value have this setting again: the user chose that.
    pub fn give_back(&mut self, name: &str) {
        self.hand.remove(name);
    }

    /// What to change so that every setting says what it should, given what the
    /// plugins want, the highest first. The record then says so.
    ///
    /// `chosen`: the settings whose value the user chose before any plugin came,
    /// where that shows (a value other than the app's own).
    pub fn settle(&mut self, now: &Values, wants: &[Want]) -> Vec<(String, String)> {
        self.look(now);
        let mut first: BTreeMap<&str, &Want> = BTreeMap::new();
        for w in wants {
            first.entry(w.name.as_str()).or_insert(w);
        }
        let mut out = Vec::new();
        for (name, w) in &first {
            let Some(there) = now.get(*name) else { continue };
            if self.hand.contains(*name) {
                continue;
            }
            let held = self.held.get(*name);
            // What the user had set before: theirs, unless this goes over it.
            // The language is the desktop's, so its value does not show a choice.
            let own = held.is_none() && !w.over && there != &w.value && *name != LANGUAGE && there != default_of(name);
            if own {
                self.hand.insert((*name).to_string());
                continue;
            }
            let before = held.map_or_else(|| there.clone(), |h| h.before.clone());
            if *there != w.value {
                out.push(((*name).to_string(), w.value.clone()));
            }
            self.held.insert((*name).to_string(), Held { before, put: w.value.clone(), by: w.by.clone() });
        }
        let gone: Vec<String> = self.held.keys().filter(|n| !first.contains_key(n.as_str())).cloned().collect();
        for name in gone {
            if let Some(h) = self.held.remove(&name)
                && !stays(&name, &h.put)
                && now.get(&name) != Some(&h.before)
            {
                out.push((name, h.before));
            }
        }
        self.hand.retain(|n| first.contains_key(n.as_str()));
        out
    }

    /// Who decided the setting `name`: a module, or `None` for the user or the app.
    #[must_use]
    pub fn by(&self, name: &str) -> Option<&str> {
        self.held.get(name).map(|h| h.by.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(of: &[(&str, &str)]) -> Values {
        let mut v: Values = names::SETTINGS.iter().map(|s| (s.name.to_string(), s.default.to_string())).collect();
        v.extend(of.iter().map(|(k, x)| ((*k).to_string(), (*x).to_string())));
        v
    }

    fn want(name: &str, value: &str, by: &str) -> Want {
        Want { name: name.into(), value: value.into(), by: by.into(), over: false }
    }

    /// Settles and carries it out.
    fn go(r: &mut Record, v: &mut Values, wants: &[Want]) {
        for (k, x) in r.settle(v, wants) {
            v.insert(k, x);
        }
        assert!(r.clone().settle(v, wants).is_empty(), "settled once is settled");
    }

    fn at<'a>(v: &'a Values, name: &str) -> &'a str {
        v.get(name).map_or("", String::as_str)
    }

    #[test]
    fn a_plugin_that_goes_takes_only_its_own_values() {
        let (mut r, mut v) = (Record::default(), values(&[]));
        let (a, b) = (want("neighbours", "4", "a/x"), want("neighbours", "20", "b/x"));
        go(&mut r, &mut v, &[a.clone(), b.clone(), want("theme", "dark", "b/y")]);
        assert_eq!((at(&v, "neighbours"), at(&v, "theme"), r.by("neighbours")), ("4", "dark", Some("a/x")));
        go(&mut r, &mut v, &[b.clone(), want("theme", "dark", "b/y")]);
        assert_eq!(at(&v, "neighbours"), "20", "the next plugin's");
        go(&mut r, &mut v, &[]);
        assert_eq!((at(&v, "neighbours"), at(&v, "theme")), ("8", "system"), "as before any plugin");
        assert_eq!(r, Record::default());
    }

    #[test]
    fn a_message_is_given_where_there_is_none() {
        let says = [want(names::MESSAGE, "FREEDOM", "anon/says")];
        let (mut r, mut v) = (Record::default(), values(&[]));
        go(&mut r, &mut v, &says);
        assert_eq!(at(&v, names::MESSAGE), "FREEDOM");
        go(&mut r, &mut v, &[]);
        assert_eq!(at(&v, names::MESSAGE), "", "it goes with the plugin");
        let (mut r, mut v) = (Record::default(), values(&[(names::MESSAGE, "TRUTH")]));
        go(&mut r, &mut v, &says);
        assert_eq!(at(&v, names::MESSAGE), "TRUTH", "the one its user chose stays");
    }

    #[test]
    fn what_the_user_changed_by_hand_wins_and_stays() {
        let (mut r, mut v) = (Record::default(), values(&[("relay", "off")]));
        let all = [want("theme", "dark", "a/x"), want("relay", "on", "a/x")];
        go(&mut r, &mut v, &all);
        assert_eq!(at(&v, "relay"), "off", "set by hand before the plugin came");
        v.insert("theme".into(), "light".into());
        assert!(r.look(&v));
        go(&mut r, &mut v, &all);
        assert_eq!(at(&v, "theme"), "light");
        // Back to the very value the plugin wants: still the user's.
        v.insert("theme".into(), "dark".into());
        go(&mut r, &mut v, &all);
        go(&mut r, &mut v, &[]);
        assert_eq!((at(&v, "theme"), at(&v, "relay")), ("dark", "off"), "the brightness the user picked stays when the plugin goes");
        go(&mut r, &mut v, &all);
        r.give_back("theme");
        v.insert("theme".into(), "light".into());
        go(&mut r, &mut v, &[]);
        assert_eq!(at(&v, "theme"), "light");
    }

    #[test]
    fn a_node_on_tor_is_not_taken_off_it_by_a_switch() {
        let (mut r, mut v) = (Record::default(), values(&[]));
        go(&mut r, &mut v, &[want("connection", "tor", "a/x"), want("nearby", "off", "a/x")]);
        assert_eq!(at(&v, "connection"), "tor");
        go(&mut r, &mut v, &[]);
        assert_eq!((at(&v, "connection"), at(&v, "nearby")), ("tor", "on"));
        // The user goes direct by hand while the plugin is on: it is not undone.
        go(&mut r, &mut v, &[want("connection", "tor", "a/x")]);
        v.insert("connection".into(), "direct".into());
        go(&mut r, &mut v, &[want("connection", "tor", "a/x")]);
        assert_eq!(at(&v, "connection"), "direct");
    }

    #[test]
    fn a_feature_goes_away_over_what_was_on_and_comes_back_as_it_was() {
        let (mut r, mut v) = (Record::default(), values(&[("module.archive", "on")]));
        let away = Want { over: true, ..want("module.archive", "off", "light/less") };
        go(&mut r, &mut v, std::slice::from_ref(&away));
        assert_eq!(at(&v, "module.archive"), "off");
        go(&mut r, &mut v, &[]);
        assert_eq!(at(&v, "module.archive"), "on");
    }
}
