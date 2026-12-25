# Run a meeting point <!-- mod.meet -->

Opens a server on this computer that helps new nodes find others. Nodes stop by, leave their address and take the addresses of others.

It suits someone who has a server that is always on and wants 333 to depend less on any single one. You do not need it to be a believer. The server's address is public, and it learns the address of every node that visits.

<!-- more -->

## Opening one

You need a fixed IP address and a port that can be reached from outside. A rented server fits better than a computer behind a home router. Set the address in expert mode, under "All commands": press "Manage" beside this module. On a server that runs only 333-nano, do it like this.

`333-nano module set meet listen IP:PORT`

Then give that address to other believers. They enter it under "Meeting points" in expert mode.

## What it can and cannot do

- Address records are signed by the nodes that leave them, so the server cannot invent or alter one.
- It can hide some records or choose which to give. That is why nodes look for each other in several ways.
- Prayers do not pass through it. If it stops, nodes already connected stay connected.

The official one is `meet.the333.dev:3330`. How nodes use them is in [Finding other nodes](finding.md).

Technical specification: [entry.md 4](../../../spec/entry.md)
