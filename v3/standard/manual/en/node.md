# Node

The node is the program on this computer that sends and receives prayers. Expert mode shows its work in numbers and lets you change it. Left as it is, it does everything a believer does.

<!-- more -->

When you change a setting and press "Apply and restart", the node stops for a moment and starts again. Your name and the record stay.

## Round <!-- set.epoch -->

The number of the round now. A round is 333 minutes, and every node has the same number.

<!-- more -->

Rounds are numbered from the network's first day, 29 November 2026 (UTC). If your number differs from another node's, a computer's clock is wrong. See [Prayers and rounds](prayer.md).

## Nodes checked <!-- set.watching -->

How many other nodes this one checks for a prayer each round. The second number is the most it will check.

<!-- more -->

While the network has fewer nodes than the limit, the node checks all it knows. Past the limit it checks some of them and estimates the number of believers from those.

## Connections so far <!-- set.connections -->

How many connections were made since the node started. It includes ones that have closed, so it is not the number open now.

<!-- more -->

One that is not encrypted was made with a node that has encryption off. If you do not want those, you can choose to connect only to nodes that encrypt, under [Encryption](encryption.md).

## Most nodes to check (K) <!-- set.watch -->

The most nodes whose prayers are checked one by one. It starts at 3,000. With more believers than that, the node checks some and estimates the whole.

A higher number makes the count of believers more exact and uses more memory and traffic. While there are fewer believers than the limit, raising it changes nothing. At 3,000 a prayer in a large network is already held by about 3,000 nodes, which is plenty. To do more for the network, [keep its history](archive.md).

<!-- more -->

It can be 100 to 100,000. Hashes decide which nodes are checked. This node has a place worked out from its IP address, and it checks the nodes nearest to that place. Other nodes have other places and check other believers. Making names that land close by does not inflate the estimate: each counts for the one node it is.

Technical specification: [sample.md 1](../../../spec/sample.md), [sample.md 2](../../../spec/sample.md)

## Neighbours <!-- set.neighbours -->

How many nodes to stay connected with. It starts at 8. Prayers spread through them to the whole network.

Try more if your connections often drop. Fewer use less traffic.

Eight is plenty for the network too. With 40 nodes, going to 16 spread prayers no faster and doubled what each node sent. To do more for the network, [keep its history](archive.md).

<!-- more -->

It can be 1 to 64. With only one, you are cut off whenever that node goes away or withholds prayers, until another is found. When a neighbour leaves, the node finds another in its place.

Technical specification: [entry.md 10](../../../spec/entry.md)

## Older record to keep <!-- set.history -->

How much to keep of what is older than the last 333 rounds, in units of 333 rounds. This app starts with 333 units, about 70 years. 0 keeps none.

<!-- more -->

It keeps a shortened record of the believers this node checked, and sends it to computers that keep the history when they ask. Even for 3,000 believers it is no more than a few MB a year.

Technical specification: [archive.md 1](../../../spec/archive.md)

## Listen address <!-- set.listen -->

The IP address and port where other nodes connect to this computer. Behind a home or office router, leave it empty and the node sorts it out.

Fill it in on a server that has a public IP address.

<!-- more -->

Left empty, the node uses port 3333 and asks the router to open it. The order it tries is under [Connection](connection.md). Through Tor it takes connections at its onion address.

Technical specification: [entry.md 11](../../../spec/entry.md)
