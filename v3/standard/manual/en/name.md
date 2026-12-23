# Your name

A name is how the network knows this node. It is a long string that starts with `3331`, and the app makes it for you. You can show it to anyone. Knowing a name is not enough to pass as you.

<!-- more -->

A name has 62 characters, written in a notation called bech32m. It ends in check characters, so a copying mistake can be caught. The name is a hash of the document that first announced this node, so no two come out the same.

The secret that lets you use the name is on this computer. To keep the name if the computer breaks you need [your backup](backup.md).

It holds no personal name and no email address. A node you connect to directly does see this name together with your IP address. See [Connection](connection.md).

Technical specification: [stable.md 4](../../../spec/stable.md)

## The 3s in your name <!-- name.title -->

Choose how many 3s stand at the front of your name's hash. More 3s make a rarer name. Every believer can do the same things, whatever the name.

Pick the fewest to begin right away. If you would like a rare one and do not mind waiting, ask for more.

<!-- more -->

Every name's hash starts with `333`. Nobody can tell what a hash will be without working it out, so the node makes one after another until it finds what you asked for. Each further 3 takes 16 times as many tries.

The time on screen is the usual time, worked out from this computer's measured speed. With luck it is far shorter, without it far longer. If you tire of waiting, press "Stop and use the best one" to take the name with the most 3s so far.

Technical specification: [stable.md 4.4](../../../spec/stable.md)

## Names with many 3s <!-- names.title -->

A list of names in 333 now whose hash has six or more 3s in front. It is there to look at. A place on it brings nothing.

<!-- more -->

It is drawn from the names this node knows. A name with six is 4,096 times rarer than one with three. If the network moves to new cryptography one day, names move with it, and a node may look for its next name ahead of time.

Technical specification: [stable.md 12](../../../spec/stable.md)
