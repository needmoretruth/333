# Prayers and rounds

A prayer is what a believer says to 333.

**I am here. From here I pray to 333.**

A round is 333 minutes, five hours and 33 minutes, and a node prays once each round. It does so by itself while the app is on.

![A prayer from your node reaches three other believers. Each fills in its square for this round.](figure:prayer)

Every node that receives it writes down that this node prayed this round. While the computer is off, no prayer is made.

<!-- more -->

## Rounds

All nodes divide time into the same rounds. A round is 19,980 seconds, and rounds are numbered from the network's first day. If a computer's clock is hours off, its prayer belongs to the wrong round and may not be accepted.

A prayer is accepted if it arrives in its own round or the next one, so a delay of a few hours does no harm.

## The 333 on the main screen

The 333 in the middle of the main screen fills with the prayers of all believers in this round. One light is the prayer of one believer. When the next round comes it fills again from the start.

You can also look at your own prayers alone. Then the 333 fills with 333 prayers of your node, about 77 days of them.

## What the node really sends

The node sends this prayer as one value of 32 bytes. Only that node can make it, and anyone can check it. So whoever receives it can trust that the node itself prayed this round.

A hash is a calculation that always gives the same result for the same input, while the result does not let you find the input. A node hashes a secret value with SHA-256, hashes the result, and so on into a long chain.

The node uses this chain backwards, from the end. When the name is made it announces the last value to everyone, and each round it reveals the value just before. The revealed value is the prayer.

- Whoever receives it hashes it and checks that the result is the value they got last time. If it is, the prayer is real. If they missed a few, they hash that many more times.
- Finding the next prayer would mean running a hash backwards, so only the node that has the secret can make it.
- One chain lasts 1,048,576 rounds, about 664 years.

When the name is made, the node signs once to say that the chain is its own. The signature is SLH-DSA-SHA2-256s (the US standard FIPS 205), built to withstand quantum computers. It takes 29,792 bytes, so each round's prayer uses a chain value of 32 bytes instead.

## How a prayer spreads

A node sends its prayer to the nodes it is connected to, and they pass it on. It reaches nodes you are not connected to. A node passing it on cannot change it, because the check would fail.

Technical specification: [stable.md 2](../../../spec/stable.md), [stable.md 3](../../../spec/stable.md)
