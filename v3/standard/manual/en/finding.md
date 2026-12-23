# Finding other nodes

No central server holds a list of who is in 333, so a node finds others itself. It uses several ways at once, and if one is blocked the rest still work. Left as they are, most computers connect by themselves.

<!-- more -->

| Way | Who learns your IP address |
|---|---|
| Nodes you connected to before | those nodes |
| The local network | devices on the same router |
| 333 DHT | the 333 nodes it asks |
| BitTorrent DHT | the BitTorrent nodes it asks |
| Meeting points | that server |

A DHT is an address book split among many computers. To find a name, the node asks computers closer and closer to it until one has the address. Through Tor, the ways that would show your address are off.

However an address was found, the node checks for itself that the other side is on the same 333 network. Whoever gave the address cannot move this node to another one.

Technical specification: [entry.md 1](../../../spec/entry.md)

## Look on this local network <!-- set.nearby -->

Finds nodes on the same router. It is on from the start. If you run 333 on several computers at home, they stay connected to each other even when the internet is down.

Devices on that network can tell that this computer runs 333. Turn it off if you would rather not show that at work or in a café.

<!-- more -->

It sends a short signal on UDP port 3333 to everything on the local network. The signal does not go past the router. Through Tor it is off.

Technical specification: [entry.md 5](../../../spec/entry.md)

## 333 DHT seeds <!-- set.seeds -->

Nodes to ask first when entering the address book (DHT) that 333 nodes share. Usually empty. Fill it in when you want to enter through a node you know.

<!-- more -->

Once in, the node remembers the ones it met and no longer needs these. The DHT works like Kademlia, with 16 nodes to a bucket. A lookup goes along four separate paths, so if one gives false answers the others still find it.

Technical specification: [entry.md 3](../../../spec/entry.md)

## BitTorrent DHT <!-- set.mainline -->

Borrows the public address book of BitTorrent, the file-sharing network, to find 333 nodes far away. It is on from the start. With it, nodes can find each other even if every 333 server stops.

Other computers in that address book learn that this IP address runs 333. Turn it off if you do not want that. No files are shared.

<!-- more -->

This DHT is called Mainline and is specified in BEP 5. About every 25 minutes the node announces its address under a value 333 has set, and gets the other addresses under it. On an office or school network that blocks torrents, this traffic may be blocked or noticed. Through Tor it is off.

Technical specification: [entry.md 6](../../../spec/entry.md)

## More BitTorrent DHT nodes <!-- set.mainline_nodes -->

Places to ask, besides the built-in ones, when entering BitTorrent's address book. You need this only on a network that blocks the built-in ones. Usually empty.

<!-- more -->

The built-in ones are `dht.transmissionbt.com:6881`, `router.bittorrent.com:6881` and `dht.libtorrent.org:25401`. 333 does not run them.

## Meeting points <!-- set.meet -->

Servers where nodes leave their address and pick up those of others. Enter one here to use a server another believer runs. Left empty, the built-in one is used.

A server you visit learns this node's address.

<!-- more -->

What it knows is the address and when you came. Prayers do not pass through it. Address records are signed by their nodes, so the server cannot invent them. Through Tor, the node only reads there and leaves no address. To open one yourself, see [Run a meeting point](meeting-point.md).

Technical specification: [entry.md 4](../../../spec/entry.md)

## Use the built-in ones <!-- set.defaults -->

Uses the meeting point and BitTorrent DHT nodes that come with the app. It is on from the start. Off, only the ones you entered are used, so with none entered the node may not find anyone far away.

Turn it off if you do not want the built-in server to learn your address and you know other nodes.

<!-- more -->

The built-in meeting point is `meet.the333.dev:3330`, the official one. With this off, the node still connects to nodes it met before and to ones on the local network.

## Address file <!-- set.contacts -->

A file with addresses of nodes to connect to first. If another believer gave you one, enter where it is. Otherwise leave it as it is.

<!-- more -->

It is a text file with one address a line, as `IP:PORT` or `NAME@IP:PORT`. With a name, the node checks that whoever answers at the address really has that name.

Technical specification: [entry.md 7](../../../spec/entry.md)

## Nodes to connect to first <!-- set.direct -->

Nodes to try before looking anywhere else. Enter another computer of yours, or a friend's node, to stay connected with it.

<!-- more -->

What you enter is saved in the address file, one a line, as `IP:PORT` or `NAME@IP:PORT`. If an IP address changes you have to enter the new one.

Technical specification: [entry.md 7](../../../spec/entry.md)
