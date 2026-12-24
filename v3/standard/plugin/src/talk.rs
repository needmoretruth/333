//! What the window and a plugin's program say to each other: one JSON object a
//! line, the same for a program that runs shut in and for an ordinary one.

use crate::parts::Part;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a program hears.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Hear {
    /// It starts: what the app shows of the node, when it may read that.
    Start {
        /// By their names (`names::FACTS`).
        facts: BTreeMap<String, String>,
    },
    /// Something of that changed.
    Facts {
        /// All of them, as they are now.
        facts: BTreeMap<String, String>,
    },
    /// A button that says `tell:ID`, or a place of a drawing, was pressed.
    Press {
        /// Which.
        id: String,
    },
    /// A switch, a choice or a field of its own was changed.
    Change {
        /// Which.
        id: String,
        /// To what; a switch says `on` or `off`.
        value: String,
    },
    /// A drawing of its is shown at this size.
    Size {
        /// Which.
        id: String,
        /// In points.
        width: f32,
        /// In points.
        height: f32,
    },
    /// The time it asked to be told of came.
    Tick {
        /// Seconds since 1970.
        now: u64,
    },
    /// What it asked the internet for came, or why it did not.
    Fetched {
        /// Which, as it called it.
        id: String,
        /// The answer's number (200), 0 when there is none.
        status: u16,
        /// What came, as text.
        text: String,
        /// Why nothing came: `waiting` while the node has no way out, else in words.
        error: String,
    },
    /// What it asked its folder for.
    File {
        /// The file.
        name: String,
        /// What is in it, `null` when there is none.
        text: Option<String>,
    },
    /// The Tor circuits the node's connections take, and those the last ones took
    /// (`circuits`): when it starts and whenever they change; none while the node does
    /// not go through the app's Tor.
    Circuits {
        /// One for each connection.
        circuits: Vec<Circuit>,
    },
    /// Something it said could not be done.
    Refused {
        /// What it said (`do`).
        what: String,
        /// Why.
        why: String,
    },
    /// It is about to be ended.
    Stop,
}

/// The way one connection takes through Tor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Circuit {
    /// Whether it ends at an onion service, so that no exit is on it.
    pub onion: bool,
    /// The address of each Tor server on this side of it, the first first.
    pub hops: Vec<String>,
    /// Whether the connection is there now; else this is the way one took before. A
    /// node connects for seconds at a time.
    pub open: bool,
}

/// What a program says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Say {
    /// Shows these parts on one of its screens from now on.
    Show {
        /// The id of the screen module; when left out, every one that names it.
        #[serde(default)]
        screen: String,
        /// The parts.
        parts: Vec<Part>,
    },
    /// Draws on a `drawing` part, over what was there.
    Draw {
        /// Which.
        id: String,
        /// The pieces, the first at the back.
        items: Vec<Item>,
    },
    /// Gives a setting of the app a value, as the user would (`settings`).
    Set {
        /// The setting.
        name: String,
        /// The value.
        value: String,
    },
    /// Shows the system's own notice (`notice`).
    Notice {
        /// Its heading.
        title: String,
        /// Its words.
        #[serde(default)]
        text: String,
    },
    /// Asks a site it may read for something; it comes as `fetched`.
    Fetch {
        /// What to call it.
        id: String,
        /// Where: `https://`, or `http://` for a `near` address.
        url: String,
        /// What to send; without it, it only asks.
        #[serde(default)]
        body: Option<String>,
        /// What kind of thing that is.
        #[serde(default)]
        kind: Option<String>,
        /// More lines for the head of the request.
        #[serde(default)]
        headers: BTreeMap<String, String>,
    },
    /// Reads a file of its folder; it comes as `file`.
    Read {
        /// The file.
        name: String,
    },
    /// Keeps a file in its folder.
    Write {
        /// The file.
        name: String,
        /// What goes in it.
        text: String,
    },
    /// Leaves every Tor circuit for a new one (`circuits`).
    #[serde(rename = "new-circuits")]
    NewCircuits,
    /// Asks to hear `tick` this often, in milliseconds; 0 for no more.
    Tick {
        /// How often: at least 16.
        every: u32,
    },
    /// Says something to who makes the plugin.
    Log {
        /// What.
        text: String,
    },
}

/// Where words start from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    /// `x` is their left end.
    #[default]
    Left,
    /// `x` is their middle.
    Middle,
    /// `x` is their right end.
    Right,
}

/// A piece of a drawing. Places and sizes are in points from the drawing's top
/// left. A colour is `#rrggbb`, `#rrggbbaa`, or a name of the app's own colours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "draw", rename_all = "lowercase")]
pub enum Item {
    /// A filled box.
    Box {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Its colour.
        colour: String,
        /// How round its corners are; those of the look's cards when left out.
        #[serde(default)]
        round: Option<f32>,
    },
    /// A filled circle.
    Circle {
        /// Its middle.
        x: f32,
        /// See `x`.
        y: f32,
        /// Its radius.
        r: f32,
        /// Its colour.
        colour: String,
    },
    /// A line through points.
    Line {
        /// The points.
        points: Vec<[f32; 2]>,
        /// How thick.
        #[serde(default = "one")]
        width: f32,
        /// Its colour.
        colour: String,
    },
    /// A filled shape whose corners all point outwards.
    Shape {
        /// The corners, in order.
        points: Vec<[f32; 2]>,
        /// Its colour.
        colour: String,
    },
    /// Words.
    Words {
        /// Where they start, by `align`.
        x: f32,
        /// Their top.
        y: f32,
        /// What they say.
        text: String,
        /// How tall they are.
        #[serde(default = "fifteen")]
        size: f32,
        /// Their colour.
        colour: String,
        /// Where `x` is.
        #[serde(default)]
        align: Align,
        /// Set strong.
        #[serde(default)]
        bold: bool,
    },
    /// A picture of the plugin.
    Picture {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Its file.
        file: String,
    },
    /// A place that can be pressed: the program hears `press`.
    Press {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// What it is called.
        id: String,
        /// What it does, for who does not see it.
        #[serde(default)]
        about: String,
    },
}

const fn one() -> f32 {
    1.0
}

const fn fifteen() -> f32 {
    15.0
}

/// One line of the talk.
///
/// # Errors
/// Never for what this module defines.
pub fn line<T: Serialize>(what: &T) -> Result<String, String> {
    serde_json::to_string(what).map(|s| s + "\n").map_err(|e| e.to_string())
}

/// Reads a line of the talk.
///
/// # Errors
/// What is wrong with it, for who makes the plugin.
pub fn read<T: serde::de::DeserializeOwned>(line: &str) -> Result<T, String> {
    serde_json::from_str(line).map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_program_says_and_hears_plain_json() {
        let say: Say = read(r#"{"do":"show","parts":[{"part":"text","text":"hi"},{"part":"button","label":"Go","press":"tell:go"}]}"#).unwrap();
        assert!(matches!(say, Say::Show { ref screen, ref parts } if screen.is_empty() && parts.len() == 2));
        let draw: Say = read(r##"{"do":"draw","id":"c","items":[{"draw":"box","x":0,"y":0,"w":10,"h":10,"colour":"#ff0000"},{"draw":"words","x":1,"y":2,"text":"a","colour":"ink"}]}"##).unwrap();
        assert!(matches!(draw, Say::Draw { ref items, .. } if items.len() == 2));
        assert_eq!(line(&Hear::Press { id: "go".into() }).unwrap(), "{\"event\":\"press\",\"id\":\"go\"}\n");
        assert!(read::<Say>(r#"{"do":"erase"}"#).unwrap_err().contains("erase"));
    }
}
