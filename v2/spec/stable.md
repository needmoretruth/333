# 333 v2: the specification

This file specifies 333 v2 as slice 1 builds it: hashing, signatures,
identities, presence chains, framing, capabilities, the network and its records,
counting, storage and the local API.

Every value marked FROZEN can only change by a new version number in the place
that carries it (scheme number, document version, kind number, capability
number, rule number, API version). `spec/vectors/v1.txt` holds test vectors for
this file; `n333-conform check spec/vectors/v1.txt` checks an implementation
against them.

## 1. Hashing

`H(domain, data) = SHA-256(len(domain) as 1 byte || domain || data)`.

`H(domain, a, b, ...)` concatenates the parts without lengths; every caller
passes fixed-size parts. All domains are ASCII strings starting `333.v2.` and
listed in `crates/crypto/src/domain.rs` (FROZEN).

## 2. Signatures

Scheme 1 (FROZEN) is SLH-DSA-SHA2-256s (FIPS 205): public key 64 bytes,
signature 29,792 bytes, pure mode, empty context. The signed bytes are

    len("333.v2.sig") || "333.v2.sig" || scheme (1 byte) || len(domain) || domain || message

so a signature can never be re-read under another scheme or as another kind of
message. A record with a scheme number the reader does not know is not false; it
cannot be counted by that reader.

Keys come from the identity's 32-byte seed. Generation `g` (4 bytes,
big-endian) has `SK.seed, SK.prf, PK.seed = H("333.v2.key.slh", seed, g, i)` for
`i = 0, 1, 2`, given to `slh_keygen_internal` (FIPS 205 Algorithm 18). FROZEN.

Signing is rare (one address record an epoch, one batch record a batch) and
verification is common. On hardware without fast SHA-2, an implementation should
route SHA-2 compression to an accelerator; see `forks/sha2`. Desktop builds use
the CPU's SHA extensions where present.

## 3. Presence chains

An identity proves that it was alive in an epoch by revealing that epoch's value
of a hash chain whose bottom (the anchor) it published earlier. Each value is
the hash of the next one up, so a value is secret until revealed, and once it is
out anybody can compute the values below it, never the ones above.

- Batch seed: `H("333.v2.batch", seed, batch as 4 bytes BE)`. FROZEN.
- Height: 4 to 24 (FROZEN bounds), written in the identity document; 20 by
  default (2^20 epochs a batch, 664 years on the main network).
- Chain of batch `b`, height `h`: the value at position `2^h + 1` is the batch
  seed (never revealed); the value at position `k - 1` is
  `H("333.v2.chain", key, b as 4 bytes BE, k as 4 bytes BE, value at k)` for
  `k = 2^h + 1` down to 1, where `key` is the identity's public key of
  generation 0 (64 bytes, in its document). Position 0 is the anchor. FROZEN.
- Epoch index `i` of a batch (counted from the batch's first epoch) reveals the
  value at position `i + 1`. FROZEN.

The epoch `e` is index `(e - created) mod 2^h` of batch `(e - created) / 2^h`.
The anchor of batch 0 is in the identity document. The anchor of batch `b + 1`
is published in a Batch record signed by the identity while batch `b` still has
values, so an identity has no lifetime.

Every step hashes the key, the batch and the position with the value (the tweak
of SPHINCS+ and FIPS 205): a value of one chain, or of one place in it, is
useless on any other, so nobody can attack all chains at once, and a document
that copies another identity's anchor under its own key gains nothing from that
identity's values. The domain and the key fill one SHA-256 block and 13 bytes
that never change, so an implementation absorbs them once per chain and each step
is one compression.

**Checking.** A node that holds a checked value of an identity at position `j`
of a batch checks a value claimed for position `p > j` by hashing it `p - j`
times and comparing: one hash an epoch for a node that watches the identity
steadily. A node without one hashes down to the anchor: the identity's age within
the batch. No identity is older than its network: a node refuses an identity
made before its genesis was (before `FIRST_DAY`, 2026-11-29 00:00 UTC, until it
has seen the genesis's document), and spends on these long checks no more than a
budget per epoch (program default: 2^17 steps for each identity it may watch,
beyond the first 64 of each check, and an eighth of that per sender). For a
small node (K = 300) that is 39 million steps, about 5.4 minutes of an ESP32-S3
at the 8.3 microseconds a step measured through its SHA driver. On that board a
first check of a 1-year-old identity (1,580 steps) takes 13 ms and of a
100-year-old one 1.3 s.

**Making and revealing.** Making a chain is `2^h + 1` steps. The maker keeps a
value every 4,096 positions (its checkpoints, as secret as the seed until their
epochs pass; not part of the protocol) and reveals an epoch's value from the
checkpoint above it in at most 4,095 steps. Vectors: kind `chain` (the anchor,
the value an index reveals and the value one step below it).

## 4. Identities

The identity document (146 bytes, FROZEN layout):

| field | bytes |
|---|---|
| version (1) | 1 |
| created epoch, BE | 8 |
| batch height | 1 |
| public key of generation 0 | 64 |
| anchor of presence chain 0 | 32 |
| commitment to the next key | 32 |
| nonce | 8 |

The identity is `H("333.v2.ident", document)`. It is unsigned: changing a byte
makes another identity. The network takes an identity only when its hash starts
with the hex digits `333`; `666` and `111` are refused. The nonce is last, so a
search for a fitting nonce re-hashes one block per try.

Text form: bech32m with the human-readable part `333`, 62 characters. The HRP is
inside the checksum, so a 333 identity cannot be mistaken for another bech32m
string. The rule above is on the hash bits, not on the text.

## 5. Frames

On a TCP connection, each frame is

    length (4 bytes BE, counts what follows) || kind (2 bytes BE) || body

The body is postcard. A node must accept frames up to 2 MiB (FROZEN floor) and
skips frames of a kind it does not know. Numbers 100 and above are signed
records, stored and forwarded as the exact bytes received so they verify
wherever they travel. FROZEN numbers:

| number | kind |
|---|---|
| 1 | Hello: epoch length, genesis, version, capabilities, identity, epoch |
| 2 | Pull: an epoch, and the identities whose leaf of it a node lacks, each by its reference (bytes 1 to 8 of the identity) |
| 3 | Leaf: one identity's leaf of an epoch: identity, epoch, chain value (74 bytes as a frame) |
| 6, 7, 8 | Symbols, Difference, Items (set reconciliation) |
| 9 | Bye |
| 10 | Leaves: the answer to a Pull, each the place in the Pull's list and the chain value (34 bytes); a responder holding more than one identity under a reference answers each (at most 4) under that place, and answers every Pull with at least one Leaves frame, empty when it holds none of the leaves |
| 11 | Ask: for seen periods, for `333.txt`, or both |
| 12 | Ages: seen periods (identity, first epoch seen) |
| 13 | File: the bytes of `333.txt` |
| 18 | Range: the part of the record space a node samples, `centre` and `reach` (spec/sample.md) |
| 19 | Show: the identity a dialler expects at the address it dialled (spec/entry.md) |
| 20 | Recent: asks a serving node for what it observed (spec/archive.md) |
| 21 | Observed: the answer to Recent, or its refusal (spec/archive.md) |
| 22 | Prove: an asker's signature that it holds the identity its Hello showed (spec/archive.md) |
| 23 | Take: asks for part of a file of a published snapshot (spec/archive.md) |
| 24 | Part: the answer to Take, or its refusal (spec/archive.md) |
| 102 | Address record |
| 105 | Batch record |
| 107 | Equivocation proof |

Numbers 4, 5, 100, 101, 103, 104 and 106 belonged to designs withdrawn before
release and stay unused. Vectors: kinds `frame`, `hello`, `leaf`, `pull`, `leaves`.

A pull names each identity by its reference, bytes 1 to 8 of the identity (FROZEN):
byte 0 is `0x33` in every identity a node takes, so the reference carries 60 of
its random bits. Two identities share one by chance about once in 10^18 pairs;
making one that shares a given identity's reference takes about 2^60 hashes, and
gains nothing: the responder answers every identity it holds under the reference,
and the asker checks each answer against the full identity it named, so a shared
reference costs one more answer and one failed check, never an honest leaf.

## 6. Capabilities

Each Hello lists capability numbers. A feature is used only when both sides list
it. Unknown numbers are ignored, never refused. Each Hello also carries one
GREASE value of the form `0x?a?a`, which means nothing, so that a node that
refuses unknown numbers breaks at once rather than when a real capability
appears.

| number | meaning |
|---|---|
| 1 | set reconciliation (rateless IBLT) |
| 2 | several records in one Items frame |
| 3 | Range frames (spec/sample.md) |
| 4 | a Show frame follows this Hello; listed only by a dialler that sends one (spec/entry.md) |
| 5 | serves recent records; stated in the address record's `offers`, never in Hello (spec/archive.md) |
| 6 | offers a full archive's snapshot over 333; stated in `offers` only, as 5 (spec/archive.md) |

## 7. The network

**A network is its genesis identity.** The node that makes the genesis is an
ordinary node afterwards. Every signed record is signed under the domain

    bound(domain, genesis) = domain || genesis (32 bytes)

so a record made for one network never verifies in another. Each Hello carries
the sender's genesis; a node that already has a genesis drops a connection whose
Hello names another one ("other genesis") and takes nothing from it. A program
built for one genesis (a pinned genesis) refuses every other. Vectors: kind
`address` (the bound domain), the handshake test in the engine.

**Getting on.** Any connection to a node of the network will do. An invitation
`PIN@IP:PORT` is the easiest: the dialled node's identity text must start with
the PIN, and its Hello names the genesis, which the new node then keeps. Nothing
is recorded about which node a node first reached.

**333.txt.** The program holds only `H("333.v2.file", file)`
(`1bbd6e39...4246a2`, FROZEN). A node without the file asks a peer of its
network (Ask) and keeps the File only when it hashes right. Until it holds the
file a node publishes nothing of its own. The node making the genesis supplies
the file itself.

**Records.**

- Address (102): rule number, epoch, the identity document, an optional
  address to dial, and `offers`: the capabilities the node serves with a number
  each (`(cap u16, epochs u32)`, spec/archive.md), empty for most. Signed by
  the identity under `bound("333.v2.rec.addr", genesis)`. This is how an identity enters a network's records: a node watches
  an identity once it holds a valid address record of it. A node signs at most
  one an epoch; only the newest is kept.
- Batch (105): identity, batch number, the anchor of that batch's chain. Signed under
  `bound("333.v2.rec.batch", genesis)`.
- Equivocation (107): two records of one kind by one identity with one sequence
  number (the address epoch, the batch number) and different bodies, in byte
  order. It is unsigned: the two signatures are the proof, and anyone can check
  it. For one sequence number the first record a node took stays (first seen
  wins); a contradicting second one becomes this proof, which spreads like any
  record. It changes no count. Vectors: kind `equivocation`.

Records of a kind with a sequence number merge by "newest wins, a contradiction
becomes a proof"; every other set is a union. Both commute, so nodes that hear
records in different orders end with the same records.

**Rules.** Every record names its rule number (base rule 1, FROZEN). Each
operator's software chooses its rules. A node takes only records of rules its
software knows; a record of any other rule is excluded: not read as silence or as
false, so it counts against nobody. Nothing switches on by counting who is ready.

**Randomness.** No value shared between nodes decides anything. Each node uses
only its operating system's generator for what it chooses (which peers to dial,
signature randomizers).

## 8. Counting

Each node counts by what it received itself, by its own clock. Nobody reports
anybody's absence, and no node's count is read by another.

- **C1 present.** Identity Y is present in epoch `e` for this node if this node
  received Y's chain value of `e`, and it checked (section 3), during epoch `e`
  or `e + 1`. Which peer sent it does not matter. A node counts only the epoch
  whose value it received: that a later value lets anyone compute an earlier one
  counts for nothing, and a value received after its window cannot fill a past
  epoch.
- **C2 absent.** Y is absent in `e` if this node watched Y through `e` and had no
  such value when `e` closed. Epoch `e` closes when epoch `e + 2` begins. Epochs a
  node did not run through are not marked either way.
- **C3 standing.** Present in at least two thirds of the marked epochs of the last
  333. A display; no rule reads it.

**Watching.** A node watches at most K identities (program default 3,000 on a
PC, 300 on a small board), plus the identities its user pins and its own, which
are always watched. While it heard of no more than K it watches all of them and
counts the network exactly. Beyond K it watches the K whose address records lie
nearest its centre and estimates the rest from them: `spec/sample.md` (the rule,
what an attacker cannot do and what it can do at a cost, and the measurements).
It pushes its own leaves each epoch to the pinned identities, to the nodes whose
centres lie nearest each of its own record keys (they sample it), and to a few
its peer policy picks; it pulls the leaves it lacks of the open epochs, those of
the current epoch only once it is 4 seconds old (at most a sixteenth of the epoch)
unless the node did not run at the epoch's start: clocks turn and pushes arrive
meanwhile, and a leaf counts in its epoch or the next, so the wait changes no
count. A leaf asked of a peer is not asked of the same peer again until its
answer is back or 5 seconds pass. Of each
watched identity it keeps only the newest value it checked: it checks the next
one with a hash, and answers a pull of an epoch it counted by hashing that value
down. Records spread by set reconciliation, restricted to the sampled ranges.

## 9. Storage (n333-store-fs)

Records live in append-only logs: `inception.log`, `address.log`, `batch.log`,
`equivocation.log` and one `leaves-<epoch>.log` per epoch, dropped once the epoch
has closed. Each entry is a 4-byte BE length and the record bytes. The node keeps
only offsets in memory (8 bytes a record). A torn last entry from a crash is cut
off when the log is opened. Single values (the genesis and its creation epoch,
`333.txt`, the watch table, the newest checked chain value of each watched
identity, seen periods, the checkpoints of a local identity's chain) are files
written by rename.

## 10. The local API, version 1

A running node listens on the Unix socket `control.sock` in its home directory,
which only its owner can open. A client connects, writes one request line, and
reads until the node closes the connection. The answer starts with the line
`api 1`; then lines of `key value`.

| request | answer lines |
|---|---|
| `status` | `now`, `epoch`, `net` (epoch length in seconds), `genesis`, `active` (present last epoch), `watched`, `limit` (K), `file` (0 or 1), `joining` (0 or 1), `bytes-per-identity`, optional `refused` (`pin`, `genesis` or `no-network`), `neighbours` (the neighbours chosen this epoch), `dht-nodes`, `estimate` (present last epoch in the whole network by this node's sample), `held` (the sample it rests on), `exact` (1 while the node watches everybody it heard of, so `estimate` is a count), `took-leaf` (how many nodes took a leaf of this node's identities this epoch so far), `took-leaf-before` (the same in the epoch before), `address` (the address this node states in its address record, or `-`; with a Tor module only the onion address, and none until the module reports it), optional `stated-address` (the address the record of this epoch still states when it is not `address`: one address record an epoch, so `address` takes over at the next epoch), `contact-age` (seconds since a node this node dialled, or its inviter, last answered, or `-`), `reached-age` (seconds since a node of the network last dialled this one and said Hello, or `-`; status only, entry never rests on it), any `first-contacts <source> <n>`, and one `identity <text> key=value ...` line per watched identity with `local`, `seen` (epochs from the first this node saw it to the current one, both counted), `present`, `absent`, `standing`, `now` (present this epoch), `reachable`, `duplicity`. With a Tor module: `transport <name> ready=0\|1 [socks=IP:PORT]`. `served bytes=N refused=N bytes-before=N refused-before=N` (serving recent records in this epoch and the one before, spec/archive.md). Per attached module: `module <name> version=V state=waiting\|starting\|running ready=0\|1 restarts=N`, and any `module-problem <name> <text>` and `module-notice <name> <text>` it reports (`modules.md`) |
| `invite` | `invite <pin>@<ip:port>`, or `invite -` when nobody can dial this node |
| `servers` | `net`, `genesis`, `epoch`, then `server <identity> <address> <epochs>` per watched identity whose address record offers serving recent records (spec/archive.md) |
| `stop` | `stopping`; the node then exits |
| `reload` | `reloaded` after the node read its modules and their settings again (starting, restarting and stopping modules to match), or `restart` when a Tor module came or went, which changes how the node listens and dials: the caller restarts the node |

Any other request is answered `error unknown request`. Keys a client does not
know are to be ignored; new keys may appear within version 1.
