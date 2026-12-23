# Prayers and rounds

A prayer is a short signal that says this computer is still here. A round is 333 minutes, five hours and 33 minutes, and a node sends one prayer each round. The app does it by itself while it is on.

![A prayer leaves this computer and arrives at three others. Each fills in its square for this round.](figure:prayer)

Every computer that receives it writes down that this name prayed this round. In a round when the computer is off, no prayer goes out.

<!-- more -->

## Rounds

All nodes divide time into the same rounds. A round is 19,980 seconds, and rounds are numbered from the network's first day. If a computer's clock is far off, its prayer belongs to the wrong round.

A prayer is accepted if it arrives in its own round or the next one, so a delay of a few hours does no harm.

## Why nobody else can make your prayer

When a node makes its name, it starts from a secret value and hashes it with SHA-256 again and again into a long chain. It publishes only the last value at first, then each round the value one step before. That value is the prayer.

- Whoever receives it hashes it again and looks for a value they already know. The work is light enough for a small board.
- A hash cannot be run backwards, so nobody can work out the next round's prayer ahead of time.
- One chain lasts 1,048,576 rounds, about 664 years.

The document that first announces a name is signed with SLH-DSA-SHA2-256s, a hash-based signature built to withstand quantum computers and standardised as FIPS 205. One signature takes 29,792 bytes, so it is not used every round. The small chain values are.

## How a prayer spreads

A node sends its prayer to the nodes it is connected to, and they pass it on. It reaches nodes you are not connected to. A node passing it on cannot change it, because the check would fail.

Specification: [stable.md 2](../../../spec/stable.md), [stable.md 3](../../../spec/stable.md)
