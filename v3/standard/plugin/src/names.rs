//! What a plugin can name in the app: its settings, and the features it can take
//! away. The manual for makers is written from these lists, so a name that is
//! here is in the manual and the other way round.

/// What a setting can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Values {
    /// `on` or `off`.
    Switch,
    /// One of these words.
    Words(&'static [&'static str]),
    /// A whole number from the first to the second.
    Number(u64, u64),
}

/// A setting a plugin can give a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    /// Its name in `plugin.toml`.
    pub name: &'static str,
    /// What it can be.
    pub values: Values,
    /// What the app has when nobody chose.
    pub default: &'static str,
    /// A value the user is asked about on its own before a plugin may give it:
    /// it shows others more of them, or takes a protection away.
    pub asks: Option<&'static str>,
    /// What it does, for the manual of makers.
    pub about: &'static str,
}

const fn switch(name: &'static str, default: &'static str, about: &'static str) -> Setting {
    Setting { name, values: Values::Switch, default, asks: None, about }
}

/// The names of the settings the app reads itself.
pub const CONNECTION: &str = "connection";
/// See [`CONNECTION`].
pub const KILL_SWITCH: &str = "kill-switch";
/// See [`CONNECTION`].
pub const THEME: &str = "theme";
/// See [`CONNECTION`].
pub const LANGUAGE: &str = "language";
/// The message the node says beside its name (spec/stable.md 11).
pub const MESSAGE: &str = "tag.message";

/// Every setting a plugin can give a value.
pub const SETTINGS: [Setting; 26] = [
    Setting {
        name: CONNECTION,
        values: Values::Words(&["direct", "tor"]),
        default: "direct",
        asks: Some("direct"),
        about: "How the node connects. With `tor` other nodes do not see this computer's IP address. A node a plugin moved to Tor stays on Tor when the plugin is switched off; `direct` is asked of the user on its own.",
    },
    Setting {
        name: KILL_SWITCH,
        values: Values::Switch,
        default: "on",
        asks: Some("off"),
        about: "On, nothing leaves this computer while Tor or the VPN is gone. `off` is asked of the user on its own.",
    },
    Setting {
        name: "encrypt",
        values: Values::Words(&["on", "only", "off"]),
        default: "on",
        asks: Some("off"),
        about: "Encrypted connections: `on` where the other node can, `only` refuses the rest. `off` is asked of the user on its own.",
    },
    Setting { name: THEME, values: Values::Words(&["system", "light", "dark"]), default: "system", asks: None, about: "Light or dark, or as the desktop is." },
    Setting {
        name: LANGUAGE,
        values: Values::Words(&[]),
        default: "",
        asks: None,
        about: "The language of the window by its code: `en`, `ko`, or one a `words` module adds.",
    },
    Setting {
        name: MESSAGE,
        values: Values::Words(&[]),
        default: "",
        asks: None,
        about: "The message beside the node's name: a code of the word list in upper case, such as `FREEDOM`. Everybody sees it. One the user chose stays.",
    },
    switch("expert", "off", "The expert screen in the settings."),
    Setting { name: "prayers", values: Values::Words(&["all", "mine"]), default: "all", asks: None, about: "Whose prayers the first screen shows." },
    Setting { name: "neighbours", values: Values::Number(1, 64), default: "8", asks: None, about: "How many nodes this one stays connected to." },
    Setting { name: "watch", values: Values::Number(100, 100_000), default: "3000", asks: None, about: "How many names this node recognises prayers of." },
    Setting {
        name: "history",
        values: Values::Number(0, 100_000),
        default: "333",
        asks: None,
        about: "How many past rounds of prayers the node keeps and hands to others.",
    },
    switch("nearby", "on", "Look for nodes on the same network at home."),
    switch("mainline-dht", "on", "Find other nodes over the public BitTorrent DHT."),
    switch("default-sources", "on", "Use the meeting points and entry nodes that come with 333."),
    switch("serve", "on", "Hand recent records to nodes that archive them."),
    switch("push", "on", "Send this node's own prayers out."),
    switch("relay", "on", "Pass others' prayers on."),
    switch("lookups", "on", "Answer other nodes that look for someone."),
    switch("module.update", "on", "Tell of new versions of the app."),
    switch("module.archive", "off", "Keep the records of every believer."),
    Setting {
        name: "module.archive.mode",
        values: Values::Words(&["half", "full"]),
        default: "half",
        asks: None,
        about: "A summary of each round, or every prayer of it.",
    },
    switch("module.share", "off", "Keep a whole copy of 333 to hand on."),
    switch("module.mail", "off", "Write and receive letters, and hold other people's locked ones."),
    switch("module.offline", "off", "Pray for a name with the files a computer without the internet made."),
    switch("module.esp32", "off", "Run a believer on an ESP32 board."),
    switch("module.meet", "off", "Be a meeting point for new nodes."),
];

/// The official modules a plugin can switch, by the name after `module.`.
pub fn modules() -> impl Iterator<Item = &'static str> {
    SETTINGS.iter().filter_map(|s| s.name.strip_prefix("module.")).filter(|m| !m.contains('.'))
}

/// The setting called `name`.
#[must_use]
pub fn setting(name: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.name == name)
}

/// Whether `value` is one `name` can have.
#[must_use]
pub fn fits(name: &str, value: &str) -> bool {
    let Some(s) = setting(name) else { return false };
    match s.values {
        Values::Switch => value == "on" || value == "off",
        Values::Words([]) if name == MESSAGE => !value.is_empty() && value.len() <= 32 && value.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()),
        // A language: whether there is one is seen where it is used.
        Values::Words([]) => !value.is_empty() && value.len() <= 16 && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        Values::Words(words) => words.contains(&value),
        Values::Number(low, high) => value.parse::<u64>().is_ok_and(|n| (low..=high).contains(&n)),
    }
}

/// A feature the app comes with that a plugin can take away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    /// Its name in `plugin.toml`.
    pub name: &'static str,
    /// The module of the node that does its work, which is not started while the
    /// feature is away.
    pub module: Option<&'static str>,
    /// What goes with it, for the manual of makers.
    pub about: &'static str,
    /// Whether it is away until its user, or a plugin that keeps it, has it.
    pub apart: bool,
}

const fn feature(name: &'static str, module: Option<&'static str>, about: &'static str) -> Feature {
    Feature { name, module, about, apart: false }
}

/// Every feature a plugin can take away, and those it can bring.
pub const FEATURES: [Feature; 14] = [
    feature("update", Some("update"), "Looking for new versions of the app, and the page and the notices about them."),
    feature("share", Some("share"), "Exporting the app as files, and keeping a whole copy to hand on."),
    Feature {
        apart: true,
        ..feature(
            "letters",
            Some("mail"),
            "Letters with other believers, and what is written to everyone. Away until a plugin keeps it; `module.mail` starts it.",
        )
    },
    feature("offline", Some("offline"), "Signing files, and names whose keys are on a computer without the internet."),
    feature("scripture", None, "Reading the Scripture and the writings in the app."),
    feature("archive", Some("archive"), "Keeping the records of every believer."),
    feature("esp32", Some("esp32"), "Running a believer on an ESP32 board."),
    feature("meeting-point", Some("meet"), "Being a meeting point for new nodes."),
    feature("expert", None, "The expert screen in the settings."),
    feature("believers", None, "The page of the believers and their names."),
    feature("tags", None, "Showing an affiliation and a message beside the name; the node says none while this is away."),
    feature("manual", None, "The manual of the app. Pages plugins bring go with it."),
    feature("picture", None, "The moving picture of the first screen; the figures stay."),
    feature("maker", None, "Who made the app, with a link, at the end of the settings."),
];

/// The feature called `name`.
#[must_use]
pub fn feature_of(name: &str) -> Option<&'static Feature> {
    FEATURES.iter().find(|f| f.name == name)
}

/// Where a plugin's own screen can be.
pub const PLACES: [(&str, &str); 4] = [
    ("page", "A page of its own, with its name among the ways at the top of the window."),
    ("settings", "A section of the settings page."),
    ("home", "Lines under the first screen."),
    ("expert", "A section of the expert screen."),
];

/// What a plugin's button can open, by the word after `open:`.
pub const DOORS: [(&str, &str); 6] = [
    ("home", "the first screen"),
    ("name", "this node's name"),
    ("believers", "the believers"),
    ("connection", "how the node connects"),
    ("settings", "the settings"),
    ("manual", "the manual"),
];

/// What the app knows that a screen or a program can show, by its name in `{ }`.
pub const FACTS: [(&str, &str); 17] = [
    ("believers", "how many believers there are, as a number"),
    ("praying", "how many nodes prayed in this round"),
    ("taken", "how many nodes took this node's prayer of this round"),
    ("name", "this node's name"),
    ("round", "the number of the round now"),
    ("next", "when the next round begins and the node prays again, in seconds since 1970 as `now()` says them"),
    ("round-seconds", "how many seconds a round lasts, such as `19980`"),
    ("connection", "how the node connects: `direct`, `tor`, `vpn` or `held` (nowhere until the user chooses)"),
    ("connected", "`yes` while other nodes answer, else `no`"),
    ("node", "`running`, `starting`, `stopped` or `failed`"),
    ("neighbours", "how many nodes this one is connected to"),
    ("encrypted", "how many of those connections are encrypted"),
    ("version", "the version of the app"),
    ("language", "the language of the window, by its code"),
    ("theme", "`light` or `dark`, as the window is drawn now"),
    ("zone", "how many seconds this computer's clock is ahead of UTC, such as `32400`"),
    ("system", "`linux`, `windows` or `macos`"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_takes_its_own_default() {
        for s in SETTINGS {
            assert!(s.default.is_empty() || fits(s.name, s.default), "{}", s.name);
            if let Some(v) = s.asks {
                assert!(fits(s.name, v) && s.default != v || s.name == CONNECTION, "{}", s.name);
            }
        }
        assert!(!fits("connection", "vpn") && !fits("neighbours", "0") && !fits("neighbours", "many") && !fits("listen", "0.0.0.0:1"));
        assert!(fits("language", "ja") && !fits("language", "../x"));
        assert!(fits(MESSAGE, "FREEDOM") && !fits(MESSAGE, "freedom") && !fits(MESSAGE, ""));
    }

    #[test]
    fn a_feature_with_a_module_names_a_setting_that_starts_it() {
        for f in FEATURES {
            if let Some(m) = f.module {
                assert!(setting(&format!("module.{m}")).is_some(), "{}", f.name);
            }
        }
    }
}
