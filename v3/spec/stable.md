# 333 v3: the specification

This file specifies 333 v3 as slice 1 builds it: hashing, signatures,
identities, presence chains, framing, capabilities, the network and its records,
counting, storage, the local API, tags, how the network leaves a hash
family without stopping (section 12), and how a node runs where it cannot
open TCP: in a browser tab or a free Worker (section 13).

Every value marked FROZEN can only change by a new version number in the place
that carries it (scheme number, document version, kind number, capability
number, rule number, API version, counts version). `spec/vectors/v1.txt` holds
test vectors for this file, and `spec/vectors/nodes.txt` those of an identity's
nodes and the official counts (sections 4.2 and 8), `spec/vectors/bridge.txt`
those of bridges, suites and crossings (section 12), and `spec/vectors/offline.txt`
those of `spec/offline.md`; `n333-conform check FILE`
checks an implementation against them.

## 1. Hashing

`H(domain, data) = SHA-256(len(domain) as 1 byte || domain || data)`.

`H(domain, a, b, ...)` concatenates the parts without lengths; every caller
passes fixed-size parts. All domains are ASCII strings starting `333.v2.` and
listed in `crates/crypto/src/domain.rs` (FROZEN). The v2 in a frozen string is
the name the protocol had when the string was frozen, so it stays.

This is the hash of family 1 (SHA-2). Section 12 names two more, family 2
(SHA3-256) and family 3 (BLAKE2s-256), with the same framing: `H_f(domain,
data) = hash_f(len(domain) || domain || data)`. Everything this file says of
`H` without a family is family 1.

## 2. Signatures

Scheme 1 (FROZEN) is SLH-DSA-SHA2-256s (FIPS 205): public key 64 bytes,
signature 29,792 bytes, pure mode, empty context. The signed bytes are

    len("333.v2.sig") || "333.v2.sig" || scheme (1 byte) || len(domain) || domain || message

so a signature can never be re-read under another scheme or as another kind of
message. Scheme 2 (FROZEN) is SLH-DSA-SHAKE-256s, the same sizes, and schemes 3
and 4 are an identity's one-time bridges in SHA-3 and BLAKE2s (section 12.2);
each signs the bytes above with its own number. A record with a scheme number the reader does not know is not false; it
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

- Batch seed: `H("333.v2.batch", chain seed, batch as 4 bytes BE)`, where the
  chain seed is the seed itself for an identity's first node and the node's
  chain seed for any other (section 4.2). FROZEN.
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
checkpoint above it in at most 4,095 steps. Checkpoints that are missing or do
not read are made again from the seed (`2^h + 1` steps, 8 KB held) and used only
when they end in the anchor the network holds, so losing them never silences a
name or reveals another chain's value. Vectors: kind `chain` (the anchor,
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

Documents of version 2 (242 bytes) and 3 (277 bytes) carry bridges and are
in section 12.5. Builds from 0.12 make version 2 before a switch and version
3 from it; a document of version 1 moves to one of version 3 before the
switch (12.4).

The identity of version 1 is `H("333.v2.ident", document)`; of versions 2 and
3 it is `both("333.v2.ident", document)` (12.1). It is unsigned: changing a
byte makes another identity. The network takes an identity only when its hash
starts with the hex digits `333`. The nonce is last, so a search for a
fitting nonce re-hashes one block per try.

Text form: the hash itself, 64 lowercase hex digits, so every name starts with
`333` and a hash that starts with nine 3s is a name that does. Programs read it
in either case. The text carries no check digits: a program that takes one from
a person ignores spaces and says when the length is wrong, a character is no
hex digit or it does not start with `333`; a wrong digit in its place makes a
name nobody has. (Until 0.333.3 names were written in bech32m.)

### 4.1 The backup: rotation and retirement

Anyone who copies a node's files can run its identity; nothing can stop that.
What the owner can do is make the copy worthless: move the identity to a key the
copy does not hold (a rotation), or end the identity for good (a retirement).
Both need a key no node holds.

**The backup** is 32 random bytes from the operating system, made with the
identity and shown to the user as bech32m text with the human-readable part
`333backup` (68 characters; shown in groups of four, spaces and case are ignored
when it is typed back). Everything else comes out of it one way (FROZEN for
document version 1):

- the seed of the rotation made in epoch `e`: `H("333.v2.backup.seed", backup,
  e as 8 bytes BE)`; the identity is made with the seed of `e = 0`;
- the recovery key: generation 0 (section 2) of the seed
  `H("333.v2.backup.recover", backup)`. The document's commitment to the next key
  is `H("333.v2.next", recovery public key)`.

A node runs on its seed (with the identity's document and newest rotation
record) and never needs the backup or the recovery key. Where the backup is kept
is the program's and its user's choice, and no other node can tell. Whoever holds
it can rotate, retire and restore the identity and move it to another name (12.9),
so a copy of a node's files that does not have it gives a thief none of the four. `333-nano` and 333 Standard
offer three places, changed at any time (`333-nano backup keep`): a file of its
own outside the node's folder, `333-backups/NAME.txt` in the user's home folder,
readable by that user only (the default: a copy of the node's folder leaves it
behind, and it is still there to restore from when that folder is lost, so both
offer the names saved there when a computer without a node is to get one; the
file of a retired name becomes `NAME-retired.txt` and is not offered); the
node's folder (what is used where no such file can be written); and nowhere on the
computer. The user has one secret to look after: losing it changes nothing in
daily use and only takes rotation, retirement, moving and restoring (section 4.3)
away.
Vectors: kind `backup`.

Since 0.12 the recovery key no longer moves a key under the same document
(kind 108 is refused, 12.3). It moves the identity once, to a new name with a
document the backup alone makes, by a crossing signed by the recovery key
(section 12.4); `333-nano rotate`, `retire` and `restore` start with that move
for an identity whose document is of version 1, and from the new document on it
rotates, retires and restores by the backup's recovery bridges like any other
(section 12.5). A retirement of such an identity is the move and, sent with it,
the retirement of the new name.

An identity made before backups (document version 1 with the commitment to
generation 1 of its own seed) has no backup: whoever holds its seed holds its
recovery key too. It can be retired, by its owner or by a thief, and should not
be rotated (a thief could rotate it back), so `333-nano` offers only `retire` for
it, after the user types the identity: the same move, signed by the key of
generation 1 of its seed to a document its seed makes in place of a backup,
then the retirement of the new name.

The method is versioned by the record's rule number (section 7): a later rule can
bring another derivation or another kind of recovery (several keys, a threshold)
for new documents, and nodes keep checking the old one for old identities.

### 4.2 Nodes of one identity (document version 1)

One person or server may run many nodes under one identity, in one process or
on many machines. Each node is a believer of its own: it has its own document
and its own presence chain, sends its own leaf each epoch and is counted on its
own (section 8). What makes several nodes one identity's is the key: every
node's document carries the identity's signing key and its commitment to the
next key, and its records are signed with that key, which only the identity's
holder has. So no one can pass a node off as somebody else's, and a node can
show which identity it belongs to without telling anything about its machine.

- **Node number.** The upper four bytes of a document's nonce (read BE) are its
  node number. An identity's first node has number 0 (its nonce search starts
  at 0); a further node's nonce search starts at `n * 2^32` for a number `n >= 1`
  (`333-nano` draws it at random, so nodes made on different machines do not
  meet) and stays below `(n + 1) * 2^32`. FROZEN for document version 1. A
  search for a name with more 3s (4.4) that runs out of a number's `2^32`
  nonces goes on at the next number with that number's chain; nothing checks
  the number, it only picks the chain seed below.
- **Chain seed.** Node 0 makes its chains from the seed itself; node `n >= 1`
  from `H("333.v2.node.chain", seed, n as 4 bytes BE)`, with `seed` the seed
  the identity signs with. Its batch seeds come out of the chain seed as in
  section 3. FROZEN for document version 1. A further node has its own created
  epoch and anchor, so its own identity hash.
- **Who is whose.** Documents whose records are signed by one key now (the
  document's key, or the key of its newest rotation) are nodes of one identity.
  Nothing else about the grouping is on the wire: no new record kind, no new
  field.
- **Contacts.** A node chooses among identities, not nodes, whom to contact:
  of the nodes of one identity only one, the oldest by the neighbour choice's
  age (ties: the smaller identity hash), is a candidate neighbour and may be
  kept past K as one (default). A node that pins an identity, or runs it, keeps all its
  nodes it hears of beyond K, and pins all of them as neighbours, so it sees all
  their chains; a node answering Find for one of its own nodes adds the address
  records of up to 4 more nodes of the identity (default).
- **Equivocation** stays per document: two address records of one epoch for one
  node contradict; records of different nodes do not.

Rotation and retirement cover the nodes of an identity together: they share the
commitment, so the backup's recovery key signs one record for each node's
document (section 7.5), each moving the node to the one new seed and its own
new chain from it. A node on another machine holds only the seed it was made
from: it falls quiet when it hears of its rotation, like any node holding an
older seed, until it is made again from the new one. Vectors: kind `node`.

**Running them.** `333-nano node add [N]` makes nodes in the home's process
(while it does, the home's file `adding` says `want N` and `made N`, and a file
`adding.stop` ends it with those made so far; the node pauses once, to store them),
`node list` names them, the identity's first one first, and `node remove NAME`
stops running one: its files go to the home's folder `removed-nodes`, and to the
network it is a node that was switched off. The first node is the name itself
and is not removed. `node copy FILE` writes the seed, the document and the
newest rotation, which is all another computer needs (`--node FILE`): not the backup, and not the
first node's bridges, since every node makes its own. 333 Standard does the four
under "My nodes". What a node takes is measured where it runs (`node-holds`,
section 10), never read from here: with a hundred more in a process of one, each
took about 4 KB of its memory and 39 KB of its disk, and each one's prayer and
address record went to the neighbours once an epoch. The connections, the watch
list and the program are shared.

### 4.3 Restoring from the backup

A node whose folder is lost (a failed disk, a deleted folder, a new machine)
runs its identity again from the backup alone; the user remembers nothing else,
not even the name. Every document of an identity carries a commitment only its
backup makes, and the network keeps the documents:

- a document of version 2 or 3 commits to the backup's recovery bridges
  (section 12.5), and a crossed document keeps them;
- a first document of version 1 made with a backup commits to the backup's
  recovery key (section 4.1);
- the document an identity of version 1 moved to by its backup's recovery key
  (section 12.4) commits to the backup's recovery bridges;
- a further node of an identity of version 1, and the document such an
  identity moved to by its node key before a switch (section 12.4), commits to
  the recovery bridges of the backup's first seed (`e = 0`), which stands for
  the backup there.

`333-nano restore`, told how to connect (through a Tor module or the VPN lock set
before, or `--direct`; `modules.md` section 4), runs a node with no identity, which
enters the network like
a newcomer (by an invitation, the genesis or the home's settings) and fills its
watch (section 7.5, Answers). It asks its local API for the documents carrying
one of these public values (`seek`); a document that is the ancestor of another found
one is left out. Once the set has stayed the same for 30 seconds (at most 10
minutes), the node stops and each found document is moved by a recovery
(kind 110) to the generation above the highest any of them is at, signed by
the bridges of the backup (or of its first seed, as the document commits); a
document of version 1 is moved by the backup's recovery key to a new name
instead (section 12.4), which the restoring node takes at once. The new home
runs every node of the identity on the seeds and roots of that generation, or
of the new name, all derived from the backup, and sends the records when it
starts.

What that does to a copy of the lost folder is what a rotation does: the copy
holds the old seed and the old roots, the nodes that hear of the recovery stop
counting it, and it cannot move the identity back, since the recovery bridges
come from the backup only. A node of the identity on another machine falls
quiet too until it is made again from the restored home (`node copy`).
Standing is what other nodes saw of the name's leaves, so it carries over: the
name and its history stay, only the key changes. Each restore takes a
generation, 30 at most, as each rotation does.

An identity whose first document is of version 1 has no recovery bridges: the
restore moves it to a new name and key the backup alone makes (section 12.4).
The others carry what they saw of the old name over to the new one at the
first epoch after the move, and from then on do not watch the old name again,
so a copy of the lost folder, which runs the old name with the old seed, stops
counting as they hear of the move; it cannot win the name back with its node
key, since a move by the backup wins over one by the node key. A further node
of such an identity commits to the recovery bridges of the backup's first
seed, which a copy of the folder holds too: its recovery moves it to a key such
a copy can make as well, so to cut a deliberate copy off, retire it and make it
again from the restored home (`node add`, `node copy`). The roots of a further
node of such an identity are random and not restored. An identity made before
backups cannot be restored. A node finds a
document only if it watches it: in a network larger than its watch (K, section
8) it may not, and pinning the name (when known) or a larger K helps.
Equivocation proofs never change a count, so a restore costs a believer nothing.
Tested: `crates/engine/tests/restore.rs`; in the lab: `n333-lab restore` and,
by hand in 333 Standard, `n333-lab restore-window`.

### 4.4 Marks

A program default, not a rule: nothing the network decides reads it. A name's
mark is how many hex digits `3` its hash starts with, divided by three
(`MARK_STEP`, `n333_wire::Identity::mark`): every name the network takes has
step 1 (`333`), one that starts with six 3s step 2, nine step 3, and so on,
one step for every three more without end. Programs show a mark of step 2 or
more in the name itself, whose text starts with those digits: where a name does
not fit whole it is cut behind all its 3s and six more digits, never before its
twelfth (`n333_wire::name_start`). The
local API gives the exact count (`threes`, section 10). A mark gives no
power: counting, the sample, neighbours and serving treat every name the
same. It shows that someone spent the computing to find the name, and lets a
name be told apart at a glance (11-29 B39).

Each try is one hash of the document's last block per family (section 4), so
each 3 more takes 16 times as many tries: `16^N` on average for `N` threes.
Measured with `cargo run --release -p n333-run-std --example naming_speed`
(2026-12-12, names of version 2, which name in two families, as version 3):

| machine | names a second | 6 threes | 9 threes | 12 threes | 15 threes |
|---|---|---|---|---|---|
| Ryzen 5 7500F, one thread | 2.0 million | 8 s | 9.5 h | 4.5 years | 18,000 years |
| Ryzen 5 7500F, 12 threads (busy desktop) | 7.4 to 8.7 million | 2 s | 2.2 to 2.6 h | 1.0 to 1.2 years | 4,200 years |
| Ryzen 5 PRO 4650G, 12 threads | 8.7 million | 2 s | 2.2 h | 1.0 year | 4,200 years |

**Making one.** `333-nano --threes N` (with `begin`, `join`, `enter` or `node
add`) and the first run of 333 Standard search on every thread of the
machine but one (on all of a machine with two), say first how long that takes on
average, to the second, at the speed they measure there, and stop at the user's
word (Enter; Standard's button, through the file `naming.stop` in the home) with
the best name found; with `quit` in that file, with none. So does
`333-nano move --threes N`, which looks while the node runs and then goes on
under the name found (12.9). Both say more when the average is over six hours;
Standard asks again over a day and once more over a week, and neither refuses.
Standard offers 3 to 16, since the `2^64` nonces of a document hold one name
with sixteen on average. The search takes nonces
in order from the node's number times `2^32` in chunks of `2^16` that the
threads share, and ends at the first chunk holding a name with `N` threes once
every chunk before it is done: so a search that runs to its end finds the
first nonce with `N` threes, whatever the threads and however often it
stopped and went on. A number's `2^32` nonces hold too few for nine 3s (one
chance in 16 per number), so the search goes on into the next numbers (4.2).

**Across a switch.** A crossing makes a new name (12.4), which would start the
mark over. Once a release names a switch, everything in the document a
crossing (or the move of a document of version 1) will make is known but its
nonce. So a running node searches ahead, on half of one thread, for each of
its identities of step 2 or more, for a nonce that keeps the step (the threes
of the old step, `3 * step`), keeps where it stands in its journal
(`named-<old name>`) and goes on from there after a restart; the crossing
takes the nonce found, the best one so far when the search has not ended.
At the speeds above a step-3 name is found in about a day on half a thread,
and a release names its switch weeks ahead; a name of step 4 or more keeps
its step only if its owner searches as long again (`333-nano --threes`
cannot do it for a crossing yet), else it crosses with the best found. A
document of version 1 of step 2 or more makes its move once its search ended,
or from two epochs before the switch with the best found. A board's computer
searches for the board, on every thread, when it makes the board's steps
(12.4). A name of step 1 needs
no search: the first nonce that makes it start with `333` keeps its step.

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
| 25 | Seal: one handshake message of a sealed connection (section 5.1); its body is the raw message, not postcard |
| 26 | Resume: one message of a resumed sealed connection (section 5.2); its body is the raw message, not postcard |
| 27 | Punch: a door between a node behind a router and its diallers (spec/entry.md section 11); variants by index: Hold(identity), Open(address seen), Ask(identity), Dial(address), Shut |
| 28 | Tag: one identity's tag of an epoch, pushed after its Leaf (section 11) |
| 29 | Tags: tags answering a Pull, each at the place of the identity the Pull named (section 11) |
| 30 | History: asks a node that keeps its past windows for what it observed in one of them; answered by an Observed (spec/archive.md, capability 9) |
| 31 | Carry: every frame of a connection that carries letters; the first one takes the Hello's place (spec/messages.md, capability 11) |
| 102 | Address record |
| 105 | Batch record |
| 107 | Equivocation proof |
| 108 | Rotation record: a rotation or a retirement (section 7.5) |
| 109 | Where record: an identity's new address while its address record otherwise stands (section 7) |
| 110 | Recovery: the backup moves an identity to a new key generation or retires it, signed by every recovery bridge (section 12.5) |
| 111 | Crossing: an identity moves to the switch's suite, signed by every bridge it holds (section 12.4) |
| 112 | Collision: two inputs one hash family gives one digest, signed by nobody; it names a switch by itself (section 12.4) |
| 113 | Forgery: a signature under a scheme's canary key, which nobody holds; it names a switch as a collision does (section 12.4) |

Numbers 4, 5, 100, 101, 103, 104 and 106 belonged to designs withdrawn before
release and stay unused. Vectors: kinds `frame`, `hello`, `leaf`, `pull`, `leaves`.

A pull names each identity by its reference, bytes 1 to 8 of the identity (FROZEN):
byte 0 is `0x33` in every identity a node takes, so the reference carries 60 of
its random bits. Two identities share one by chance about once in 10^18 pairs;
making one that shares a given identity's reference takes about 2^60 hashes, and
gains nothing: the responder answers every identity it holds under the reference,
and the asker checks each answer against the full identity it named, so a shared
reference costs one more answer and one failed check, never an honest leaf.

### 5.1 Sealed connections

A connection is sealed (encrypted and authenticated) when both ends can and
want to; otherwise it is plain and works as before. Sealing changes nothing above
the frames: a sealed connection carries exactly the frames a plain one carries.
The first frame tells which it is: a Hello starts a plain connection, a Seal
frame a sealed one, so no capability is needed. A node of a build before sealing
answers a first frame that is not a Hello with a Bye (section 5), which lets a
sealing node fall back.

**The handshake (FROZEN).** The dialler sends first. Four messages, each the
body of one Seal frame (kind 25):

| # | from | layer | Noise tokens | bytes |
|---|---|---|---|---|
| 1 | dialler | outer | `e` | 32 |
| 2 | answerer | outer | `e, ee, s, es` | 96 |
| 3 | dialler | inner, sealed with the outer keys | `e` (ML-KEM-768 encapsulation key) | 1,216 |
| 4 | answerer | inner, sealed with the outer keys | `ekem` (ML-KEM-768 ciphertext) | 1,120 |

The outer handshake is `Noise_NX_25519_ChaChaPoly_SHA256`, the inner one
`Noise_pqNN_MLKEM768_ChaChaPoly_SHA256` (PQNoise), both with the prologue
`333.v2.seal` and empty payloads. When the outer handshake ends, the inner one
calls `MixHash("clatter.hybrid_dual_layer.outer")` and then
`MixKeyAndHash(h)` with the outer handshake hash `h`; messages 3 and 4 are
encrypted with the outer transport keys (each direction's own key, nonce 0, empty
associated data). This is the dual-layer hybrid handshake of clatter 2.3
(`HybridDualLayerHandshake`), so its two-layer construction is not ours to get
wrong. The connection's keys are the inner handshake's: they come from both
X25519 and ML-KEM, so a recorded connection stays closed to anyone who breaks only
one of them, a future quantum computer included. Sizes: message 2 is 32 + 48
(the static key, sealed) + 16 (the payload tag); messages 3 and 4 are 1,184 and
1,088 bytes of ML-KEM plus the inner and the outer tag. With frame heads a
handshake is 2,488 bytes on the wire, two round trips. Vectors: kind `seal`.

**After the handshake.** Each side sends the bytes of its frames (Hello first)
as chunks: `length (2 bytes BE, counts what follows) || ChaCha20-Poly1305
ciphertext and its 16-byte tag`, at most 65,519 plaintext bytes and never none;
the nonce is the number of chunks this side sent before, from 0, and the
associated data is empty. Chunk boundaries mean nothing. A chunk that fails to
open (changed, cut, moved, repeated, or from another connection) ends the
connection, and nothing in it is taken.

**Keys.** The answering node shows a static X25519 key (`s`). A node that seals
names that key in its address record (`key`, section 7), next to its address. A
dialler that dials the address of a record naming a key checks, between messages
2 and 3, that the answering node showed that key, and ends the connection before
message 3 otherwise. An address that comes without a record (an invitation, a
seed, a DHT answer, a contact file, a meeting point, a beacon) takes whatever key
the answering node shows, and the dialler checks it afterwards: once it holds the
address record of the identity the answering node's Hello names, a record that
names another key than the one shown, or a key when the connection is plain, ends
the connection. A node that follows an invitation asks for that record at once
(section 7, getting on).
Every other key is new for each connection, on both sides, so two connections
share no key material and a static key taken from a node later opens none it made
before. The program derives the static key from its first identity's seed,
`H("333.v2.seal.key", seed)` as the X25519 secret (a program choice, not FROZEN).

FROZEN because two programs must agree byte for byte: a change takes a new kind
number for the first frame, never a change of kind 25.

**Modes (a program setting, `encrypt`).**

| mode | dials | answers | states a key |
|---|---|---|---|
| `on` (default) | sealed to every address whose record names a key, and nothing else there (never plain); plain to an address whose record names none; sealed to an address without a record, again plain if the answer is not a Seal frame or the connection ends before one | a Seal frame first: sealed; a Hello first: plain | yes |
| `only` | sealed only; never an address whose record names no key (it keeps no such address) | a Hello first ends the connection | yes, and that it seals only |
| `off` | plain; never an address whose record says it seals only (it keeps no such address) | plain (a Seal frame first gets a Bye, as from an older node) | no |

A node keeps only addresses it can get through to: besides the two rules in the
table, an onion address only when it dials through a Tor transport. Each address
it kept and could not reach would cost a dial in vain every time it picked it as
a neighbour or a path. Tested in `crates/engine/tests/seal.rs` and `tor.rs`.

A node in mode `only` still counts the plain nodes: their leaves reach it through
the sealing nodes that talk to both.

**What a man on the path can still do.**

- Watching only, in any mode: he sees the two addresses, when they talk and how
  much (chunk lengths follow frame lengths; nothing is padded), and that it is
  333 (the four handshake sizes are plain to see). He sees no identity, genesis,
  leaf, record or document.
- Changing bytes: any changed, dropped, moved or repeated chunk ends the
  connection; he can cut connections, as he always could.
- Mode `on`, an address whose record names a key: he cannot answer for that
  key, and a dialler with a key never falls back to plain, so he can only cut.
- Mode `on` or `only`, an address without a record (the first contact through
  an invitation, a seed or a DHT answer): he can answer as the man in the middle,
  and in mode `on` also answer with a Bye so the dialler tries again plain
  (downgrade). He is found out once the dialler holds the record of the
  identity he answered as, and the connection ends then.
  - An invitation: the PIN checks the identity and the inviter's own record,
    asked for right after the Hellos, checks the key; the newcomer says nothing
    else first. He reads a Find and the Hellos, never what the newcomer watches.
    To pass he would need an identity that starts with the PIN and is a member
    of the network.
  - A seed or a DHT answer: nothing to check before the records arrive (usually
    in the first reconciliation), so he can read that connection until then.
  The records the newcomer then holds name keys, and its later dials are
  authenticated.
- Mode `only`: no downgrade (a Bye or a cut ends the attempt, nothing goes plain).
- Mode `off`: everything plain, as before sealing.

Through Tor the connection is sealed inside Tor's own encryption; the onion
address already authenticates the answering node.

### 5.2 Resumption

A node that sealed a connection with another opens the next one with two short
messages instead of the full handshake, and keeps the ML-KEM protection: the key
it resumes with comes from the last full handshake.

**Tickets (FROZEN).** Every finished handshake, full or resumed, leaves both
sides one ticket: `HKDF(ck, "333.v2.seal.resume")`, the Noise HKDF with the
handshake's last chaining key `ck` (the inner one, for a full handshake), gives
two 32-byte outputs; the ticket's id is the first 16 bytes of the first, its key
the second.

**Messages (FROZEN).** Each is the body of one Resume frame (kind 26):

| # | from | Noise tokens | bytes |
|---|---|---|---|
| 1 | dialler | the ticket's id, then `psk, e` | 16 + 48 |
| 2 | answerer | `e, ee` | 48 |
| 2 | answerer | nothing: it holds no such ticket | 0 |

The pattern is `Noise_NNpsk0_25519_ChaChaPoly_SHA256` with the prologue
`333.v2.seal`, the ticket's key as the psk and empty payloads. After message 2
the connection carries chunks as in section 5.1, with the keys of this handshake.
After an empty message 2 the dialler sends message 1 of a full handshake on the
same connection and expects the static key the ticket was made with. With frame
heads a resumption is 124 bytes, one round trip. Vectors: kind `seal`
(`resume_*`, `next_ticket`).

**What it keeps.** Reading a recorded resumption takes the ticket's key, which
comes from the X25519 and ML-KEM secrets of the last full handshake. Both
sides' fresh `e` keys give each resumption its own keys, a replayed message 1
included. A ticket opens one connection, the next ticket cannot be turned back
into the one before, and a ticket taken from a node opens no connection made
before it. The answering node shows no static key: only the node that made the
ticket with the dialler holds its key.

**Keeping tickets (a program choice, not FROZEN).** A ticket is used once. The
dialler keeps tickets by the address it dialled (at most 3 an address, 512 in
all), the answering node by id (1,024); past that the one lapsing first goes.
Every ticket lapses 7 days after the full handshake it comes from (a resumption
hands that time on; 7 days is the most TLS 1.3 allows a ticket), so two nodes
make a full handshake at least once a week. A day would cost a small node with
16 steady peers about 9 KB an epoch in full handshakes, as much as watching 300
identities; a week costs about 1.3 KB.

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
| 7 | the record's address is a door, not this node: dial it and ask for this identity (Punch, spec/entry.md section 11); stated in `offers` only, epochs 0 |
| 8 | takes Tag and Tags frames (section 11); a node that leaves it out is sent none |
| 9 | keeps its past windows of what it observed and answers History (version 1); stated in `offers` only, with how far back it reaches (spec/archive.md section 1.1) |
| 10 | takes recoveries and crossings (kinds 110 and 111, section 12); a node that leaves it out is sent neither |
| 11 | carries letters (version 1); stated in `offers` only, epochs 0, while the module that does it runs (spec/messages.md section 2) |
| 12 | takes a crossing the backup of a document of version 2 or 3 signed (a move to a new name, version 1, section 12.9); a node that leaves it out is sent none |

## 7. The network

**A network is its genesis identity.** The node that makes the genesis is an
ordinary node afterwards. Every signed record is signed under the domain

    bound(domain, genesis) = domain || genesis (32 bytes)

so a record made for one network never verifies in another. Each Hello carries
the sender's genesis; a node that already has a genesis drops a connection whose
Hello names another one ("other genesis") and takes nothing from it. A program
built for one network (its id a constant of the release, 12.5) refuses every
other. Vectors: kind
`address` (the bound domain), the handshake test in the engine.

**Getting on.** Any connection to a node of the network will do. An invitation
`PIN@IP:PORT` is the easiest: the dialled node's identity text must start with
the PIN, and its Hello names the genesis, which the new node then keeps. A new
node that seals then sends a Find for the inviter's identity and checks the key
its address record names against the key the connection showed (section 5.1);
it sends nothing else until that passes, and drops the connection otherwise. The
invitation stays as it is: the PIN is enough to find the record. Nothing
is recorded about which node a node first reached.

**333.txt.** The program holds only `H("333.v2.file", file)`
(`1bbd6e39...4246a2`, FROZEN). A node without the file asks a peer of its
network (Ask) and keeps the File only when it hashes right. Until it holds the
file a node publishes nothing of its own. The node making the genesis supplies
the file itself.

**Records.**

- Address (102): rule number, epoch, the identity document, an optional
  address to dial, an optional static key for sealed connections (32 bytes,
  section 5.1), never without an address, whether the node takes sealed
  connections only (one byte, 1 for mode `only`, never 1 without a key), and
  `offers`: the capabilities the node serves with a number each (`(cap u16,
  epochs u32)`, spec/archive.md), empty for most. With offer 7 the address and
  key are those of a door node and the node behind it is met through it
  (spec/entry.md section 11); such a record never enters the DHT table. Signed by the identity under
  `bound("333.v2.rec.addr", genesis)`. This is how an identity enters a network's records: a node watches
  an identity once it holds a valid address record of it. A node signs at most
  one an epoch; only the newest is kept. A node that takes no connections (no
  listening address; behind a Tor module, no onion address yet) states neither
  an address nor a key, and announces itself nowhere (beacons, mainline DHT,
  meeting points): without Tor, others learn where it runs only from the
  connections it opens itself. Tested in `crates/engine/tests/seal.rs`.
- Batch (105): identity, batch number, the anchor of that batch's chain. Signed under
  `bound("333.v2.rec.batch", genesis)`.
- Equivocation (107): two records of one kind by one identity with one sequence
  number (the address epoch, the batch number) and different bodies, in byte
  order. It is unsigned: the two signatures are the proof, and anyone can check
  it. For one sequence number the first record a node took stays (first seen
  wins); a contradicting second one becomes this proof, which spreads like any
  record. It changes no count. Vectors: kind `equivocation`.

- Rotation (108): section 7.5.
- Where (109): rule number, epoch, identity, `follows` (the sample key of the
  identity's address record it follows, u64) and the new address (`host:port`).
  Signed by the identity under `bound("333.v2.rec.where", genesis)`. When only a
  node's address (or its door's) changed, it signs this instead of an address
  record, so its sample key stays; it counts only while the record it follows is
  the newest, and changes nothing but where the identity is dialled. A node signs
  at most one an epoch, after its address record's epoch; the newest is kept, in
  memory. Not passed on in reconciliation: it goes to the identity's neighbours
  and holders and to a node that asks (spec/sample.md 2). It states what an
  address record states of the node's whereabouts and nothing more. Vectors:
  kind `where`.

Records of a kind with a sequence number merge by "newest wins, a contradiction
becomes a proof"; every other set is a union. Both commute, so nodes that hear
records in different orders end with the same records.

**No machine information (FROZEN rule).** No frame, record or handshake message
carries the program's name or version text, the operating system, the CPU, the
language, the machine's or the user's name, the time zone, or a clock beyond the
epoch. A Hello carries only the network (epoch length and genesis), the protocol
version, capabilities, the identity and the epoch; records carry only the fields
listed here. Without Tor a node shows the path that a node runs at its address
and nothing else of itself. What a module sends to services outside the network
follows those services' protocols and is listed in `modules.md`.

**Rules.** Every record names its rule number (base rule 1, FROZEN). Each
operator's software chooses its rules. A node takes only records of rules its
software knows; a record of any other rule is excluded: not read as silence or as
false, so it counts against nobody. Nothing switches on by counting who is ready.

**Randomness.** No value shared between nodes decides anything. Each node uses
only its operating system's generator for what it chooses (which peers to dial,
signature randomizers).

### 7.5 Rotation records

Body (postcard, kind 108): `rule` (u16), `inception` (the 146-byte document),
`epoch` (u64, the epoch it was made in), `recovery` (the 64-byte recovery public
key), `to` (optional: `key`, the new 64-byte signing key, and `anchor`, the anchor
of the new key's chain of the batch `epoch` falls in). No `to` is a retirement.
Signed by the recovery key under `bound("333.v2.rec.rotate", genesis)`, with the
randomizer set to the recovery key's `PK.seed`, so the same backup in the same
epoch makes the same bytes on any machine. The new seed is the backup's seed of
`epoch` (section 4.1); its key is generation 0 of it, and its chains are made as
in section 3 with that key and the chain seed of the document's node number
from the new seed (section 4.2). Every node of an identity gets its own record.

**Taking one.** A node takes a rotation record when its rule is known, `epoch`
is no earlier than the document's creation and no later than the node's epoch
plus one, the identity passes the prefix and age checks of any document,
`H("333.v2.next", recovery) = ` the document's commitment, `key` is 64 bytes,
and the signature verifies. It needs nothing else: the document is in the
record. A node takes one only for an identity it watches (or is told of by an
address record it holds): the address comes first.

**Which one counts.** Of an identity's records the highest counts: a retirement
above any rotation, then the later `epoch`, then the greater item id (the hash
of the bytes). That order is total, so nodes that hear the records in any order
keep the same one. A node keeps only that one in memory; its log keeps those it
took before it (one record an epoch at most, only by the backup's holder).

**What changes.** After an identity's rotation of epoch `r` (key `k'`, anchor of
batch `b`):

- its address and batch records count only signed by `k'`; an address held
  that is signed by the old key stops counting (the identity is not dialled
  until a new one comes);
- leaves of epochs before `r` are refused; leaves of `r` and later are checked
  against the chain under `k'` from the anchor in the record, and later batches
  only by batch records signed by `k'` for batches after `b`;
- epochs already counted stay counted.

After a retirement the identity is no longer watched and none of its records or
leaves are taken again; the record is kept for good and offered in
reconciliation and in Find answers, so it reaches the nodes that still watch it.

A node that holds the identity's seed stops signing and revealing as soon as it
holds a newer record than its seed: a thief's node falls silent once it hears
of the rotation, and the owner's node pushes the record first, before its
address, while it is fresh (its epoch or the next). Tested in
`crates/engine/tests/rotation.rs`; vectors: kind `rotation`. Measured in the
lab: `n333-lab rotate`.

**Limits.** A thief who copied the seed can keep the old key alive only at nodes
that never hear of the rotation. A thief who also has the backup can rotate as
well; the owner then retires, and a retirement wins.

**Answers (default).** A connection that came in proves nothing about who
opened it (the dialler's identity is a claim), so what a node answers on such
connections is shared by where they come from: each epoch, one whole copy of
what the node holds to the connections from one address (an IPv4 address, an
IPv6 /64), 31 KiB for each identity it watches (`answer_source`), and four such
copies to all of them (`answer_node`), counting the records, leaves, ages, files
and Found answers sent and the pulls this node sends there. 31 KiB is what a
newcomer was measured to receive for each identity it filled its watch with
(30,855 bytes: the address record and its leaf; n333-lab `answers`, 2026-12-05),
so a newcomer that only dials fills its watch from one node in one epoch: about
95 MB at K = 3,000 and 9.5 MB at K = 300. On the main network's epoch the node
share is at most about 19 KB a second at K = 3,000, spent only while newcomers
join. Past a share the answer
is left out or cut short (a reconciliation sends the records that still fit, a
Find answers with nodes only), as a busy node would. Connections this node
opened are answered in full. A node pulls on a connection that came in only
when the dialler names an identity it watches, so a stranger's Hello gets a
Hello back and nothing more; records go only in answer to a reconciliation,
and only those the dialler lacks. Archive serving has its own shares
(spec/archive.md). Tested in `crates/engine/tests/flood.rs`.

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
- **C4 rotated, retired.** From the epoch of an identity's rotation only leaves
  of its new chain are present; a retired identity is no longer watched, so it
  is neither present nor absent from then on (section 7.5).

C1 to C4 are about documents: each node of an identity (section 4.2) is
marked on its own.

**The official counts (counts version 1).** The network has one number of
believers and one of nodes praying now, each a single value defined by rule:

- **Believers** in epoch `e`: the nodes (identity documents, not retired) that
  are standing (C3) by the record of a node that watched them all and ran
  through every epoch: present in at least two thirds of their marked epochs of
  the last 333 through `e` (an epoch is marked present once its value came in
  time, absent once it closed without it). A node that just started is a
  believer from its first epoch counted present.
- **Praying** in epoch `e`: the nodes whose chain value of `e` was revealed in
  time (C1, as above).

A node that watches everybody it heard of counts both exactly (an archive, or
any node of a network of at most K); a node that samples estimates both from its
sample with the estimator of `spec/sample.md` 4, over nodes: the KMV estimate of
the nodes there are, times the share of its sample that is standing, or present
in the current epoch. Each node shows its own reading; no node's number is read
by another, and no rule reads either number. Vectors: kind `counts`.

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

**Connections (default).** A node opens one connection per errand and ends it
when the errand is done: a push also pulls, and carries the node's next
reconciliation when one is due (every quarter epoch and up to an eighth more)
instead of a reconciliation on every push; a push or ask that pulled nothing
ends its pulls with an empty Pull, whose empty Leaves answer comes after
everything the peer sent before it, and closes then. A node that watches
everybody and ran at the epoch's start asks its first path an eighth into the
epoch, after the pushes; one that started during the epoch asks from the first
sixteenth as before, since nobody pushed to it. It looks up its place and its
keys' holders when it starts and every 4 epochs.
Nothing is kept open for later errands: a home router forgets an idle
connection within minutes, and keeping one alive across the hour or more to the
next errand would cost more than opening it again (about 1 KB). Each node logs
its connections of an epoch by errand (`connections of epoch`).

**Switches (program choices, default on).** Three duties above are on by
default and each can be turned off by the node's user (`push`, `relay` and
`lookups` in the settings; Standard's expert settings): pushing its own leaves
and fresh records, passing on the leaves and tags of identities other than its
own in answer to pulls, and answering Find for identities other than its own
(off: an empty Found, so the asker moves on at once). No rule reads whether a
node does them, and no other node can tell. A node with all three off is
counted like any other: it is present in an epoch for every node that received
its value of that epoch (C1), whoever brought it. Its leaves then arrive when
others pull them from it, on connections either side opened, so it stays a
believer while they do; it still pulls, reconciles and answers pulls for its
own identities. The defaults are what keeps the network healthy: a leaf
reaches the nodes that sample its identity within the epoch because nodes push
and pass it on. Tested in `crates/engine/tests/switches.rs`.

## 9. Storage (n333-store-fs)

Records live in logs appended to: `inception.log`, `address.log`, `batch.log`,
`equivocation.log`, `rotation.log` and one `leaves-<epoch>.log` per epoch, dropped once the epoch
has closed. Each entry is a 4-byte BE length and the record bytes. The node keeps
only where each record is in memory (16 bytes a record). A torn last entry from
a crash is cut off when the log is opened. The logs keep what the node still
serves and checks: each watched identity's document and newest address, its
batch records and equivocation proof, and each identity's newest rotation or
retirement (a retired identity's sample key is written as a value). Once a
quarter of a log's file is records nothing refers to, the kept ones are copied to
`<log>.new`, flushed to the disk and renamed over the log; a copy left by a
crash is removed when the log is opened. The node's own log and its modules'
logs move to `.old` past 4 MiB and 1 MiB (the node's own log not on Windows, whose
`cmd.exe >>` does not append). Single values (the genesis and its creation epoch,
`333.txt`, the watch table, the newest checked chain value of each watched
identity, seen periods, the checkpoints of a local identity's chain, the
retired identities' sample keys) are files written by rename.

## 10. The local API, version 1

A running node listens on the Unix socket `control.sock` in its home directory,
which only its owner can open; on Windows, which has no socket files, on the
named pipe `\\.\pipe\333-nano-<h>`, where `<h>` is the first 8 bytes of the
SHA-256 of the home's path (as the system spells it) in lowercase hex, taking
local clients only. A client connects, writes one request line, and
reads until the node closes the connection. The answer starts with the line
`api 1`; then lines of `key value`.

| request | answer lines |
|---|---|
| `status` | `now`, `epoch`, `net` (epoch length in seconds), `genesis`, `active` (present last epoch), `watched`, `limit` (K), `file` (0 or 1), `joining` (0 or 1), `bytes-per-identity`, optional `refused` (`pin`, `genesis` or `no-network`), `neighbours` (the neighbours chosen this epoch), `dht-nodes`, `estimate` (present last epoch in the whole network by this node's sample), `held` (the sample it rests on), `exact` (1 while the node watches everybody it heard of, so `estimate` is a count), `counts` (the version of the official counts below, 1), `believers` and `praying` (the official counts of section 8 by this node's sample, a count when `exact` is 1: the network's believers, and the nodes whose leaf of the current epoch came), `took-leaf` (how many nodes took a leaf of this node's identities this epoch so far), `took-leaf-before` (the same in the epoch before), optional `took-leaf-at` (unix seconds: when the first of them took it this epoch), `address` (the address this node states in its address record, or `-`; with a Tor module only the onion address, and none until the module reports it), optional `stated-address` (the address the record of this epoch still states when it is not `address`: one address record an epoch, so `address` takes over at the next epoch), `contact-age` (seconds since a node this node dialled, or its inviter, last answered, or `-`), `reached-age` (seconds since a node of the network last dialled this one and said Hello, or `-`; status only, entry never rests on it), any `first-contacts <source> <n>`, and one `identity <text> key=value ...` line per watched identity, and one per identity of this node's own it does not watch yet (a name just made, a node still joining: `seen` 0), with `local`, `seen` (epochs from the first this node saw it to the current one, both counted), `present`, `absent`, `standing`, `now` (present this epoch), `reachable`, `duplicity`, `rotated` (the epoch of its newest rotation, or `-`), `owner` (16 hex digits, the first 8 bytes of the key it signs with: lines with one owner are the nodes of one identity, section 4.2), `threes` (how many hex digits `3` its hash starts with, section 4.4), `praying` (1 once its leaf of the current epoch came), `last` (the newest of the last 333 epochs this node counted it present in, or `-`), `took` (1 when it took a leaf of this node's identities this epoch), `guest` (1 when this node prays for it out of a kit, without its key: `offline.md`), `was` (the names it had before it moved, the last first, separated by commas, or `-`: section 12.9), then one `name-ahead <old name> created=<epoch> want=<threes> threes=<threes> nonce=<nonce or -> complete=0|1 name=<name or ->` line per local identity whose crossing at a named switch searches ahead for a name that keeps its mark (section 4.4: the epoch the new document is made in, the 3s wanted, the most found, its nonce, whether the search ended, and the name it makes once it did), and `retired` (how many retired identities this node knows). `encrypt` (`on`, `only` or `off`), `sealed-in`, `sealed-out`, `plain-in`, `plain-out` (connections this node took and opened since it started, sealed and plain). `listens` (1 when the node was given an address to listen on, so it needs neither a router port nor a door), `here` (the address of this machine it takes connections on, by which a program on it reaches the node, or `-`), `mapped` (the outside address a home router forwards to this node over UPnP, PCP or NAT-PMP, or `-`), `door` (the door this node holds open and states, or `-`), `doors-held` (doors other nodes hold open at this one). With a Tor module: `transport <name> ready=0\|1 [socks=IP:PORT]`. In a home that goes through Tor or a VPN: `kill-switch on\|off`, and `way-now tor\|vpn\|direct\|none [socks=IP:PORT]`, where the node goes at this moment: its own way, or with the kill switch off, while that is gone, another through the port it names (`modules.md` section 4). `way-held <module or ->` while the way this home connects (`modules.md` section 4) is not there and its user has chosen no other: nothing leaves unless the kill switch is off, and the module named is the Tor module it ran through (`-` when how it connected cannot be read; a `transport` line then says `ready=0`). `served bytes=N refused=N bytes-before=N refused-before=N` (serving recent records in this epoch and the one before, spec/archive.md). One `node-holds <name> memory=N disk=N` line per node of this process, in the order it runs them: the bytes only that node needs, its keys, document and places in the tables in memory, and its records, chain and files on disk. The connections, the watch list and the program are shared and in none of them, so the memory of the process less the sum of these is what the nodes share. `traffic sent=N received=N since=<unix seconds>` (the bytes of this node's connections with other nodes since it started, sealing included, modules not). `process <pid>` (the process id of this node on its machine). Per attached module: `module <name> version=V state=off\|waiting\|starting\|running ready=0\|1 restarts=N [pid=<pid>]` (`pid` while its process runs), any `module-problem <name> <text>` and `module-notice <name> <text>` it reports, and one `module-value <name> <key> <value>` line for each other value of its last State (`modules.md`). Then the tag lines of section 11.5, at most the first 5 entries of each ranking |
| `tags` | the tag lines of section 11.5, every entry of each ranking |
| `invite` | `invite <pin>@<ip:port>`, or `invite -` when nobody can dial this node |
| `servers` | `net`, `genesis`, `epoch`, then `server <identity> <address> <epochs>` per watched identity whose address record offers serving recent records, `snapshot ...` per one that offers a snapshot and `history ...` per one that keeps past windows (spec/archive.md), and `mail ...` per one that carries letters, with epochs 0 (spec/messages.md) |
| `nodes` | `net`, `genesis`, `epoch`, then `node <identity> created=<epoch> key=<16 hex> address=<address or -> door=0\|1 holders=<identity>,...` per watched node: its document's created epoch, its sample key (spec/sample.md 2), the address it is dialled at (with `door=1` a door another node holds open for it, spec/entry.md 11), else the address its newest address record states (an onion address a node without Tor does not dial), and the holders of its key in this node's DHT table, nearest first, which get its pushes (spec/sample.md 5), or `-`. For a client that draws the network; it reads every watched document, so it is asked rarely |
| `key <identity>` | `key <scheme> <hex>`: the scheme and public key the identity signs with now, as this node followed its recoveries and crossings (section 12.3), or `key -` for one unknown, retired, or left on a retired suite; a line `retired` follows for one this node knows to be retired. For a module that checks what an identity signed outside the network (spec/archive.md, spec/messages.md) |
| `moved <identity>` | `moved <identity>`: the name the identity goes by now, after its crossings (sections 12.4 and 12.9), or `moved -` when this node knows of none |
| `record <identity>` | `record <hex>`: the newest address record of an identity this node dials by one, or `record -`. With `<hex>` of a record after the identity: `record ok` when it is that identity's, signed by the key this node knows it by, and this node gets through to the address it states, or `record -`; the node keeps nothing of it (spec/messages.md section 7.5) |
| `carry <identity>` | `carry ok`, and the connection is from then on one to that node for the module `mail`, frames both ways until a side closes it; or `carry none` (spec/messages.md section 2). With `<hex>` of its address record after the identity, the node dials by that record when it holds none as new |
| `pray <identity> <epoch> <value> <next or -> <address record>`, then `fresh` while the kit is new here | One epoch's prayer out of a kit, all in hex, for a name whose keys are on a computer without a network (`offline.md` section 7): `prayed`, or `refused` and why, `later` (another epoch, or this node knows its network not yet), `retired`, `moved`, `key` or `bad` |
| `leave <identity>` | `left`: this node prays for that name no longer |
| `take <kind> <hex>` | `taken` when the node holds the record now, a recovery, retirement or crossing the backup signed elsewhere, or `refused` |
| `life <identity>` | `document <hex> <generation>` of the name, and for one of this node's own also of its other nodes, then `record <kind> <hex>` per recovery and crossing that led there, oldest first |
| `stop` | `stopping`; the node then exits |
| `reload` | `reloaded` after the node read its modules and their settings again (starting, restarting and stopping modules to match), or `restart` when a Tor module came or went or the user chose another way to connect, which changes how the node listens and dials: the caller restarts the node; when the kill switch was turned on, everything that went round Tor or the VPN has ended before the answer |

Any other request is answered `error unknown request`. Keys a client does not
know are to be ignored; new keys may appear within version 1.

## 11. Tags

Besides its presence, a node's identities may say two things, each optional and
changeable at any time: an affiliation and a message. Nothing is voted or chosen
by the network; readers show how the identities of their sample are spread
over what they say, with the weight and the ranking that follow. By default a
node says neither, and then it sends no byte for tags.

### 11.1 What a tag says

    Tag = { place: u32, number: Option<u32>, word: u32 }      (postcard)

- `place`: an id of the place list (section 11.2), 0 for none.
- `number`: 0 to 1,000,000,000 (FROZEN v1), or none. A reader drops a tag whose
  number is larger.
- `word`: an id of the word list, 0 for none.

The affiliation is `(place, number)`: a place, a number, both (`China 3`) or
neither. The message is `word`. Ids are varints, so a tag is 3 to 9 bytes; a
typical one is 4. A tag holds no address, key, clock or other machine detail.

### 11.2 The lists

`spec/lists/places.txt` and `spec/lists/words.txt` are data, read by the
program at build time, not code. A line is `id`, `code`, English name and
Korean name, separated by tabs, under the `version N` line of the version that
added it. Ids count from 1 with no gap; codes are upper-case ASCII letters and
digits, unique in their list; no place code or name ends in a digit, so
`China3` reads as `China` and 3. FROZEN rules:

- A new version only adds lines at the end. An id or code is never changed,
  moved or reused, so a tag means the same to every version.
- A reader shows an id its list lacks as `#id` and counts it like any other: an
  older node ranks a newer place correctly, it only cannot name it.
- The digest of version `v` is `H("333.v2.list", d)` where `d` is, for each
  entry of version `v` or before, by id, the decimal id, one space, the code and
  a line feed. Each version's digest is FROZEN in the program; a changed older
  line fails its test.

Version 1 of the place list (356 entries): the countries and territories of
ISO 3166-1 by their alpha-2 codes, and Kosovo (`XK`); the Sun, the planets,
moons and stars; the letters A to Z; the Greek letters (codes `GREEKMU` and so
on, since `MU` is Mauritius); the world, continents, oceans and directions;
colours. Version 1 of the word list (77 entries): words people say of what they
believe and want (`FREEDOM` 자유, `TRUTH` 진실, `STRUGGLE` 투쟁하다, ...), the
letters A to Z and the digits 0 to 9.

| list | version | digest |
|---|---|---|
| places | 1 | `19a26c0a06e0f3936ec89feb6375cfb5065de27936f50c6af8bfcfdb26ee2da0` |
| words | 1 | `fe0e1eea31a051131b3f19f94bb0938cc9f0be1d3365a5f97674fbd4bc97e5a6` |

### 11.3 Saying and checking

A tag rides with the leaves nodes already exchange, and is keyed by the chain
value the identity reveals one epoch later (section 3), so that the next leaf
checks it and no signature is needed:

    mac = first 8 bytes of H("333.v2.tag", v(e+1) || identity || e as 8 bytes BE || postcard(tag))

where `v(e+1)` is the identity's chain value of epoch `e + 1` (32 bytes). FROZEN
v1. The owner says the tag of epoch `e` as `Said = { tag, mac: [u8; 8] }`; it
cannot before the value of `e + 1` is stored, which at a batch's end means once
the next batch is made.

- Tag (kind 28) `{ identity: [u8; 32], epoch: u64, said: Said }`: pushed by the
  owner on each connection right after its Leaf of `epoch`, to a peer that
  listed capability 8 or whose Hello has not come yet. About 53 bytes as a
  frame.
- Tags (kind 29) `{ epoch: u64, told: Vec<Told> }`, `Told = { at: u32, said: Said }`:
  sent before the Leaves frames that answer a Pull of the current epoch, to a
  peer that listed capability 8; `at` is the place in the Pull's list of the
  identity the tag is of. A node passes on its own identities' tags, or the
  candidates it holds of others. About 14 bytes per tag.

A reader takes a tag of epoch `e` only while `e` is its current epoch and the
first half of `e` has not passed (FROZEN v1): `v(e+1)` is then secret even to a
node whose clock runs half an epoch ahead. It keeps at most 4 candidates per
identity and epoch (FROZEN v1), first come; one pushed by the identity itself
(the peer whose Hello carried that identity) takes the place of the others.
When it keeps the identity's leaf of `e + 1`, it checks the candidates of `e`
against that value and shows the one that checks. A checked tag is shown until
two epochs after its epoch; an identity that stops saying one loses it then.
Candidates whose leaf can no longer come, and those of identities no longer
watched, are dropped.

### 11.4 What forgers and crowds can do

- Nobody without an identity's seed can make a tag that checks: the key is
  `v(e+1)`, which nobody knows before the owner reveals it, and a reader stops
  taking tags of `e` half an epoch before. A forged tag costs a reader one
  candidate slot and one hash, and is never shown.
- A relay or an attacker between nodes can withhold or delay a tag, or fill the
  4 slots of an identity at a reader the owner does not reach itself. The
  reader then shows the identity's last checked tag, at most two epochs old, or
  none. It cannot make the reader show a tag the owner did not say.
- An owner whose clock runs ahead by more than half an epoch publishes `v(e+1)`
  while others still take tags of `e`; that only lets others forge the tag of
  that owner's own identity.
- Crowds of fake identities count as present like any other (B209); each says
  what its maker sets, so the spread is over identities, not people. A maker of
  a thousand identities moves the spread by a thousand, exactly as it moves the
  count; the weight a reader shows for a tag is that tag's share of the
  identities present, never more.
- Privacy: a node that sets no tag sends nothing new. A tag is what its user
  set and nothing else; it travels with the identity's leaves, so behind Tor it
  reaches others only as the identity does.

### 11.5 Showing

A reader counts, among the identities of its sample present in the epoch
before (the identities its estimate rests on, spec/sample.md), how many show
each affiliation, each place (whatever the number) and each message, most
first, then by id. A count's share is its part of those identities; its weight
is the same part of the estimate of the whole network. The local API writes:

    tag affiliation=CN-3 message=TRUTH          this node's own, `-` for none
    tags counted=40 tagged=12 estimate=4000 places=1 words=1
    tag-affiliation CN-3 count=5 share=12.5 weight=500
    tag-affiliation none count=28 share=70.0 weight=2800
    tag-place CN count=5 share=12.5 weight=500
    tag-message TRUTH count=7 share=17.5 weight=700

Codes are those of section 11.2 (`CN-3` is place `CN` with number 3, `7` a
number alone, `#id` an id the node's list lacks); `places` and `words` are the
list versions the node has. Each ranking ends with its `none` line.

### 11.6 Cost

Measured with `n333-lab tags` (five nodes, four tagged, three runs): a
network where nobody set a tag sends no tag byte. A pushed Tag frame is 54
bytes; tags in Tags frames cost 20 to 27 bytes per answered leaf of a tagged
identity, the frame's own bytes and tags passed on by others included (14 for
an entry alone, so a Pull naming many identities costs less). On the main
network a watched identity's leaf comes about once an epoch in a Leaves answer
(plan 2.10), so with every watched identity tagged a node receives, a month
(129.7 epochs), at most about 10.8 MB more at K = 3,000 (30% over 36.3 MB) and
1.2 MB more at K = 300 (14% over 8.5 MB). Its own tag pushed to 16 places adds
0.1 MB.

## 12. Leaving a hash family

Everything above rests on SHA-256: names of version 1, chains, and the
signatures of scheme 1. This section lets the network leave it, or any later
family, without stopping: by one program update, or with none, by a proof
that the family collides (12.4). At the switch each identity
crosses to a new name made in the new suite, and every node running through
the switch moves what it held of the old name to the new one (attendance,
tags, pins), so each believer stays one. The one thing assumed: in the
crossing window, one of the families committed in advance stands (12.6).
Bridges version 1; every number below is FROZEN.

### 12.1 Families and suites

| family | hash |
|---|---|
| 1 | SHA-256 |
| 2 | SHA3-256 |
| 3 | BLAKE2s-256 |

A suite is what an identity runs on day to day: the family of its presence
chains and the scheme of its signatures.

| suite | chains | signatures |
|---|---|---|
| 1 | family 1 | scheme 1, keys as section 2 |
| 2 | family 2 | scheme 2, keys as section 2 with `H_2` in place of `H` |

A chain of suite 2 is section 3 with every `H` replaced by `H_2`, the domains
unchanged; vectors: kind `suite_chain`. An identity begins on the suite the
network runs on when it is made: suite 1 before a switch, the switch's suite
from its epoch on.

Families 2 and 3 are the bridge families: what an identity commits to in
advance. `both(d, parts)` is `H_2(d, parts)[0..16] ‖ H_3(d, parts)[0..16]`:
whoever breaks one of the two matches 16 bytes of it and not the other 16.

### 12.2 Bridges

A bridge is a one-time signing key of one family: an LMS key (RFC 8554, NIST
SP 800-208) of one tree of height 5 with Winternitz parameter 2
(`LMS_SHA256_M32_H5` and `LMOTS_SHA256_N32_W2` with the family's hash in place
of SHA-256; HSS with one level), through `hbs-lms` 0.1.1. Its public key is 60
bytes, a signature 4,464 bytes. Scheme 3 is a bridge of family 2, scheme 4 one
of family 3. A signature is taken only with exactly the shape its public key
gives it (one level, Winternitz 2, its height, a leaf inside the tree): any
other is refused before it is read, so a malformed one cannot stop a node.

Every identity of document version 2 commits to two pairs of bridges, one
bridge of each bridge family in each pair:

- the node's bridges, whose roots are `guarded_f("333.v2.bridge.root",
  secret)` (the backup, or the seed of an identity made without one). Leaf 0
  signs the crossing of 12.4.
- the recovery bridges, whose roots are `guarded_f("333.v2.recovery.root",
  backup)`; no node holds them. Leaf `k` (1 to 30) signs the recovery to
  generation `k`, leaf 31 the retirement (12.5).

`guarded_f` (`Family::guarded`) hashes through the other families first, so
inverting one family gives back only a hash in another: the backup and the
other family's root stay out of reach. The key of root `r` is `hbs-lms` key
generation with seed `H_f("333.v2.bridge.key", r)`; the commitment is
`H_f("333.v2.bridge", public key)`. A leaf signs the bytes of section 2's
signed form with the bridge's scheme number; the signature is a function of
the key and the message, so signing the same bytes again gives the same
signature, and every claim a leaf signs is made so that every node of the
identity signs the same bytes. Vectors: kind `bridges`.

### 12.3 Records signed by bridges

Two records move an identity: the recovery (postcard, kind 110) and the
crossing (kind 111). Each is sealed in an envelope of scheme 5: its signature
field is a postcard list of proofs, `scheme` (u8), `public` (bytes),
`signature` (bytes). A record is taken only when:

- every bridge family of the identity signed it: a proof by the bridge of
  family 2 and one by the bridge of family 3, each with a public key whose
  commitment is the identity's, over the record's claim;
- the new key signed the whole body (scheme 1 or 2 by the suite it moves to).

Every family, not any: whoever breaks one family forges that family's proof
and lacks the other.

Every other record an identity signs (Address, Batch, Where, equivocation
proofs, serve proofs) is taken only in the scheme of the suite its key is of:
the suite of its newest recovery, else of its document (version 1 and 2:
suite 1). Whoever breaks a family forges that family's signatures under any
key bytes; a signature in another scheme than the key's says nothing.

A node sends kinds 110 and 111 only to peers whose Hello lists capability 10,
and a move to a new name (12.9) only to those that list 12 as well.
Kind 108 (rotation by the recovery key) is refused: the recovery key of a
document of version 1 moves it by a crossing to a document with bridges
(12.4).

A node keeps, for each identity, its newest recovery or retirement, and the
crossing that made its name while it watches the new or the old name. It
keeps them through pruning, sends them in reconciliation and answers finds
with them. A record that needs one it does not hold yet (a crossing signed by
bridges a recovery named, an address signed by a key a recovery named) waits
for it rather than being refused.

### 12.4 The switch and the crossing

A release names a switch, or a proof that the family the network runs on
collides names one (below): an epoch `E` and the suite after it. Nothing in
any document names that suite in advance. From `E` a node:

- refuses Address, Batch and Where records signed in any scheme but the new
  suite's, and equivocation proofs in such schemes;
- refuses leaves at epoch `E` or later of chains of any other suite.

At its first epoch at or after `E`, each node crosses each identity it runs:
it makes the identity's next document (version 3, 12.5) and signs a crossing
(kind 111) with leaf 0 of every node bridge it holds. Body: `rule` (u16),
`inception` (the old document), `epoch` (`E` itself, whenever the node gets
to it), `to` (the new document, bytes). The bridges sign the claim `(epoch,
to)` under `bound("333.v2.rec.cross", network)`; the new document's key signs
the whole body under `bound("333.v2.rec.cross.key", network)`.

The new document is a function of the bridge roots, so every node of the
identity makes the same one: `suite` the switch's, `created` `E`, the batch
height of the old one, the key of generation 0 of seed
`guarded_s("333.v2.cross.seed", every root, suite as 2 bytes BE)` in the
suite's own family `s` and the anchor of its chain 0, the old document's
recovery commitments, the next node bridges of roots
`guarded_g("333.v2.cross.bridge", every root)` for each bridge family `g`,
the generation the identity is at, the old name as `ancestor`, and a nonce
that makes the name start with `333`: by default the first from `node × 2^32`
(the node's number, 4.2) that keeps the old name's mark, searched ahead of the
switch (4.4), else the first that starts with `333`. The nonce is the one part
a taker does not check, so the choice changes no rule; every machine of the
identity whose search ended makes the same document. (Until 0.12 the nonce was
always the first that starts with `333`: a marked name lost its mark at every
switch.) The vectors use the first that starts with `333`. Vectors: kind `crossing`
(`new_document`, `new_identity`); the engine's record is checked against them
in `crates/engine/tests/crossing.rs`.

**A switch no release names.** A proof that a family fell names the
switch by itself. It is one of two kinds, each signed by nobody: a node
checks it alone and needs no one's word.

A collision (kind 112, version 1) holds `family` (u8, 12.1), `epoch` (u64)
and the byte strings `first` and `second`, each at most 8192 bytes, `first <
second` bytewise. It holds when the two differ and the family's plain digest
of each (SHA-256, SHA3-256 or BLAKE2s-256 of the bytes alone, no domain) is
the same.

A forgery (kind 113, version 1) holds `scheme` (u8, 12.1), `epoch` (u64),
`message` (at most 8192 bytes) and `signature`. It holds when `signature`
verifies over `message` under domain `333.v2.canary` (section 2) with the
canary key of `scheme`; it shows the scheme's family fallen. Each suite's
signature scheme has a canary key (FROZEN, version 1): the 64 bytes
`SHA3-256("333.v2.canary.key" ‖ scheme ‖ 0) ‖ SHA3-256("333.v2.canary.key" ‖
scheme ‖ 1)`, plain SHA3-256 of the bytes, `scheme` one byte:

| scheme | canary key |
|---|---|
| 1 (SLH-DSA-SHA2-256s) | `a67252f71b188eef435d8f35dba7ba85da4717b510a16ceac4210b95ba58a981f96e7ac3205ddc45fdd44ce64c55580d1b9e418252ed41275560825fc235b190` |
| 2 (SLH-DSA-SHAKE-256s) | `38e3789f8499ce148939f614485885d9f45c1cef77e7f57db72fb3c8b470e2f0fdbafa9bb876b58749690d11a340a3be1ae5bc7fc2e7695302466b7642a8b287` |

A hash-based public key is any string of its length, so a key made of a
hash's output has a secret key nobody knows: no one can make the secret
behind it, and no one has signed under it. A signature that verifies under it
on any message shows that the scheme's signatures can be made without the
secret, which is what a break of it means. A signature break that shows no
collision (an attack on SLH-DSA's own structure, or a second preimage of a
hash it uses) is caught so; a collision of the plain digest is the other
kind. Neither catches a break used against one key alone that never forges
under a key nobody holds; the bridge schemes (LMS) have no canary, as they
sign crossings only, made ahead in families that stand.

A node keeps, for each kind and family, the valid proof with the least
`(epoch, bytes)` (storage keys `collision-` and `forgery-` with the family's
number); sends every one it keeps in an Items frame to each peer that takes
crossings, right after its Hello, and to every such open peer as it keeps a
new one, then reconciles at once (its Hello carries the proof one hop
further, in seconds); and takes proofs before any other record of an Items
frame. Kept proofs name a switch: to the first suite of the order 1, 2 whose
family has none against it, at `E = e + 4` (FROZEN), `e` the least `epoch` of
those against the suites before it; none while suite 1's family stands, none
when every suite has fallen (a release must add one). A node goes by the
earlier of this switch and its release's. `epoch` is the epoch of the node
that took the proof first (`333-nano collision FILE FILE` hands it two files,
`333-nano canary FILE FILE` a message and its signature); every node works
`E` out of the records alone, never from when it got them, so all that hold
the same proofs name the same `E`, in whatever order they came. Four epochs
(about 22 hours) give the proof time to reach every node and each node time
to make its crossings ahead, as a release names its switch days ahead. A
false proof fails the check where it lands and is passed on by nobody.

A node keeps `epoch` as written only where it can be true (`FRESH = 1`,
FROZEN, version 1). A proof naming an epoch more than `FRESH` ahead of the
node's is kept as of the node's epoch: else whoever holds a break would name
a far epoch and put the switch off while forging. A node that has run since
the start of its present epoch (a whole epoch, `ran_from`) got every proof
the network held at its first connection, so a proof naming an epoch more
than `FRESH` behind that reaches it later is new to the network whatever it
says, and is kept as of the node's epoch too: else an old `epoch` would bring
`E` to the present and leave no time to make crossings ahead. The node keeps
and passes on the proof as it keeps it (nothing in a proof depends on its
epoch), so every node that has run a whole epoch names the same `E`, at least
`4 - FRESH` epochs ahead of when the proof reached the network. A node in the
first epoch of its run keeps `epoch` as written: it may be coming back to a
switch the network made while it was away, and then takes the same `E` as
the others from their proofs. What is left: such a node, started within the
last epoch, keeps an old proof that reaches it then as written and may cross
before the rest; both `E` pass within four epochs and its new name is known
as any name made after the window. A node first started after `E` on a
release that names no switch makes its identity in suite 1, hears of the
proof at its first connection, and crosses that identity at once, signing no
record in the retired scheme meanwhile (each would be refused): the others
know it by its new name alone, as any name made after the window, and its log
names the crossing though it never watched the first name. Its program makes
new identities and nodes of that home in the suite the kept proofs name.
Shown in `crates/engine/tests/collision.rs` (a false collision or forgery
moves nobody; a true one moves four machines at one `E`, the genesis of
version 1 moving first and then crossing, and one first started after `E` on
such a release; a proof naming a far or an old epoch counts from the epoch it
came in) and on real processes by `n333-lab collide`.

Everything a crossing is made of is known once a release names the switch,
its nonce once the name's search ended (4.4), so a node makes it ahead: the
node's program builds the new chain and signs on a thread of its own while
the network runs (seconds an identity at height 20; 15 s on a loaded
machine), with the new name's first address record, keeps them, and at `E`
sends them. A node whose loop built it at `E` would answer nobody meanwhile,
and its record would reach the others after their window. A crossing of a
marked name is made once its search ended, or from two epochs before the
switch with the best nonce found; one made with a nonce the search has since
passed is made again, before `E`. A move of version 1 is made the same way
once its nonce is chosen (4.4). The same thread signs the node's address,
where and batch records and builds the batch chains (a signature of suite 2
takes 5 s on a loaded machine), so no record stops the loop either; a journal
log is copied without what it let go, and flushed, on a thread of its own
too. Each node logs the longest its loop was held in each epoch and what woke
it, and every hold of a tenth of a second or more as it happens, with its
longest step and, where the system tells, how much of it the loop spent on a
processor and how much waiting for one.

A node takes a crossing only in its window and only of a name it watches: for
an old document of version 2 or 3, `epoch` is the switch's and the node's
epoch is `epoch - 1`, `epoch` or `epoch + 1`; for one of version 1, `epoch` is
before the switch and the node's epoch at most `E + 1`; the new document is of version 3, in the suite the network runs on in
`epoch`, made in `epoch`, its `ancestor` the old name, its generation the
identity's, its recovery commitments the old ones; and 12.3 holds with the
node bridges the identity holds now (its document's, or those its newest
recovery named). It then watches the new name beside the old, and at its
first epoch after `epoch` moves what it held of the old name to the new one
(first seen, attendance, presence, tags, pins) and lets the old name go. A
node that does not watch the old name takes nothing from a crossing: the new
name reaches it as any name does, by its own records. So a node first started
after the window knows the new names only and reads no old family to know
them; a crossing signed after its window, by whatever break, moves nothing
anywhere.

From the moment it takes a crossing a node dials the new name wherever it
would have dialled the old one (its neighbours, the epoch's pushes, its DHT
table), at the old name's address and key until the new name's address
record comes, and no record or DHT answer puts the old name back. A node that
dials an old name before it holds the crossing (one first started on the
release, say, or whose push has not come yet) and meets a name it does not
know sends a Find for the name it dialled on the same connection, for a call
and for a DHT lookup alike: a node answers a Find for a name it went by with
the crossing that took it from that name, so the dialler takes it there and
goes on with the connection under the new name (the lookup asks its own Find
after it); a node whose answer to that Find carries no crossing that takes is
a neighbour that failed. Answers to the Finds the dialler sent as it
connected (a pinned name's record, a where record) are taken as they come and
decide nothing about the name. Only a
node that dialled a name gone by asks for it, so the crossing costs nobody
else's Finds.

The new document's bridges sign its next crossing: the next switch, to
whatever families exist then, is the same step again. `to` is a document: a
release that brings a suite with another signature (a lattice scheme, a hash
family not yet made) or another proof of presence gives it a suite number
and, if its key or anchor has another length, a document version; the
crossing carries it unchanged, and a node that does not read it takes
nothing. Shown in `crates/msg/src/crossing.rs`
(`a_crossing_can_name_any_later_suite`: a 2,100-byte document).

A document of version 1 has no bridges. A release that names a switch moves
each one it runs, at its first epoch on that release and before `E`, by the
same record: the old key signs the claim in place of the bridges, and the new
document is of version 3 in suite 1 made in that epoch, with the same seed
and key and a chain of its own (its node number is the old one's with the top
bit turned over: the same number would make the old chain again, whose first
values the old name revealed already), the bridges of the seed (or those its machine keeps) and recovery
bridges of the seed, which stands for its backup. The others take the move
whenever it reaches them until `E + 1`, as each gets the release, and send it
along until then, so a node that ran an earlier release while it was new takes
it once it runs this one. It rests on
SHA-256 alone, so it is made while the release spreads, well before the
switch; from then on the identity rests on its bridges. The main network's
genesis is of version 1 and moves this way; so does any identity of version 1
that runs the release before the switch. One that does not is a new identity
after it.

**A move by the backup.** A document of version 1 made with a backup also moves
at any time before the switch by its backup's recovery key (`333-nano rotate`,
`retire`, `restore`; section 4.1): the same record, with the recovery key (the
64-byte key whose `H("333.v2.next", key)` is the document's `next`) signing the
claim under `bound("333.v2.rec.cross.recovery", network)` in place of the old
key, and a new document only the backup makes: version 3 in the suite the
network runs on, made in `epoch`, key generation 1 with the key of generation 0
of seed `guarded_f("333.v2.recovery.seed", backup, 1)` and the anchor of its
chain 0, node bridges of roots `guarded_g("333.v2.recovery.bridge", backup, 1)`,
the commitments to the backup's recovery bridges (12.5), the old document's
batch height and node number, and the old name as `ancestor`; its nonce is the
first from that number that keeps the old name's mark up to step 2 (4.4: a
document of version 1 holds a higher step only by chance, about one in 16
million, and step 2 takes seconds on one thread). A node takes it
as it takes the move by the old key, with generation 1, and also after it took
a move by the old key of the same document: that move's name goes, and what the
node held of it goes to the new name, since a copy of the node's folder holds
the old key but not the backup. A move by the old key is not taken after one by
the backup. A node offers a move by the backup in reconciliation for as long as
it keeps it, so a node that was away takes it when it comes back. Once a node
has moved what it held of a name to the new one, an address record of the old
name does not make it watch the old name again: a copy of the folder that still
runs it stays out. From the new document on the identity rotates, retires,
restores and crosses as any of version 3 (12.5). Tested:
`crates/engine/tests/restore.rs`
(`a_version_one_identity_restored_moves_to_a_new_name_and_the_copy_falls_quiet`,
`a_move_by_the_backup_wins_over_one_by_the_copys_node_key`). In the lab:
`n333-lab restore` (`v`) and `n333-lab rotate BIN DIR OLD`, where the owner's
document is of version 1: it rotates to a new name, the thief that runs the
old one falls quiet, and it retires.

A board (`n333-zero`) signs nothing, so its computer makes its steps: the
computer that made the board's identity holds its seed and roots, makes the
move (for a document of version 1) and the crossing as above, with each new
name's chain checkpoints and its address records signed ahead, and puts them
in over the cable; with them goes the switch, so a test firmware whose release
names none runs it too. The board takes each step when its epoch comes, runs
under the new name from then, and keeps the new name's secret in its settings;
its own engine makes no crossing. The module does this each time it finds the
board while the node names a switch (`333-nano esp32 cross` does it by hand).
Shown in `crates/zero/src/board_tests.rs`
(`a_board_crosses_at_the_switch_by_the_kit_its_computer_put_in`) and on a
board by `n333-lab board-cross`.

### 12.5 Names, the network and recovery

A name is made from its document in the families of the document's suite:
both suites name with `both("333.v2.ident", document)`, so two documents under
one name need a second preimage of SHA3-256 and of BLAKE2s at once. A
document of version 2 is 242 bytes: version (2), `created` (u64), `height`
(u8), the key (64), the anchor (32), the commitments to the recovery bridges
(2 × 32) and to the node's bridges (2 × 32), `nonce` (u64). Version 3 is 277
bytes: version (3), `suite` (u16), then as version 2 up to the node's bridges,
`generation` (u8), `ancestor` (32, zero for none), `nonce` (u64). A document
of another suite than the one the network runs on in its `created` epoch is
refused, and so is a second document under a name a node holds.

The network's id is the first name of its genesis, a constant of the
release: it says which network a record belongs to (every signed claim is
bound to it) and nothing else. No rule reads the genesis's document: the
first day is a constant of the release (`FIRST_DAY`), and the genesis crosses
as every identity does, to a name of its own. A document under the network's
id (a second preimage of SHA-256 makes one) is a name like any other: it
gains no rights, and after the switch nothing signed in its scheme is taken.

A recovery (kind 110) moves an identity to a new key generation with its
backup, or ends it. Body: `rule` (u16), `inception` (the document),
`generation` (u8), `epoch` (u64), `to` (none for a retirement; else `suite`,
`key`, `anchor`, `bridges`: the suite, key, chain and node bridges it moves
to). The recovery bridges sign the claim `(generation, suite, key, bridges)`
(generation 0 and empty fields for a retirement) with leaf `generation`, or 31
for a retirement, under `bound("333.v2.rec.recover", network)`; the new key
signs the whole body under `bound("333.v2.rec.recover.key", network)`. The
claim leaves out the epoch, the anchor and the document, so one backup moves
or retires every node of the identity with one leaf; a crossed document
keeps the recovery commitments, so the same backup moves it. The new node
bridges' roots are `guarded_f("333.v2.recovery.bridge", backup, k)`: a thief
who copied a node's roots before holds none of them. A recovery is taken
only to a generation above the identity's; of two recoveries the later
generation wins, and a retirement wins over any. A node's seed alone moves
nothing: the recovery bridges come from the backup only.

### 12.6 Everything 333 rests on

Each technology, what breaks when it fails, and the way out. Four ways:
**every family** (a record that says who owns something is signed or hashed
in every family committed in advance, and a reader takes it only whole: it
stands while one of them does), **bridge** (state that lasts: identities,
attendance, signed records; the crossing of 12.4, from any family to any suite
the release names, or with no release the next suite whose family stands
once a collision or a canary forgery in the one the network runs on is shown), **number** (what each connection makes anew, and formats:
a new kind, capability, scheme, version or rule number, the old one kept until
no peer needs it), **update** (constants that guard no secret: a new release).
Nothing is left without one.

| technology | where | if it fails | way out |
|---|---|---|---|
| SHA-256 presence chains | section 3 | leaves forged: false attendance | bridge (suite 2: SHA-3 chains) |
| SLH-DSA-SHA2-256s, scheme 1 | identities' records (7), serve proofs (archive), keys (2) | records forged | bridge (suite 2: SLH-DSA-SHAKE) |
| key, chain and next-key derivations (`333.v2.key.slh`, `.chain`, `.node.chain`, `.batch`) | 2, 3 | a seed's keys guessed (preimages) | bridge: the new key comes from the bridge roots through the suite's family (12.4) |
| names of versions 2 and 3 `both("333.v2.ident", document)` | 12.5 | another document under a name | every family: needs SHA-3 and BLAKE2s second preimages at once; the next crossing names in the next suite's families |
| names and documents of version 1 (SHA-256) | 4, 12.4 | another document under a name | bridge: moved to version 3 by their own key before the switch, while SHA-256 stands |
| the network's id (the genesis's first name) | 7, 12.5 | none: a constant no rule reads a document for | update |
| backup and recovery (recovery bridges, kind 110) | 12.5 | an identity moved by a thief | every family |
| collisions (kind 112) and canary forgeries (kind 113): the switch with no release | 12.4 | none: a false one fails its check where it lands; a true one only brings the switch closer, never nearer than three epochs ahead of a node that has run a whole epoch | every family: each is checked in its own family alone; with every suite fallen, update (a new suite) |
| canary keys | 12.4 | a scheme broken only against keys someone holds goes unseen | update (a release names the switch) |
| the renaming key (SLH-DSA-SHAKE-256s, suite 2) | 12.9 | a name that moved before, or whose record is forged in both bridge families, moved by another; its key and backup stay its holder's | number (another leaf's purpose, a capability) |
| bridges (LMS over SHA-3 and BLAKE2s), crossings (kind 111) | 12.2 to 12.4 | a family broken before its crossing | every family in the window; after it a crossing moves nothing, and a node first started then reads none; every crossing commits the next bridges |
| item ids `H(kind, bytes)` | 5, 7 | two records with one id: one hidden in reconciliation | number (capability 1's successor) |
| set reconciliation hashing | capability 1 | lost or slow reconciliation | number (new capability) |
| 8-byte references | 5 (Pull) | a shared reference costs one answer | number (frame kind) |
| routing ids (BEP 42 mask, SHA-256) | entry 2 | crowding a DHT region | number (frames 14, 15) |
| 333 DHT targets | entry 3 | lookups crowded | number (frames 14, 15) |
| BitTorrent mainline: info-hash `H(...)[0..20]`, SHA-1 node ids | entry 6 | contacts not found there | update (other sources: meeting points, contacts, beacon) |
| meeting points, beacon magic, shipped sources | entry 4, 5, 9 | contacts not found there | update |
| Noise NX X25519 + ChaChaPoly + SHA-256, outer | 5.1 | recorded traffic opened if ML-KEM fails too | number (Seal frame kind; a Bye falls back) |
| PQNoise ML-KEM-768, inner | 5.1 | as above if X25519 fails too | number |
| resumption tickets (Noise HKDF) | 5.2 | a resumed connection opened | number |
| static seal key `H("333.v2.seal.key", seed)` | 5.1 | a node impersonated on the wire, not in records | update (program choice) |
| postcard bodies, frame heads | 5 | misread frames | number (kinds, Hello version) |
| Hello capabilities, GREASE | 6 | features not agreed | number |
| hex text of names, bech32m text of backups | 4, 4.1 | a name or backup misread by a person | update (the bytes do not change) |
| tag MAC `H(...)[0..8]` | 11 | tags misattributed | number (capability 8) |
| place and word list digests `H("333.v2.list")` | 11.2 | a list swapped | number (list version) |
| `333.txt` digest `H("333.v2.file")` | 7 | another file taken as the file (needs a preimage) | update (no secret: a release carries a new digest of the same file) |
| epoch arithmetic (333 minutes, Unix clock) | 3, 8 | leaves near an epoch's edge refused | number (rule and counts versions) |
| releases and modules: key set (SLH-DSA-SHA2, SLH-DSA-SHAKE, LMS over BLAKE2s), manifest version 2 (three digests a file) | 12.7, modules 3 | a false release installed | every family |
| archive heads, columns, snapshot files | 12.8 | false history served | every family; the archive's signatures are its identity's, which crosses |
| TCP, UDP, addresses as text | 7 | a transport blocked | number (address text names the transport) |
| Tor (v3 onions: Ed25519, SHA3) | modules | onion addresses impersonated | update (module) |
| UPnP, PCP, NAT-PMP | entry 11 | no router port | update (doors, other helpers) |
| local API (socket, pipe name hash) | 10 | local clients misread | number (API version) |
| operating system randomness | platform | weak seeds and session keys | update; identities made weak are recovered (12.5) |
| ESP32 firmware, flash, Wi-Fi, time servers | firmware | the board stops | update over the cable; its identity, bridges and crossings come from the computer |

What is assumed: in the crossing window (`E - 1` to `E + 1`), one of the
families committed in advance stands; for an identity of version 1, SHA-256
stands until its move to version 3 reaches the nodes (12.4). Nothing assumes
a release comes: a collision of the family the network runs on, or a
signature under its scheme's canary key, names the switch (12.4); a break
that shows neither (a second preimage alone) yields a collision as cheaply,
and one that forges signatures forges under a canary key as well. It is assumed by nodes running through
the switch only: a node first started after the window takes no crossing, so
whatever falls later forges no past for it; a forged old document crossed
then is one more new name, counted from its own attendance only.

Each record that says who owns something is shown to hold with each one
family broken, for a node running through the switch and for one first
started after it, in `crates/engine/tests/broken_sha2.rs`, `broken_sha3.rs`,
`broken_blake2s.rs` (crossing, recovery before and after the switch, names,
a document under the network's id), `crates/engine/tests/broken_past.rs` (a
node first started after the old families fell and the old bridges' secrets
leaked takes the forger's crossing as no past: the forger's document is
another name), `crates/modkit/src/keyset_tests.rs` (releases, modules, file
digests) and `modules/archive/src/broken_tests.rs` (archives). A broken family
is played by `n333_crypto::broken` in test builds only: its hashes keep 20
bits and a signature that starts with `333.forged` checks in its schemes.
`crates/engine/tests/broken_bridges.rs` breaks both bridge families at once and
shows the forgeries then taken: the test sees a break when there is one.

### 12.7 Releases and modules

The official source signs with a key set: three keys of one release seed, each
resting on one family alone. Scheme 1 is the source key of version 1
(`SecretKey::derive(seed, 0)`); scheme 2 is generation 0 of suite 2's keys of
seed `H_2("333.v2.release.shake", seed)`; scheme 4 is an LMS tree of height 15
with Winternitz parameter 2 over BLAKE2s, of seed `H_3("333.v2.release.lms",
seed)`, one leaf a manifest. Text: `333keys:1:<hex>,2:<hex>,4:<hex>`
(`n333-sign keys SEEDFILE`). A source key that is the first key of the set a
build carries (`OFFICIAL_KEYS`) is read by version 2 only: no reader falls
back to version 1 for it.

Manifest version 2 (`333-manifest-2.txt`): the first line `333-manifest 2`,
then as version 1 with two more digests on each `file` line, `file <program>
<version> <target> <size> <sha256> <sha3-256> <blake2s-256>`, each plain over
the file's bytes. A reader takes a file only when its size and all three
digests match. Its signature file `333-manifest-2.sig` holds one record per
key of the set: `scheme` (u8), length (u32 BE), signature; a reader takes the
manifest only with a valid signature by every key of the set, under
`333.v2.manifest`. The signer picks the LMS leaf as the day's number since
2026-01-01 or the one after the last it used, whichever is later, and notes it
beside the seed (`SEEDFILE.leaves`) before it signs: a leaf never signs twice.
A source publishes versions 1 and 2 side by side while nodes before 0.12 read
version 1.

### 12.8 Archives

The record chain's columns and heads hash with `both` (archive.md 3), and a
snapshot's manifest names each file by its SHA-256, SHA3-256 and BLAKE2s-256
(archive.md 5). An archive signs heads and manifests as its node's identity,
under the name and with the key the node runs it on now (local API `crossed
IDENTITY` lists the documents its crossings made); after a recovery or a
crossing it signs its newest head again with the new key, and nothing else
changes. A reader checks them with the scheme and key its own node
holds for that identity (local API `key IDENTITY`), so a signature in a scheme
the identity left says nothing. An archive written before 0.12 is sealed
again on opening: every column whose window's bits it still holds and every
head, in `both`; the old head signatures are dropped and the newest head is
signed. A snapshot written before 0.12 is not taken.

### 12.9 Moving to a new name (version 1)

The holder of an identity may go on under another name whenever wanted: a new
one, or one with more 3s (4.4). The old name signs "from now on I am this
name", and whoever watched the old one goes on with the new one.

The record is a crossing (kind 111) as in 12.4, body and envelope unchanged.
What is new is who signs it and when it is taken, so a build before this one
refuses it; a node sends it only to a peer whose Hello lists capability 12. To
the others the new name is one that just came: its document is of version 3,
which they take, and both kinds of node run on in one network. A node updated
later is offered the record like any other and takes it then.

**Who signs.** Leaf 0 of each recovery bridge (12.5 uses 1 to 31) signs, under
`bound("333.v2.rec.rename.key", network)`, the 64 bytes of one public key, the
renaming key: generation 0 in suite 2 of the seed
`guarded_SHA3("333.v2.rename.key", backup)`. That key signs the record's whole
body under `bound("333.v2.rec.rename", network)`. The proofs are the two bridges'
and the key's (scheme 2), about 39 KB in all. FROZEN (version 1), and why:

- A leaf of a bridge may sign one message only, and a move's message (the new
  document with the nonce found) is another each time. So the leaf signs the
  one thing that never changes, a key that may sign any number of messages.
- The key is of suite 2 whatever suite the network runs on: leaf 0 can name one
  key for good, and a break of SHA-2 forges no move.
- The node's own bridges and key sign nothing here. A copy of the node's
  folder holds those, and so moves nothing: it takes the backup (4.1). Whoever
  has only the folder can still run the name it holds, old or new, as before;
  changing the key (`333-nano rotate`) ends that.

**The new document.** Version 3 in the suite the identity runs on, `created` the
record's `epoch`, the old document's height and recovery commitments, the key,
generation and node bridges the identity has now, the old name as `ancestor`,
the anchor of a chain of its own, and any nonce that makes the name start with
`333`. The key stays, so the identity's other nodes stay its nodes (4.2), and
the backup rotates, retires, restores and moves on from the new document as
before. The chain must be another: it comes from the key, the seed and the node
number, and with the old number its first values would be those the old name
revealed long ago. `333-nano` draws a number from `2^31` up at random; a
taker refuses the old document's anchor.

**When it is taken.** `epoch` is not before the old document's `created` nor
after the taker's next epoch; the suite is the network's in `epoch`; the
identity is not retired; and its key, generation and bridges are what the taker
holds as its newest. A taker that has not seen the recovery to that generation
waits for it. There is no last day.

**What goes over.** As in 12.4: at the first epoch after `epoch` a node that
watched the old name moves what it holds of it to the new one (when it first
saw it, the epochs it was present in, its pin, its tag) and lets the old one go,
so a believer stays one, counted once. The `created` epoch of the new document
is the move's: a node that never saw the old name counts the new one from its
own record of it, as it does every name. Such a node keeps the record too once
it watches the new name, only to know which name it was (`was`, section 10): the
record says so by the old name's own signature and needs nobody's word.
A node keeps the crossings of each name it watches back through 4 names, and
offers them for as long as it does. Offering is not enough for a node behind a
router, which nobody can ask, so a node that moved also sends the record to each
node it pushes a prayer to, once a run, for the 111 epochs in which an old name
may still be listed (default).

**Two moves of one name** (one backup used on two machines at once): the one
with the greater `(epoch, item id)` stands, unless its rival's name moved on
already; what a node held of the other name goes over to it. `333-nano move`
moves only a name that has not moved.

A document of version 1 has no recovery bridges: `333-nano move` makes the move
by the backup of 12.4, with the nonce found, and so may only before a switch.
Vectors: kind `rename`, which the engine's record is checked against in
`crates/engine/tests/crossing.rs`. Tested in `crates/engine/tests/rename.rs`:
beside a build without capability 12, over restarts, after a rotation, by a node
that comes later, with one family's bridge missing, and by a copy of the folder.

## 13. Nodes without TCP

A browser tab and a worker on a service such as Cloudflare Workers cannot
listen, and a tab cannot open TCP at all. Both run nodes all the same;
nothing in sections 1 to 12 changes for them, and no capability number is
new.

### 13.1 The WebSocket gateway

A node whose settings name `websocket ADDRESS` (333-nano, 333 Standard; only
with the direct transport) also listens there for HTTP. A WebSocket upgrade
(RFC 6455) is joined to a new TCP connection to the node's own listening
address: each binary message is bytes of that stream, in order, and the
node's bytes come back as binary messages (at most 1 MiB each). The bytes are
exactly section 5's, so a tab speaks to the node as any node does, sealed
(section 5.1) or plain; the gateway reads none of them. A plain GET is
answered in text:

    IDENTITY@ADDRESS
    net EPOCH-SECONDS
    genesis GENESIS-IDENTITY

the node's first identity and stated address, the epoch length and the
genesis, which is what a tab needs to make an identity of this network. The
budgets a node keeps per source (spec/entry.md) see the tab's address: the
gateway's connection is known by the address its WebSocket came from, or by
the one an HTTP proxy beside it names (`Cf-Connecting-Ip`, else the last
`X-Forwarded-For`), believed only from a loopback or private address. A
gateway holds at most 256 open WebSockets and gives a request 10 seconds and
8 KiB to arrive. The site proxies `/gateway` to its node's gateway
(333-site `--gateway`), so a page of the site reaches it on its own origin.

A tab's node is n333-zero's board compiled to WebAssembly (`n333-web`,
`site/assets/web/`), run in a Web Worker. Its journal (4 MB) and its key are
kept in the browser's IndexedDB (`333-tab`), saved at each new epoch, every
5 minutes and when the page is hidden; it dials only its gateways, never an
address it learned. Its backup is section 4.1's, so `333-nano restore` and
333 Standard's restore run the identity on, under the same name.

### 13.2 A Worker's kit

A Worker prays from a kit made ahead (`/worker.mjs` on the site, with the
tab's WebAssembly): one identity, its address records signed every 90 epochs
(as `n333_zero::ahead` signs a board's) and, for each epoch of the kit, its
Hello and its Leaf, framed. The Worker holds no key or backup, signs and
hashes nothing; the backup is shown to the person who made the kit and stays in
`backup.txt` beside it, which is not part of the worker.
`kit.json` (format 1, FROZEN) names `identity`, `net` (epoch seconds),
`genesis`, `made`, `first` and `count` (the epochs held), `records` (each
`[epoch, offset, length]` in `kit.bin`), `bye` (`[offset, length]`), `table`
and `frames` (offsets in `kit.bin`) and `contacts` (`IP:PORT` of nodes to
pray to). `kit.bin` holds the records' Items frames and a Bye frame, then the
table: `2 * count + 1` offsets (4 bytes, big-endian) from `frames`; epoch
`first + i` has its Hello at entry `2i` and its Leaf at `2i + 1`, each ending
where the next entry starts. A node reads the same kit out of a file somebody brought
(`offline.md` section 4) and says its prayers with its own.

A Durable Object's alarm wakes the Worker once an epoch, 30 to 300 seconds of
333 minutes into it (the same share of a shorter epoch), the moment taken from
the identity so that Workers made apart do not knock together; a daily cron
only checks the alarm is set. A wake in epoch `e` sends each of at most 2
contacts, at most 3 connections in all, Hello(e), the newest record of an
epoch not after `e`, Leaf(e - 1) (but in the kit's first epoch), Leaf(e) and Bye, plain, and reads for at
most 3 seconds. A wake that failed is made good by the next: Leaf(e - 1) still
counts during `e` (section 7). Each wake is recorded in the Durable Object's
table (time, epoch, contact, outcome, bytes sent and heard, milliseconds),
shown on the Worker's page. When the kit runs out (after about three years
by default) the Worker says so there and sends nothing; the identity runs on
from its backup in 333-nano or 333 Standard.
