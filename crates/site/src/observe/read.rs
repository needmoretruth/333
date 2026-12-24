//! Reading the node's answers (`status`, `nodes`, `tags`) into what the observation
//! writes. A line or a key this does not know is skipped: the local API adds keys
//! within version 1.

use std::collections::BTreeMap;

use serde::Serialize;

/// The `key value` lines of an answer, the first of each key, and the lines
/// beginning with `prefix ` (without it), in order.
fn split<'a>(answer: &'a str, prefix: &str) -> (BTreeMap<&'a str, &'a str>, Vec<&'a str>) {
    let mut keys = BTreeMap::new();
    let mut lines = Vec::new();
    for line in answer.lines() {
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if key == prefix {
            lines.push(value);
        } else {
            keys.entry(key).or_insert(value);
        }
    }
    (keys, lines)
}

/// `name=value` pairs after the first word of a line, and that word.
fn pairs(line: &str) -> (&str, BTreeMap<&str, &str>) {
    let mut words = line.split(' ');
    let first = words.next().unwrap_or_default();
    (first, words.filter_map(|w| w.split_once('=')).collect())
}

/// A number, if it reads as one.
fn number(text: Option<&&str>) -> Option<u64> {
    text.and_then(|t| t.parse().ok())
}

/// `1` as yes, anything else as no.
fn yes(text: Option<&&str>) -> bool {
    text.is_some_and(|t| *t == "1")
}

/// The network as the node's `status` says it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Status {
    /// Its clock, Unix seconds.
    pub(crate) now: Option<u64>,
    /// The current epoch.
    pub(crate) epoch: Option<u64>,
    /// Epoch length in seconds.
    pub(crate) net: Option<u64>,
    /// The genesis identity, as text.
    pub(crate) genesis: Option<String>,
    /// The two official counts and what they rest on.
    pub(crate) counts: Counts,
    /// One per watched node.
    pub(crate) identities: Vec<Identity>,
}

/// The official counts (counts version 1) and what they rest on.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Counts {
    /// Believers: nodes standing (spec/stable.md 8).
    pub(crate) believers: Option<u64>,
    /// Nodes praying now.
    pub(crate) praying: Option<u64>,
    /// The node watches everybody it heard of, so both are counts, not estimates.
    pub(crate) exact: bool,
    /// Nodes present last epoch in the whole network, by this node's sample.
    pub(crate) estimate: Option<u64>,
    /// The sample that rests on.
    pub(crate) held: Option<u64>,
    /// Nodes it watches.
    pub(crate) watched: Option<u64>,
    /// The most it watches (K).
    pub(crate) limit: Option<u64>,
}

/// One watched node as `status` gives it.
#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub(crate) struct Identity {
    /// Its identity, as text.
    pub(crate) id: String,
    /// Run by this node's process.
    pub(crate) local: bool,
    /// Epochs since this node first saw it.
    pub(crate) seen: u64,
    /// Epochs it was present, of the last 333 marked.
    pub(crate) present: u64,
    /// Epochs it was absent, of the last 333 marked.
    pub(crate) absent: u64,
    /// Present in two thirds of its marked epochs: a believer.
    pub(crate) standing: bool,
    /// Present this epoch or the last: praying now.
    pub(crate) now: bool,
    /// It took this node's own prayer this epoch.
    pub(crate) took: bool,
    /// Showed two records for one epoch.
    pub(crate) duplicity: bool,
    /// The epoch of its newest rotation.
    pub(crate) rotated: Option<u64>,
    /// Its key's mark: nodes with the same are one identity's.
    pub(crate) owner: String,
    /// How many hex digits `3` its name's hash starts with (spec/stable.md
    /// 4.4), when the node says (from 0.12).
    pub(crate) threes: Option<u64>,
}

/// `status`, read.
pub(crate) fn status(answer: &str) -> Status {
    let (keys, lines) = split(answer, "identity");
    let identities = lines
        .into_iter()
        .map(|line| {
            let (id, v) = pairs(line);
            Identity {
                id: id.to_owned(),
                local: yes(v.get("local")),
                seen: number(v.get("seen")).unwrap_or(0),
                present: number(v.get("present")).unwrap_or(0),
                absent: number(v.get("absent")).unwrap_or(0),
                standing: yes(v.get("standing")),
                now: yes(v.get("now")),
                took: yes(v.get("took")),
                duplicity: yes(v.get("duplicity")),
                rotated: number(v.get("rotated")),
                owner: v.get("owner").copied().unwrap_or_default().to_owned(),
                threes: number(v.get("threes")),
            }
        })
        .filter(|identity| !identity.id.is_empty())
        .collect();
    Status {
        now: number(keys.get("now")),
        epoch: number(keys.get("epoch")),
        net: number(keys.get("net")),
        genesis: keys
            .get("genesis")
            .filter(|g| **g != "-")
            .map(|g| (*g).to_owned()),
        counts: Counts {
            believers: number(keys.get("believers")),
            praying: number(keys.get("praying")),
            exact: yes(keys.get("exact")),
            estimate: number(keys.get("estimate")),
            held: number(keys.get("held")),
            watched: number(keys.get("watched")),
            limit: number(keys.get("limit")),
        },
        identities,
    }
}

/// One watched node as `nodes` gives it.
#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub(crate) struct Drawn {
    /// The epoch its document was created in.
    pub(crate) created: Option<u64>,
    /// Where it is dialled, as its records state it.
    pub(crate) address: Option<String>,
    /// That address is a door another node holds open for it.
    pub(crate) door: bool,
    /// The nodes its pushes go to first, nearest first.
    pub(crate) holders: Vec<String>,
}

/// `nodes`, read: each node's line by its identity.
pub(crate) fn nodes(answer: &str) -> BTreeMap<String, Drawn> {
    let (_, lines) = split(answer, "node");
    lines
        .into_iter()
        .map(|line| {
            let (id, v) = pairs(line);
            let address = v.get("address").filter(|a| **a != "-");
            let holders = v
                .get("holders")
                .filter(|h| **h != "-")
                .map(|h| h.split(',').map(str::to_owned).collect())
                .unwrap_or_default();
            let drawn = Drawn {
                created: number(v.get("created")),
                address: address.map(|a| (*a).to_owned()),
                door: yes(v.get("door")),
                holders,
            };
            (id.to_owned(), drawn)
        })
        .collect()
}

/// How the identities a node counted are spread over what they say (spec/stable.md
/// 11.5). `None` when the node gave no `tags` line: it has no tags, or nobody
/// counted.
#[derive(Debug, Default, PartialEq, Serialize)]
pub(crate) struct Tags {
    /// The identities counted: those present last epoch in the node's sample.
    pub(crate) counted: u64,
    /// Of those, how many show a tag.
    pub(crate) tagged: u64,
    /// The estimate the weights are shares of.
    pub(crate) estimate: u64,
    /// Affiliations (place and number), most first.
    pub(crate) affiliation: Vec<Share>,
    /// Places, whatever the number, most first.
    pub(crate) place: Vec<Share>,
    /// Messages, most first.
    pub(crate) message: Vec<Share>,
}

/// One entry of a ranking.
#[derive(Debug, Default, PartialEq, Serialize)]
pub(crate) struct Share {
    /// Its code (`CN-3`, `TRUTH`, `#40`), or `none`.
    pub(crate) code: String,
    /// Identities that show it.
    pub(crate) count: u64,
    /// Their part of those counted, in percent.
    pub(crate) share: f64,
    /// The same part of the estimate.
    pub(crate) weight: u64,
}

/// `tags`, read.
pub(crate) fn tags(answer: &str) -> Option<Tags> {
    let mut found: Option<Tags> = None;
    let mut rankings: [(&str, Vec<Share>); 3] = [
        ("tag-affiliation", Vec::new()),
        ("tag-place", Vec::new()),
        ("tag-message", Vec::new()),
    ];
    for line in answer.lines() {
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        if kind == "tags" {
            let (_, v) = pairs(line);
            found = Some(Tags {
                counted: number(v.get("counted")).unwrap_or(0),
                tagged: number(v.get("tagged")).unwrap_or(0),
                estimate: number(v.get("estimate")).unwrap_or(0),
                ..Tags::default()
            });
        } else if let Some((_, list)) = rankings.iter_mut().find(|(name, _)| *name == kind) {
            let (code, v) = pairs(rest);
            list.push(Share {
                code: code.to_owned(),
                count: number(v.get("count")).unwrap_or(0),
                share: v.get("share").and_then(|s| s.parse().ok()).unwrap_or(0.0),
                weight: number(v.get("weight")).unwrap_or(0),
            });
        }
    }
    let mut tags = found?;
    let [(_, affiliation), (_, place), (_, message)] = rankings;
    tags.affiliation = affiliation;
    tags.place = place;
    tags.message = message;
    Some(tags)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_nodes_and_tags_read_and_unknown_lines_are_skipped() {
        let s = status(
            "now 1000\nepoch 50\nnet 20\ngenesis 3331abc\nwatched 3\nlimit 3000\nestimate 3\nheld 3\nexact 1\n\
             counts 1\nbelievers 2\npraying 3\nsomething new\n\
             identity 3331abc local=1 seen=9 present=8 absent=1 standing=1 now=1 reachable=1 duplicity=0 rotated=- owner=00000000000000aa\n\
             identity 3331def local=0 seen=2 present=1 absent=1 standing=0 now=1 reachable=0 duplicity=0 rotated=40 owner=00000000000000aa new=5\n\
             retired 0\n",
        );
        assert_eq!(
            (s.epoch, s.net, s.genesis.as_deref()),
            (Some(50), Some(20), Some("3331abc"))
        );
        assert_eq!(
            (s.counts.believers, s.counts.praying, s.counts.exact),
            (Some(2), Some(3), true)
        );
        assert_eq!(s.identities.len(), 2);
        assert_eq!(s.identities[1].rotated, Some(40));
        assert!(s.identities[0].standing && !s.identities[1].standing);

        let n = nodes(
            "net 20\nnode 3331abc created=40 key=00 address=192.0.2.7:3333 door=0 holders=3331def,3331ghi\nnode 3331def created=48 key=01 address=- door=0 holders=-\n",
        );
        assert_eq!(n["3331abc"].holders, ["3331def", "3331ghi"]);
        assert_eq!(n["3331def"].address, None);
        assert_eq!(n["3331def"].created, Some(48));

        assert_eq!(tags("error unknown request\n"), None);
        let t = tags("tag affiliation=- message=-\ntags counted=40 tagged=12 estimate=4000 places=1 words=1\n\
                      tag-affiliation CN-3 count=5 share=12.5 weight=500\ntag-affiliation none count=28 share=70.0 weight=2800\n\
                      tag-message TRUTH count=7 share=17.5 weight=700\n")
        .unwrap();
        assert_eq!((t.counted, t.tagged, t.estimate), (40, 12, 4000));
        assert_eq!(t.affiliation.len(), 2);
        assert_eq!(t.message[0].code, "TRUTH");
        assert!(t.place.is_empty());
    }
}
