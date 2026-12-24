# Keep the history of 333 <!-- mod.archive -->

Saves the record of who prayed, and when, on this computer.

![A grid with a row for each name and a square for each round, filled where the name prayed. Old rounds are on the left, recent ones on the right.](figure:record)

333 has no central server that stores its record. A round is 333 minutes. Nodes count believers from the last 333 rounds, about 77 days. Older history survives only where someone keeps it, so more keepers make it safer.

Turn it on if this computer is on often and has disk space to spare. Leaving it off changes nothing about your own prayers or your place as a believer.

<!-- more -->

Turned on, the app runs a program called `333-mod-archive` beside the node. The record builds up as files in the `archive` folder inside the node's folder. The app has no screen for browsing it.

## How the record is gathered

No single node sees the whole network. So every 111 rounds, about 26 days, the archive asks other nodes what they saw. It gets answers about each name from three different nodes, and when they disagree it writes down every version rather than choosing one.

Starting late still gets you older records. Every computer running this app keeps a shortened record, up to about 70 years long, of the believers it checked itself. In a large network that is only some of them, so the archive collects from many nodes to have them all.

## What is in it

Only things already public in the network: names like `333c07e…`, the rounds they prayed in, and the round they first appeared. No personal names and no IP addresses.

To reveal tampering, each round's record is hashed together with the one before it, and every 4 rounds this computer signs the result. Two hashes are used side by side, SHA3-256 and BLAKE2s-256, so if a way to forge one is ever found the other still holds.

Technical specification: [archive.md 2](../../../spec/archive.md), [archive.md 3](../../../spec/archive.md)

## Keep <!-- mod.archive.mode -->

**Summary** records the periods in which each name prayed. It takes little disk space and suits most computers. It is what you get when you first turn this on.

**Everything** keeps every single round and the values that prove the prayers, and hands complete copies to other computers that keep the history. With the believers there are now it takes about 24MB a year, and more as they grow in number. Choose it for a computer that stays on and has plenty of room.

<!-- more -->

| | |
|---|---|
| In the summary | for every 333 rounds, the periods in which each name prayed. A name that broke off more than 8 times in those rounds keeps only the number of rounds it prayed in |
| Size of the summary | about 0.5 to 0.9 GB a year, even with 100 million believers |
| In everything | whether each name prayed in every round, the public key behind each name, the newest value that proves the prayers, and a signed copy of it all |
| Given to others | a computer that keeps everything offers that copy |

"Everything" needs only the newest value for each name because prayers form a hash chain: hash the newest one again and again and all the earlier ones come out. See [Prayers and rounds](prayer.md).

## Share what this node saw <!-- set.serve -->

When someone else's computer that keeps the history asks, this node sends it the record of what it checked. This sharing is on from the start, even if you keep no history yourself. Turn it off and you use a little less traffic, and that computer asks other nodes.

<!-- more -->

It sends the record of the last 333 rounds and the older, shortened one. It sends at most 8.0MB in a round (333 minutes), and at most 1.0MB of that to any one node. Whoever asks does so under their 333 name.

Technical specification: [archive.md 1](../../../spec/archive.md)
