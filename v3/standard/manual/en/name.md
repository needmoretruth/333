# Your name

A name is how the network knows this node. It is a long string that starts with `333`, and the app makes it for you. You can show it to anyone. Knowing a name is not enough to pass as you.

<!-- more -->

A name is the hash of the document that first announced this node: 64 characters, 0 to 9 and a to f, and no two come out the same. One wrong character makes it a different name, so copy it instead of typing it.

The secret that lets you use the name is on this computer. To keep the name if the computer breaks you need [your backup](backup.md).

It holds no personal name and no email address. A node you connect to directly does see this name together with your IP address. See [Connection](connection.md).

Technical specification: [stable.md 4](../../../spec/stable.md)

## The 3s in your name <!-- name.title -->

Choose how many 3s stand at the front of your name. More 3s make a rarer name. Every believer can do the same things, whatever the name.

Pick the fewest to begin right away. If you would like a rare one and do not mind waiting, ask for more. You can also begin now and [move to a rarer name](name.md) later.

<!-- more -->

Every name starts with `333`. A name is a hash, and nobody can tell what a hash will be without working it out, so the node makes one after another until it finds what you asked for. Each further 3 takes 16 times as many tries.

The time on screen is an average, worked out from this computer's measured speed. Every try has the same small chance, so a name can come in the first minute or after several times the average, and the time already spent does not bring it nearer. If you tire of waiting, press "Stop and use the best one" to take the name with the most 3s so far.

You can go on using 333 and the computer while it looks: it leaves one part of the processor free. Sixteen is the most you can choose, because there are not enough numbers to try to count on finding more.

Technical specification: [stable.md 4.4](../../../spec/stable.md)

## My nodes <!-- nodes.title -->

One name can run many nodes, on this computer and on others. Each node is a believer, with a name of its own and a prayer of its own every round. Nobody else can make a node of yours, because yours sign with your key.

Add one here with a button. For another computer, make a node file, bring it there and choose it when you open 333 Standard for the first time.

<!-- more -->

Nodes on one computer share the program and its connections, so one more takes little. They also stop together when the computer is off. Nodes on several computers go on when one of them is off. The page lists those on other computers too.

The first node carries your name and cannot be removed. Any other can. It then stops praying, and other believers see it as a node that was switched off. Its files stay in the folder `removed-nodes` in the node's folder.

A node file holds the key your nodes sign with, but not your backup. Anyone who has it can run nodes of your name, so bring it over yourself and delete it once it is used. If it got away, change the key with `333-nano rotate` in a terminal.

Technical specification: [stable.md 4.2](../../../spec/stable.md)

## Move to a new name <!-- move.title -->

You can go on under another name: a fresh one, or one with more 3s. Your earlier name signs for the new one, so your prayers, your time as a believer, your letters and what others call you go along.

There is no way back to the earlier name. Your backup stays the same.

<!-- more -->

The signature is made with your backup. Someone who only copied the node's folder cannot move your name.

Other believers see the earlier name beside the new one. Your node goes on praying under the name you have while it looks for one with more 3s. In the round you move, both names stand side by side for a while, and from the next round on there is one.

A believer whose 333 is older than 0.333.6 does not understand the move yet. They see the earlier name go quiet and a new one come. Once they update, the two are joined for them as well.

Your other nodes keep their own names and stay your nodes.

Technical specification: [stable.md 12.9](../../../spec/stable.md)

## Names with many 3s <!-- names.title -->

A list of names in 333 now with six or more 3s in front. It is there to look at. A place on it brings nothing.

<!-- more -->

It is drawn from the names this node knows. A name with six is 4,096 times rarer than one with three. If the network moves to new cryptography one day, names move with it, and a node may look for its next name ahead of time.

Technical specification: [stable.md 12](../../../spec/stable.md)
