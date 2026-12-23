# Keep the history of 333 <!-- mod.archive -->

Saves the record of who prayed, and when, on this computer.

![A grid with a row for each name and a square for each round, filled where the name prayed. Old rounds are on the left, recent ones on the right.](figure:record)

333 has no central server that stores its record. Nodes count believers from the last 333 rounds, about 77 days. Anything older lasts longer the more computers keep it.

Turn it on if this computer is on often and has disk space to spare. Leaving it off changes nothing about your own prayers or your place as a believer.

<!-- more -->

Turned on, the app runs a program called `333-mod-archive` beside the node. The record builds up as files in the `archive` folder inside the node's folder. The app has no screen for browsing it.

## How the record is gathered

No single node sees the whole network. So every 111 rounds, about 26 days, the archive asks other nodes what they saw. It gets answers about each name from three different nodes, and when they disagree it writes both down rather than choosing.

Starting late still gets you older records. Every node running 333 Standard keeps what it checked for the last 333 blocks of 333 rounds, about 70 years.

## What is in it

Only things already public in the network: names, the rounds they prayed in, and the round they first appeared. No IP addresses.

So that later changes show, each round's record is hashed together with the one before it, and every 4 rounds the result is signed. Two hashes are used side by side, SHA3-256 and BLAKE2s-256, so if one is ever broken the other still holds.

Specification: [archive.md 2](../../../spec/archive.md), [archive.md 3](../../../spec/archive.md)

## Keep <!-- mod.archive.mode -->

**Summary** writes down from when to when each name prayed. It takes little disk space and suits most computers. It is what you get when you first turn this on.

**Everything** keeps every single round and the values that prove the prayers, and hands complete copies to other computers that keep the history. It takes far more space. Choose it for a computer that stays on and has plenty of room.

<!-- more -->

| | |
|---|---|
| In the summary | for each name, the stretches it prayed in every 333 rounds, or just how many times if it went on and off more than 8 times |
| Size of the summary | about 0.5 to 0.9 GB a year, even with 100 million believers |
| In everything | whether each name prayed in every round, the names' documents, the newest value that proves the prayers, a signed snapshot |
| Given to others | a computer that keeps everything offers its snapshot |

"Everything" needs only the newest value for each name because prayers form a hash chain: hash the newest one again and again and all the earlier ones come out. [Prayers and rounds](prayer.md) explains how.

## Share what this node saw <!-- set.serve -->

When a computer that keeps the history asks, this node sends it the record of what it checked. It is on from the start. Off, you use a little less traffic and the archive asks other nodes.

<!-- more -->

It sends up to 8.0MB a round in all and up to 1.0MB to any one node: the last 333 rounds, and the older blocks this node still has. Whoever asks has to show their name.

Specification: [archive.md 1](../../../spec/archive.md)
