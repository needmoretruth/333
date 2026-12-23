# Connection <!-- way.title -->

Choose how your node connects to other believers. Your node prays and is recognised as a believer in the same way on all three. Pick the one you like. You can change it later.

![The way from your node to another believer. Direct goes straight there. Through Tor it passes Tor servers around the world. Through a VPN it passes your VPN.](figure:ways)

- **Direct** is the fastest, with nothing to set up. It is an ordinary connection, like the one you make to a website.
- **Tor** goes through several places and hides your IP address. The longer way makes it slower.
- **VPN** uses the VPN you already have.

<!-- more -->

An IP address is the number that identifies your internet connection. A website you visit sees it, and with a direct connection so does the node at the other end. The number tells which internet provider you use and roughly which area you are in. It doesn't give your name or street.

Each way shows your internet provider something different. With a direct connection it can tell that 333 runs at this address. With Tor it can tell only that you connected to Tor, and with a VPN only that you connected to a VPN. Your provider also knows which customer has the address.

Your choice stays until you change it. If Tor or the VPN drops, 333 stops too and waits until it is back. The kill switch does that, and there is more about it below.

With a direct connection, the node at the other end sees your 333 name together with your IP address. If you change from direct to Tor, your address is hidden from then on, though nodes you met before may still have the old one. If you change from Tor to direct, others learn that this name is at your IP address. To keep name and address apart, pick Tor or the VPN when you make the name, and stay with it.

## Direct <!-- way.direct -->

Connects straight to other believers. It is the fastest of the three, with nothing to set up. It is an ordinary connection, like the one you make to a website, so the other end sees your IP address just as a website does.

Choose it to start right away on the internet connection you already use.

<!-- more -->

Once on, the node does this:

1. It looks for nodes to meet: ones it knew before, ones on the same router, 333's own DHT, BitTorrent's DHT and the meeting points, all together. [Finding other nodes](finding.md) says what each of these is.
2. It stays connected to 8 nodes and trades prayers with them.
3. It asks your router to open port 3333 so other nodes can reach it, trying UPnP IGD, then PCP, then NAT-PMP. If the router says no, a node already connected to yours helps: it signals your node and the new one, and the two connect to each other at the same moment.

What travels is [encrypted](encryption.md). Your internet provider can tell that 333 runs at this address, and when and how much it sends.

Technical specification: [entry.md 11](../../../spec/entry.md), [stable.md 5.1](../../../spec/stable.md)

## Through Tor <!-- way.tor -->

Goes through several Tor servers around the world. Other believers can't tell your IP address. Tor is built into the app, so there is nothing to install.

Choose it to keep your 333 name and your IP address apart. The first connection takes a minute or two, and the longer way makes it slower than a direct one. In a country that blocks Tor, add a bridge.

<!-- more -->

The Tor inside the app is Arti, the Tor Project's own version written in Rust. With it the node opens an onion service: an address ending in `.onion` that can be reached only inside Tor and shows no IP address. It is the only address other nodes are told.

- Every outgoing connection goes through Tor, each peer on a path (circuit) of its own.
- Server names are looked up inside Tor too.
- The signal that finds other nodes in your home network and the BitTorrent DHT are off, since both would show your address.
- At meeting points, the servers where nodes leave their addresses, the node picks up other addresses but does not post yours.
- With the kill switch on, the node connects to nothing until Tor is ready.

Tor hides your IP address. [Your name](name.md), your prayers, and the affiliation and message you picked look the same to others as on any route.

**Bridges.** A bridge is a way into Tor that is on no public list. Where Tor is blocked, press "Is Tor blocked where you are?" and paste bridge lines from bridges.torproject.org. obfs4, webtunnel, meek and snowflake bridges all work, with nothing more to install. If you don't know which to use, paste the lines you were given.

obfs4 makes the traffic look like random bytes, and webtunnel like a visit to a website. meek goes through a large cloud company's servers, snowflake through the browsers of volunteers. A program named `lyrebird` handles obfs4, webtunnel and meek, and `snowflake-client` handles snowflake. Both are part of the app.

Technical specification: [modules.md 5](../../../spec/modules.md)

## Through a VPN <!-- way.vpn -->

Uses the VPN you already have. Other believers see the VPN's address. When the VPN disconnects, 333 stops, and it carries on when the VPN is back.

Choose it if you have a VPN that is always on. The VPN company can tell your address and that you connect to 333. The app does not include a VPN.

<!-- more -->

A VPN adds a network connection (an interface) to your computer, with a name like `wg0` or `tun0`, or the VPN company's own name. 333 sends only through the one you pick, whatever route your other programs take.

- On Linux and macOS every connection 333 makes is tied to that interface. On Windows it sends only from that interface's address.
- Server names are looked up at 9.9.9.9 (Quad9) and 1.1.1.1 (Cloudflare), through the VPN. The DNS server set on your computer may sit outside the VPN, so it isn't used.
- If you pick your home or office network instead of a VPN, others see your real address. The window tells you when a connection doesn't look like a VPN.

## Kill switch <!-- kill -->

When Tor or your VPN drops, 333 stops too, and it connects again by itself once that is back. It is on from the start.

With it off, 333 connects directly in the meantime. Turn it off if never missing a prayer matters more to you than hiding your IP address. While 333 is direct, other believers can see your name together with your IP address.

<!-- more -->

333 waits a little before it goes direct, so a short break doesn't show your address: 10 seconds for a VPN, 20 for Tor that was connected, and 3 minutes for Tor that is connecting for the first time. When Tor or the VPN is back, 333 returns to it.

In the meantime your node only connects out to others. It takes no connections from outside, and the signal that finds nodes in your home network and the BitTorrent DHT stay off.

Turning it off counts only for the way you have picked now. Pick another way and the kill switch is on again. If you turn it on while 333 is direct, every direct connection ends on the spot. If the file that keeps this setting is lost or damaged, the kill switch counts as on.

If you use Tor through a VPN and only Tor drops, 333 goes on through the VPN.

Technical specification: [modules.md 4](../../../spec/modules.md)

## Tor through a VPN <!-- tor.vpn -->

Puts the connection to Tor inside your VPN. Your internet provider can tell only that you connected to a VPN, and the VPN company can tell that you connected to Tor.

Turn it on if your VPN is always on and you want Tor as well.

<!-- more -->

When the VPN disconnects, so does Tor. Snowflake bridges talk over UDP and can't be combined with this. obfs4, webtunnel and meek bridges can.

## Tor installed on this computer <!-- mod.tor -->

Uses the Tor program already installed on this computer instead of the one in the app. It hides the same things. It is for people who install and look after Tor themselves. If that isn't you, leave this off and pick "Through Tor" under Connection.

<!-- more -->

It runs the original Tor, written in C (`tor`), as a process of its own. Only one Tor runs at a time: turning this on turns off the app's own Tor (Arti) and restarts the node.
