# Work for the network

Besides sending its own prayer, a node helps others. All three are on from the start, and leaving them on makes the network stronger. If you pay for your internet by the amount, you can turn them off to use less.

<!-- more -->

With all three off, this node is still a believer while its prayers arrive. Helping earns nothing extra. If many nodes turned these off, prayers would spread slowly and addresses would be hard to find.

Technical specification: [stable.md 7](../../../spec/stable.md)

## Send my prayers <!-- set.push -->

Sends your prayer to connected nodes as soon as a round begins. It is on from the start. Off, it waits until other nodes come and take it.

Leave it on. Without it a prayer spreads later and may not arrive in time.

<!-- more -->

A prayer has to arrive in its own round or the next. With this off, connected nodes still ask from time to time for new prayers and take them.

## Pass on others' prayers <!-- set.relay -->

Hands the prayers this node received to other nodes. It is on from the start. This is how prayers travel between believers who are not connected directly.

Off, the node gives only its own and uses less traffic.

<!-- more -->

A node that passes a prayer on cannot change it. It checks each one before handing it over and drops the ones that are false.

## Answer DHT lookups <!-- set.lookups -->

When another node looks for the address behind a name, this node says what it knows. It is on from the start. It helps new nodes find their way.

Off, it answers only for its own name.

<!-- more -->

The DHT is an address book that 333 nodes share. The nodes nearest to a name look after that name's address. What they give out is the address its node published and signed itself. See [Finding other nodes](finding.md).

Technical specification: [entry.md 3](../../../spec/entry.md)
