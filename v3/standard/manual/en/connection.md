# Connection <!-- way.title -->

Pick the route this computer takes to reach other believers. You pray and count as a believer on all three. What changes is who gets to see your IP address, the number your internet connection goes by.

![Direct: other believers see your IP address. Tor: they see a Tor address instead. VPN: they see the VPN's address. Your internet provider sees, in the same order, that you run 333, that you use Tor, that you use a VPN.](figure:who-sees)

- Fine with your IP address being seen? **Direct** is the fastest and simplest.
- Don't want 333 linked to your address? Use **Tor**.
- Already have a VPN? 333 can run through **that**.

<!-- more -->

An IP address gives away your internet provider and roughly where you are. It doesn't give your name or street, but your provider knows which customer had it.

Your choice stays until you change it. If Tor or the VPN drops, 333 does not switch to a direct connection. It stops, says why on the main screen, and carries on once the route is back.

Changing the route can reveal what the old one hid. Move a name from Tor to a direct connection, and other computers see that name together with your IP address. Once seen, it can't be taken back. To keep the two apart from the start, pick Tor or the VPN when you make the name.

## Direct <!-- way.direct -->

Connects straight to other believers' computers. Nothing to set up, and the fastest. In exchange, the computers you connect to see your IP address and can tell that 333 runs there.

A good fit for a home or office computer where it doesn't matter who knows.

<!-- more -->

Once on, the node does this:

1. It looks for nodes to meet: ones it knew before, ones on the same router, 333's own DHT, BitTorrent's DHT and the meeting points, all together. [Finding other nodes](finding.md) has the details.
2. It stays connected to 8 nodes and trades prayers with them.
3. It asks your router to open port 3333 so other nodes can reach it, trying UPnP IGD, then PCP, then NAT-PMP. If the router says no, a node it is already connected to introduces callers instead.

What travels is [encrypted](encryption.md). Your internet provider can see that this address is a 333 node, and when and how much it sends.

Specification: [entry.md 11](../../../spec/entry.md), [stable.md 5.1](../../../spec/stable.md)

## Through Tor <!-- way.tor -->

Goes through several Tor computers around the world, so other believers don't see your IP address. Tor is built into the app. There is nothing to install.

Use it when you want 333 kept apart from your address. The first connection takes a minute or two, and it is slower than a direct one. Your internet provider can see that you use Tor. In a country that blocks Tor you need a bridge.

<!-- more -->

The Tor inside the app is Arti, the Tor Project's own version written in Rust. The node opens an onion service in it, and the address ending in `.onion` is the only one it tells other nodes.

- Every outgoing connection goes through Tor, each peer on a path (circuit) of its own.
- Server names are looked up inside Tor too.
- The signal that finds nodes on your router and the BitTorrent DHT are off, since both would show your address.
- Meeting points are only read. Your address is not left there.
- Until Tor is ready, or whenever it drops, the node connects to nothing and waits.

Tor hides your IP address. [Your name](name.md), your prayers, and the affiliation and message you picked look the same to others as on any route.

**Bridges.** A bridge is a way into Tor that is on no public list. Where Tor is blocked, press "Is Tor blocked where you are?" and paste bridge lines from bridges.torproject.org. `lyrebird` carries obfs4, webtunnel and meek, `snowflake-client` carries snowflake, and both are installed with the app. obfs4 makes the traffic look like random bytes. webtunnel makes it look like a visit to a website.

Specification: [modules.md 5](../../../spec/modules.md)

## Through a VPN <!-- way.vpn -->

Uses only the VPN that is on in this computer. Other believers see the VPN's address instead of yours. When the VPN goes off, 333 stops, and it carries on when the VPN is back.

Good when you already have a VPN you trust. The VPN company can see your address and that you connect to 333. The app does not include a VPN.

<!-- more -->

A VPN adds a network connection (an interface) to your computer, with a name like `wg0` or `tun0`, or the VPN company's own name. 333 sends only through the one you pick, whatever route your other programs take.

- On Linux and macOS each socket is bound to that interface. On Windows it sends only from that interface's address.
- Server names are asked of 9.9.9.9 (Quad9) and 1.1.1.1 (Cloudflare) through the VPN. The DNS server set on your computer may sit outside the VPN, so it isn't used.
- If you pick your home or office network instead of a VPN, your address shows as it is. The window tells you when a connection doesn't look like a VPN.

## Tor through a VPN <!-- tor.vpn -->

Puts the connection to Tor inside your VPN. Your internet provider sees a VPN and not Tor. The VPN company sees Tor instead.

Turn it on if you'd rather your VPN company knew you use Tor than your internet provider.

<!-- more -->

When the VPN goes off, Tor stops with it. Snowflake bridges talk over UDP and can't be combined with this. obfs4, webtunnel and meek bridges can.

## Tor installed on this computer <!-- mod.tor -->

Uses the Tor program already installed on this computer instead of the one in the app. It hides the same things. It is for people who install and look after Tor themselves. If that isn't you, leave this off and pick "Through Tor" under Connection.

<!-- more -->

It runs the original Tor, written in C (`tor`), as a process of its own. Only one Tor module runs at a time: turning this on turns off the app's own Tor (Arti) and restarts the node.
