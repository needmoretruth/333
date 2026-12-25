//! What the command says: sentences for a person at a terminal, or with `--lines`
//! one `key value` line each, which a window says in its own language.

use std::path::Path;

/// What went wrong: a word a window knows, and what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Trouble {
    code: &'static str,
    about: String,
}

/// Each word and its sentence, `{}` for what it is about.
const TROUBLES: &[(&str, &str)] = &[
    ("no-name", "There is no name in this folder yet. Without the internet: 333-nano --offline enter. With it: 333-nano enter"),
    ("no-network", "This node has not joined a network yet. Try again once it has."),
    ("no-file", "There is no file at {}."),
    ("folder", "{} is a folder. Give a file."),
    ("files", "{}"),
    ("nano", "{}"),
    ("not-agreed", "Nothing was done."),
    ("node-off", "The node is off: 333-nano start, then try again."),
    ("elsewhere", "The keys of {} are not on this computer, so it cannot sign here. Sign on the computer that has them."),
    ("ended", "{} was ended for good, and nothing can be signed for it."),
    ("not-offline", "Prayers are made ahead only in a folder kept without the internet: 333-nano --offline enter makes one."),
    (
        "for-the-other",
        "This file is for the other computer: one with the internet makes requests and takes prayers and answers, one without it answers requests.",
    ),
    (
        "ask-there",
        "This folder is kept without the internet and has the keys itself: 333-nano rotate, move and retire work here, and 333-nano offline prayers writes what the other computer needs.",
    ),
    ("not-here", "{} is not on this computer."),
    ("other-network", "This file is of another network."),
    ("other-name", "This request is about another name. This computer signs for {}."),
    ("other", "{} is not a file of 333."),
    ("newer", "A newer 333 made this file. Update 333 on this computer first."),
    ("broken", "{} is damaged or was cut off. Copy it again."),
    ("forged", "Do not trust {}: its signature is not of the name it says."),
    (
        "leaked",
        "Nothing was signed. The request proves that something else was signed with the backup of {}, and not on this computer. Somebody else has your backup. They can move or end the name as you can.",
    ),
    ("false", "Nothing was signed. The request says that the key of {} was changed more often than it proves. The computer that made it may be broken into."),
    ("clock", "The clock of the computer that made this file is ahead: it says it was made on {date}. Set that clock right and make the file again."),
    ("over", "The prayers in this file ended on {date}. Make a new one on the computer without the internet."),
    ("again", "This file was taken in already."),
    ("older", "A newer file for {} is already here."),
    ("old-key", "These prayers are of a key {} no longer has. Make new ones on the computer without the internet."),
    ("moved", "{} goes by another name now, so these prayers are of no use. Make new ones on the computer without the internet."),
    ("bad", "No node takes the prayers in this file. Make new ones on the computer without the internet."),
    ("refused", "The node did not take what the backup signed. Is the clock of the other computer right?"),
];

impl Trouble {
    pub(crate) fn new(code: &'static str, about: impl std::fmt::Display) -> Self {
        Self { code, about: about.to_string().replace(['\n', '\r'], " ") }
    }

    /// A file or folder that could not be read or written.
    pub(crate) fn files(path: &Path, e: &std::io::Error) -> Self {
        Self::new("files", format!("{}: {e}", path.display()))
    }

    pub(crate) fn is(&self, code: &str) -> bool {
        self.code == code
    }

    /// The line a window reads.
    pub(crate) fn line(&self) -> String {
        format!("trouble {} {}", self.code, self.about).trim_end().to_string()
    }

    pub(crate) fn sentence(&self) -> String {
        let said = TROUBLES.iter().find(|(c, _)| *c == self.code).map_or(self.code, |(_, s)| s);
        said.replace("{date}", &moment(&self.about)).replace("{}", &self.about)
    }
}

/// What was done or seen, a `key value` at a time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Said {
    lines: Vec<(&'static str, String)>,
    fault: Option<Trouble>,
}

impl Said {
    pub(crate) fn one(key: &'static str, value: impl std::fmt::Display) -> Self {
        Self::default().with(key, value)
    }

    pub(crate) fn with(mut self, key: &'static str, value: impl std::fmt::Display) -> Self {
        self.push(key, value);
        self
    }

    pub(crate) fn push(&mut self, key: &'static str, value: impl std::fmt::Display) {
        self.lines.push((key, value.to_string().replace(['\n', '\r'], " ")));
    }

    /// Why nothing can be done with what was seen.
    pub(crate) fn trouble(&mut self, t: Trouble) {
        self.fault = Some(t);
    }

    pub(crate) fn fault(&self) -> Option<Trouble> {
        self.fault.clone()
    }

    pub(crate) fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str())
    }

    pub(crate) fn lines(&self) -> String {
        let mut out: String = self.lines.iter().map(|(k, v)| format!("{} \n", format!("{k} {v}").trim_end())).collect();
        out = out.replace(" \n", "\n");
        if let Some(t) = &self.fault {
            out.push_str(&t.line());
            out.push('\n');
        }
        out
    }

    /// The same for a person at a terminal.
    pub(crate) fn sentences(&self) -> String {
        let get = |k| self.get(k).unwrap_or_default();
        let name = get("name");
        let mut out: Vec<String> = Vec::new();
        for (k, v) in &self.lines {
            match *k {
                "signed" => out.push(format!("Signed as {name}: {v}\nSend it with the file. Anybody checks it: 333-nano offline check {v}")),
                "prayers" => out.push(self.prayers(v)),
                "answer" => out.push(format!("Answer: {v}\nPut it into the 333 of the computer with the internet: 333-nano offline open {v}")),
                "request" => out.push(format!("Request: {v}\nTake it to the computer that has the backup: 333-nano offline open {v}. Then bring its answer back.")),
                "left" if get("answered").is_empty() => out.push(format!("This node no longer prays for {v}. Other copies of its file still can until they end.")),
                "answered" => out.push(format!("Done: {}.", wish(v))),
                "node" if v == "off" => out.push("The node is off. It takes this in when it starts: 333-nano start".into()),
                "module" if v == "missing" => out.push("The node needs the module for it: 333-nano module add offline".into()),
                "ended" => out.push(format!("{v} was ended for good. Nobody prays or signs under it any more.")),
                "own" => out.push("This computer can no longer sign for its name. Once the backup is safe on the other computer, take it off this one: 333-nano backup keep none".into()),
                "offline" => out.push(match v.split_once(' ') {
                    _ if v.is_empty() => "This folder is kept without the internet. No prayers were made here yet: 333-nano offline prayers".into(),
                    Some(_) => "This folder is kept without the internet. The name changed since the last prayers were made here, so make new ones: 333-nano offline prayers".into(),
                    None => format!("This folder is kept without the internet. The last prayers made here end on {}.", moment(v)),
                }),
                _ => {}
            }
        }
        match get("kind") {
            "signature" => out.push(self.signature()),
            "request" => out.push(self.request()),
            "answer" => out.push(format!("An answer to: {}.", wish(get("wish")))),
            "file" => out.push(format!("{} is no file 333 made. To sign it as your name: 333-nano offline sign {}", get("path"), get("path"))),
            _ => {}
        }
        if let Some(until) = self.get("until") {
            out.push(format!(
                "Its prayers go from {} to {}. Whoever has a copy of the file can say them until then, and nothing else.",
                moment(get("from")),
                moment(until)
            ));
        }
        if out.is_empty() {
            out.push("This node prays for no name from a file.".into());
        }
        out.join("\n") + "\n"
    }

    /// `prayers PATH`, `prayers NAME STATE UNTIL` or `prayers NAME MADE UNTIL`.
    fn prayers(&self, v: &str) -> String {
        let w: Vec<&str> = v.split(' ').collect();
        let [name, now, until] = w.as_slice() else {
            return format!("Prayers: {v}\nPut the file into the 333 of a computer with the internet: 333-nano offline open {v}");
        };
        let until = moment(until);
        match *now {
            "praying" => format!("Prays for {name} until {until}."),
            "waiting" => format!("Will pray for {name} until {until}, from the next round it can."),
            "over" => format!("The prayers for {name} ended on {until}. Bring a new file."),
            "ahead" => format!("The prayers for {name} have not begun: is this computer's clock right?"),
            "key" => format!("The prayers for {name} are of a key it no longer has. Bring a new file."),
            "moved" => format!("{name} goes by another name now. Bring a new file."),
            "ended" => format!("{name} was ended for good."),
            "off" => format!("Prays for {name} until {until} once the node and its module offline are on."),
            made => format!("Prayers for {name}, made on {}, until {until}.", moment(made)),
        }
    }

    fn signature(&self) -> String {
        let get = |k| self.get(k).unwrap_or_default();
        let (name, called) = (get("name"), get("called"));
        let mut out = vec![match get("file") {
            "same" => format!("{name} signed this file, and it is still the same: {}", get("path")),
            "changed" => format!("NOT the file {name} signed: {} was changed, or is another file.", get("path")),
            _ => format!("{name} signed a file called {called}. Give that file too: 333-nano offline check SIGNATURE FILE"),
        }];
        out.push(format!("By the signer's clock: {}.", moment(get("made"))));
        out.push(match (get("known"), get("key"), self.get("moved")) {
            ("offline" | "off", ..) => "Whether this name still has the key it signed with, only a running node can say.".into(),
            ("other-network", ..) => "The name is of another network than this computer's.".into(),
            ("unknown", ..) => "This node does not know the name.".into(),
            (_, _, Some(new)) => format!("The name goes by {new} now."),
            (_, "ended", _) => "The name was ended for good since then or before.".into(),
            (_, "changed", _) => "The name has another key now: whoever got the old one can still sign with it.".into(),
            ("believer", ..) => "This node knows the name as a believer, with the same key.".into(),
            _ => "This node knows the name, with the same key.".into(),
        });
        out.join("\n")
    }

    fn request(&self) -> String {
        let get = |k| self.get(k).unwrap_or_default();
        let mut out = vec![format!("The other computer asks: {}\nName: {}\nThis computer's clock: {}", wish(get("wish")), get("name"), moment(get("today")))];
        match self.get("clock") {
            Some("behind") => out.push(format!(
                "The request was made later than that, on {}. One of the two clocks is wrong: with a wrong date here, the prayers are of the wrong days.",
                moment(get("made"))
            )),
            Some(_) => out.push(format!("The request was made on {}.", moment(get("made")))),
            None => {}
        }
        match get("act") {
            "again" => out.push("It was answered already. The answer is written again, and nothing new is signed.".into()),
            "behind" => out.push("The other computer has not taken in your last answer yet. That one is written again, and nothing new is signed.".into()),
            _ => {}
        }
        out.join("\n")
    }

    /// The names the lines `prayers NAME ...` speak of.
    #[cfg(test)]
    pub(crate) fn names(&self) -> Vec<&str> {
        self.lines.iter().filter(|(k, _)| *k == "prayers").filter_map(|(_, v)| v.split(' ').next()).collect()
    }
}

fn wish(word: &str) -> &'static str {
    match word {
        "bring" => "keep this name's keys here from now on, with a new key",
        "prayers" => "new prayers",
        "key" => "a new key for the name",
        "move" => "a new name",
        "end" => "end the name for good",
        _ => "something a newer 333 knows",
    }
}

/// The day of a time (UTC), as `2026-12-25`.
pub(crate) fn day(seconds: u64) -> String {
    // Days since 1970 to a date of the Gregorian calendar, by eras of 400 years that
    // begin on 1 March.
    let days = seconds / 86_400 + 719_468;
    let (era, doe) = (days / 146_097, days % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{month:02}-{:02}", yoe + era * 400 + u64::from(month <= 2), doy - (153 * mp + 2) / 5 + 1)
}

/// A time written in seconds, for a person.
fn moment(seconds: &str) -> String {
    let Ok(s) = seconds.trim().parse::<u64>() else { return seconds.to_string() };
    format!("{} {:02}:{:02} UTC", day(s), s % 86_400 / 3600, s % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_the_calendars() {
        assert_eq!((day(0), day(951_782_400), day(1_798_156_800)), ("1970-01-01".into(), "2000-02-29".into(), "2026-12-25".into()));
        assert_eq!(moment("1798156860"), "2026-12-25 00:01 UTC");
    }

    #[test]
    fn a_line_holds_no_other() {
        let said = Said::one("called", "a\ntrouble forged").with("empty", "");
        assert_eq!(said.lines(), "called a trouble forged\nempty\n");
        assert_eq!(Trouble::new("files", "a\nb").line(), "trouble files a b");
    }
}
