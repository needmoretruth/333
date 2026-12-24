# 333 v3: entering the network

This file specifies how a node finds and enters the one 333 network without an
invitation and which few nodes it keeps talking to (slice 2). It builds on
`stable.md`: hashing (section 1), frames (5), records (7). `spec/vectors/entry.txt`
holds its test vectors; `n333-conform check spec/vectors/entry.txt` checks an
implementation against them.

Each rule below is one of three kinds, and says which:

- **Protocol**: what every node does or refuses; another implementation must do
  the same to talk to 333. Values marked FROZEN change only with a new kind,
  domain or port.
- **Default**: what this program does unless its user says otherwise. Another
  implementation may choose differently and still talk to 333.
- **Choice**: what the user sets.

## 1. What cannot happen (protocol)

- **No source can move a node to another network.** A network is its genesis
  identity. A node enters without an invitation only when it knows the genesis
  (the program's pinned one, or one its user gave), and every Hello names the
  genesis; a node of another genesis is dropped.
- **No source can forge a contact.** Every candidate that came with an identity
  (a signed address record, a DHT peer, a beacon) must show that identity in its
  Hello, or it is dropped. A signed address record verifies under
  `bound(333.v2.rec.addr, genesis)` like any record. One node may run several
  identities at one address, so a dialler that expects an identity lists
  capability 4 in its Hello and sends a Show frame (19) naming it right after; a
  node that lists it waits for the Show and answers with a Hello as that identity
  if it runs it, otherwise as before. A node that does not know capability 4
  answers at once and skips the Show, and the dialler drops it as before. In
  `n333-lab many` (one node running 1,000 identities) the two nodes dropped each
  other 2,781 and 2,448 times in one run before Show, never after.
- **No one picks a node's places in the DHT.** The routing id is computed from the
  address the node is dialled at or seen from, never read from a message
  (section 2).
- **No shared randomness, no trust lists, no required helper server.** Every
  random value that decides whom a node dials comes from that node's operating
  system. No message carries a list of nodes to trust. No server is needed to
  enter: any one of the paths below is enough, and a meeting point anyone runs is
  as good as any other.

## 2. Routing ids (protocol)

    route_id(ip, r) = H("333.v2.route", masked(ip) || r)

`r` is the low three bits of the last byte of the node's identity (`id[31] & 7`).
`masked` is BEP 42's mask with SHA-256 in place of CRC32C, so no bit of the id is
free:

- IPv4 (and IPv4-mapped IPv6): the four octets AND `03 0f 3f ff` (FROZEN).
- IPv6: the first eight octets AND `01 03 07 0f 1f 3f 7f ff` (FROZEN); the rest
  of the address is not hashed.

So one IPv4 address holds at most eight places and one /16 at most 2^17. Distance
is the XOR of two ids read as a big-endian number. Vectors: kind `route`.

## 3. The 333 DHT (frames 14 and 15)

| number | kind |
|---|---|
| 14 | Find: `target` (32 bytes) |
| 15 | Found: `target`, `peers` (identity, `IP:PORT` text), `items` (records) |

Both are postcard bodies in ordinary frames after a Hello (FROZEN numbers).
`Found.peers` lists at most eight nodes nearest the target by routing id; `items`
holds the records of the identity `target` the node keeps (its address record and
its two newest batch records).
The asker computes each peer's routing id from the address; the peer must show its
identity when dialled. Vectors: kind `find`.

**Default.** Each node keeps a table of K = 16 nodes per distance bucket, at most
two per IPv4 /24 (IPv6 /48), old ones kept over newcomers. It holds every node
met anywhere, watched or not: a node this node dialled that showed its identity
(a Find, a push, a reconciliation, a question for leaves) enters, one that does
not answer leaves. So the table does not depend on the watch set, and its size
grows with the logarithm of N only (about 260 nodes, 25 KB at N = 1,000,000; 376
nodes, 36 KB at N = 100,000,000; never above 16 a bucket). A lookup walks four disjoint paths (S/Kademlia),
seeded by distinct IPv4 /16 groups so no group starts two of them; a node answering
on one path is never asked on another. The lookup returns the union of what every
path found: one honest path is enough to reach a record.

## 4. Meeting points (frames 16 and 17)

| number | kind |
|---|---|
| 16 | Meet: `genesis`, `visit` (optional: the bytes of a record of kind 102) |
| 17 | Met: `records` (at most 32 record byte strings) |

A visitor opens TCP, sends one Meet frame with no Hello, and may read one Met
frame. Anyone can run a meeting point (`333-nano meet`); it holds no identity and
belongs to no network.

**Protocol.** A meeting point keeps a visit only if the record's signature checks
on the named network and the record's address has the IP the visit came from.
Vectors: kind `meet` (frames), kind `visit` (what a meeting point keeps).

What a meeting point can and cannot do, said plainly:

- It **can** hide records, choose which to hand out, or vanish.
- It **cannot** make a record or change an address in one: the signature breaks,
  and the node at the address must show the identity.
- It **learns the address of every visitor**. That is what a meeting point is. A
  user who does not want that gives no meeting point.

**Default.** A board keeps 64 records per network, 2 per IP, of 4 networks, the
least recently visited going first. A node on the network leaves its record each
epoch and does not read the answer; a node looking for the network visits every
eighth of an epoch. The meeting points a node visits are listed in section 9.

## 5. The same-segment beacon (protocol)

A UDP datagram to `255.255.255.255:3333` (FROZEN port), sent from the address the
node listens on:

    "333b" || postcard(net: u32, genesis: 32 bytes, identity: 32 bytes, port: u16)

The receiver dials the datagram's source IP at `port`. Unsigned: the node there
must show `identity` and `genesis` in its Hello. A receiver ignores a beacon of
another epoch length or genesis. Vectors: kind `beacon`.

**Default** on; **choice**: `--no-nearby` turns off both sending and listening.

## 6. BitTorrent mainline rendezvous

**Protocol.** The info-hash of a network is

    info_hash = H("333.v2.mainline", genesis)[0..20]

A node walks the mainline DHT (BEP 5) with `get_peers` for this info-hash and
`announce_peer` with its listening port (`implied_port` 0), and offers the peers
found as candidates with no identity. Vectors: kinds `info_hash`, `krpc`.

**Default.** On. A node that needs entry searches every eighth of an epoch. A node
others can dial announces every 25 minutes plus up to 3 minutes drawn from its
operating system, whatever the epoch length: mainline nodes drop an announced peer
after 32 minutes (jech/dht, which Transmission uses) or 45 (libtorrent). Each
announce is one search for tokens, at most 48 `get_peers` and 8 `announce_peer`.
Mainline peers learn that the address runs 333.

**Choice.** `--no-mainline` turns it off.

## 7. Contact file (protocol of the file)

UTF-8 text, one contact per line, `#` starts a comment, blank lines are skipped:

    [IDENTITY@]IP:PORT

`IDENTITY` is the full identity text (`333…`); a contact with an identity must
show it. Names are not resolved. The user gives the file with `--contacts PATH`.

## 8. First contacts (default)

While a node knows the genesis and no node it chose
to dial on its network said Hello for two epochs, it consults its entry sources:
same-segment beacons, a DHT walk from seed addresses, the mainline rendezvous,
meeting points and a contact file. Every eighth of an epoch it dials at most 9
candidates, at most 3 from any one source, ranked inside each source by a secret
drawn from the operating system. A poisoned source fills only its third. A node
that dialled in, a lookup's answer, or a first contact that showed the wrong
identity does not count as a contact, so none of them can quiet the sources.

With one source only, the node still enters, through at most 3 contacts.

A node invited to the network whose genesis it already knows dials its inviter
and its sources side by side: an inviter that is away does not keep it out. A node
that just joined by invitation also consults its sources, with the same
share per source, until one of them gives it a first contact (two epochs at
most), so a hostile inviter is not its only view (design 2.8 rule 1).

## 9. What this program ships (default and choice)

A fresh install finds the network with no settings. The program ships:

| source | built in |
|---|---|
| meeting points | `meet.the333.dev:3330` (the meeting points of known operators; at release only this one) |
| mainline bootstrap | `dht.transmissionbt.com:6881`, `router.bittorrent.com:6881`, `dht.libtorrent.org:25401` (Transmission's list, which holds libtorrent's default) |
| beacons | on |
| mainline rendezvous | on |

Names are resolved when used, off the node's event loop; a name that does not
resolve within 5 seconds gives nothing that time. Contact file entries are never
resolved.

**Choice.** `--meet HOST:PORT`, `--mainline HOST:PORT` and `--seed IP:PORT` add to
the built-in lists; `--no-default-sources` drops both built-in lists;
`--no-mainline` and `--no-nearby` turn those paths off. Another implementation may
ship other lists, or none.

## 10. Neighbours (default and choice)

A node talks to a bounded set of nodes, never to all of them.

- **Choice**: pinned identities always come first; `--neighbours N` sets the size
  (8 by default).
- **Default**, the rest in two halves:
  - Age slots: the identities this node itself counted present longest, in
    classes of powers of two epochs, one per IPv4 /16 on the first pass.
    Verifiable age is the default trust signal: a million fresh identities buy no
    age, only running seen by this node does.
  - Secret slots (Basalt): 4 slots, each with its own secret from the operating
    system, take the candidate ranked first by wide IP group, then site, then
    address. One slot's secret is drawn again every 8 epochs.
- A candidate that cannot be dialled or shows another identity is skipped until
  the next epoch.

**Default: keep asking.** While any leaf of an open epoch is missing, every
sixteenth of an epoch the node asks the next path it has not asked this epoch:
its neighbours, then the missing identity's own node, then the DHT nodes holding
that identity. An eclipse needs every one of those paths hostile.

## 11. Behind a home router (default)

A node that listens on no address of its own and has no Tor module still lets
others dial it, in two ways, so no port forwarding is needed. Nothing of this
runs with a Tor module: Tor never falls back to a direct connection, nor does a
node whose way to connect is gone (`modules.md` section 4). One whose user turned
the kill switch off dials others directly then, and still does neither.

**Router ports (default).** At start the node listens on port 3333 of every
local address (any free port when 3333 is taken) and asks its router for the
same port outside: UPnP IGD (SSDP with TTL 1 on the local segment), then PCP
(RFC 6887 MAP), then NAT-PMP (RFC 6886), at the default gateway only. It asks
for a lease of 2 hours (a UPnP router that grants only permanent maps gets one)
and renews every quarter epoch, from 5 seconds to 10 minutes. It states the
outside address only while the router keeps the map and only when that address
is public (not private, shared 100.64.0.0/10, loopback or link-local: a carrier
NAT's map leads nowhere); when a renewal fails it states no mapped address from
the next record on, and on stop it gives the port back. It holds its first
record until the router answered or a quarter epoch (2 to 15 seconds) passed.

**Doors (default).** A node with no router port keeps one connection open to a
dialable node of the network (its door: a node that states a listening address;
first the door its record states, so a restart opens the same one, then the
oldest as the neighbour choice ranks them, which are the likeliest to stay up;
before 2026-12-05 its neighbours first, so a restart drew a new door and a new
record), sends `Punch::Hold(identity)` on it and gets
`Punch::Open(address seen)`. Its address record then states the door's address
and key with offer 7 (spec/stable.md); a new door later goes in a where record,
like any new address (spec/sample.md 2). A dialler that holds such a record dials
the door, sends `Punch::Ask(identity)`, and the door sends `Punch::Dial(dialler
as seen)` to the node behind it and `Punch::Dial(node as seen)` to the dialler.
Both then open a TCP connection to the other from the port of their connection
to the door at once (simultaneous open), trying for 5 seconds (each try 1.5
seconds, 150 ms apart), and the dialler seals it to the key of the identity it
asked for, so a door that lies only causes a failed dial. The door learns only
the two addresses it sees anyway and the identity asked for, which the dialler
would show the node itself; nothing about either machine travels.

**Limits (default).** A door node holds at most 64 doors, 2 per identity, and
introduces at most 30 diallers a minute per address; a node behind a door
answers at most 30 introductions a minute. A Hold to a full door node gets
`Punch::Shut`. The node behind the door sends TCP keepalives after 4 minutes of
silence, every 30 seconds (home routers drop idle TCP maps after about an hour
at the median, half of them before the 2 hours 4 minutes RFC 5382 asks: Hätönen
et al., IMC 2010); the door node after 10 minutes. A door that closes is
replaced by the next candidate; one that failed is skipped for 2 minutes. A
record with offer 7 never enters the DHT table: the node behind it answers no
DHT questions.

**What it cannot do.** A router that gives each connection a new outside port
(symmetric NAT, some carrier NATs) defeats the simultaneous open; such a node
stays outgoing-only, as before. Punch frames come first on a connection, before
any Hello; a node without this section drops the connection.
