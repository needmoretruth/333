# 333 v2: judging the network from a sample

This file specifies how a node judges the whole network once it has heard of
more identities than it watches (K: program default 3,000 on a PC, 300 on a small
board). It builds on `stable.md`: hashing (section 1), frames (5), records (7),
counting (8). `spec/vectors/sample.txt` holds its test vectors;
`n333-conform check spec/vectors/sample.txt` checks an implementation against
them. The measurements are from `n333-lab sample N K EPOCHS` and
`n333-lab attacks N K` (section 7).

Rules are **protocol** (every node does or refuses it; values marked FROZEN change
only with a new kind or rule number), **default** (this program; another may
differ and still talk to 333) or **choice** (the user sets it).

## 1. What an attacker cannot do, and what only costs it

Nothing here asks any node to trust a count another node reports, and no value
shared between nodes picks what a node samples.

Cannot (whatever it spends):

- **Pick which identities a node samples by choosing identities.** The sample is
  chosen by the item id of an identity's newest address record, a hash of a
  record signed by that identity. Grinding identity documents (cheap: 146 bytes,
  prefix `333`) moves nothing; crowding Sybils into one corner of identity space
  changes nothing beyond what the same Sybils spread out would.
- **Move an identity's sample key without a new signature.** A node takes only the
  one encoding of a record (section 3); re-encoding a signed record to roll a new
  item id is refused.
- **Invent a record or a leaf, or count an identity present for a node.** Records
  verify under the identity's key, leaves under its presence tree (stable.md 3,
  7); a relay can only pass on or hide.
- **Hide an identity from a node that has one honest path to it.** A node asks
  every path (its neighbours, the identity's own node, the identity's DHT
  holders) until no leaf is missing (stable.md 8; entry.md 10); the identity also
  pushes to the nodes that sample it. Hiding needs every path, and the direct one
  is the identity's own.
- **Learn in advance where a node will look and get in there more cheaply than
  anywhere else.** A node's centre is public (its routing id), but a key near it
  costs the same signatures as a key anywhere: on average N/K signatures per key
  that lands within a node's reach.
- **Make a node read or store more than about K records.** A record farther than
  the node's reach is refused before its signature is checked; reconciliation
  covers only the sampled ranges.

Costs (the attacker can, and pays for each unit):

- **Inflate an estimate.** Each counted Sybil is a real identity in every
  respect: an address record (one SLH-DSA signature, 0.3 to 1 s of CPU) renewed
  every 111 epochs, and a valid leaf pushed every epoch from a presence tree it
  committed to. Measured: 0.94 to 1.07 counted per signature, against one node or
  against all, concentrated or not (section 7). An attacker that pays for M such
  identities raises everybody's estimate by about M, exactly as M honest users
  would: the count cannot tell a cheap user from a Sybil, it only makes each one
  cost the same.
- **Push honest identities out of one node's table.** Keys that land within a
  node's reach replace its farthest honest entries. Each costs N/K signatures on
  average (a key landing within reach is a 1 in N/K draw); the node's estimate
  stays unbiased (it rises by the Sybils, about 1 per signature), but it watches
  fewer honest identities and its own view of them is noisier.
- **Lower an estimate by hiding.** Holding every relay of a node removes only what
  arrives by relays alone: measured -9% when all four relays hide (the direct
  path still brings 91%). Holding the identity's own connection as well is
  holding the identity.

## 2. The sample (protocol)

    key(identity)   = item_id(102, newest address record bytes)   (first 8 bytes of H, stable.md 1)
    centre(node)    = the first 8 bytes of the node's routing id (entry.md 2)
    distance(k, c)  = k XOR c, read as an unsigned 64-bit number

- **Freshness.** A record signed in epoch `s` counts in epochs `s - 1` to
  `s + 110`: `fresh(s, e) = s <= e + 1 and e < s + RECORD_LIFE`, `RECORD_LIFE =
  111` (FROZEN). A node renews its record every `RESIGN_AGE = 37` epochs
  (default), and whenever its address changes. Stale records leave the sample;
  the share of records whose owner has left (ghosts) is what the present share
  below measures.
- **The table.** While a node heard of at most K identities it watches all of
  them and its reach is `2^64 - 1` (no limit): it counts exactly. Beyond K it
  keeps the K fresh identities whose keys lie nearest its centre, and its reach:
  every fresh identity whose key is nearer than the reach and that the node heard
  of is in the table. Admitting a nearer one when full drops the farthest and
  pulls the reach in to the dropped key; a record at or beyond the reach is
  refused before its signature is checked. Pinned and local identities are kept
  beyond K and do not count against it. Vectors: kind `sample_admit`.
- **A new key.** When a watched identity's newest record has a key at or beyond
  the reach, the identity leaves the table (a nearer one may have been refused).
- **Growing back.** When fewer than K/2 sampled identities lie within the reach
  (the network shrank), the reach doubles at the next epoch.

## 3. One encoding (protocol)

A node refuses an address record whose bytes are not exactly the postcard
encoding of the envelope they decode to, with a body that is exactly the encoding
of the address it decodes to. Postcard varints accept overlong forms; without this
rule one signature would buy any number of item ids. Vectors: kind `sample_key`
(the second vector writes the envelope's length one byte too long: refused).

## 4. The estimate (protocol of the number shown; no rule reads it)

    estimate = floor((held - 1) * 2^64 * present / ((reach + 1) * held))

`held` is the number of sampled identities within the reach, `present` how many
of them this node counted present in the epoch (stable.md 8, C1), and `reach` the
distance of the farthest held key. `(held - 1) / (reach / 2^64)` is the
k-minimum-values estimate of how many fresh identities there are (unbiased, relative
error about `1 / sqrt(held)`); the present share of the sample carries it to the
present ones. With reach `2^64 - 1` the estimate is `present`, a count. Every held
identity counts, also one that entered the sample in the epoch itself (it entered
because it had just signed; leaving it out biased the estimate by -1.2% in
simulation). Integer arithmetic, one rounding. Vectors: kinds `sample_fresh`,
`sample_estimate`.

C1, C2 and C3 are unchanged: a node marks present or absent only the identities it
watches.

## 5. Reaching the nodes that sample an identity (protocol and default)

- **Frame 18 Range** `{centre: u64, reach: u64}`, capability 3. A node whose reach
  is below `2^64 - 1` sends it before its first Symbols when it opens a
  reconciliation, and before its Difference when it answers one. Each side then
  codes only its records of identities whose keys lie within the other's range
  (the opener its own range plus its own identities), and sends only wanted
  records within the other's range. An old node skips the frame and reconciles
  everything, as before (protocol).
- **Pushes.** Each epoch a node pushes its own leaves to the DHT holders of each
  of its keys (the nodes whose routing ids lie nearest `key || 0^24`, so whose
  centres lie nearest the key: those that sample it), besides its neighbours and
  pinned identities. In the epoch it signs a new record, the record goes along
  (default).
- **Reconciliation partners.** In turn a neighbour and a holder of the node's own
  centre, whose sample is nearly its own (default).

## 6. Status (default)

The local API's `status` answer carries `estimate`, `held` and `exact`
(stable.md 10). `333-nano status` shows the estimate when it is not a count.

## 7. Measured (n333-lab, 2026-11-30)

The simulator runs a population of N identities with churn (0.1% leave and as
many arrive each epoch, 5% of the present go offline and 25% of the offline come
back each epoch, 1% change address), the real watch table and estimate, real
frame encodings and the real rateless decoder; signatures are stubbed. Truth is
the number present in the epoch. 12 observers per rule, 100 measured epochs after
120 of warm-up. Design A: m secret intervals of identity space (32 at K = 3,000,
16 at K = 300), median of the scaled counts, newcomers placed at once (generous to
A); A2 asks for two paths per leaf. Hypothesis B: an interval of K/N chosen after
the epoch, its leaves asked from sources that each hold K identities.

Estimate error in an honest network (mean, RMS, 95th percentile of |error|):

| N | K | C nearest records | A, 1 path | A, 2 paths | B |
|---|---|---|---|---|---|
| 100,000 | 3,000 | -0.28%, 2.45%, 4.78% | +0.50%, 3.15%, 5.95% | -0.40%, 3.19%, 6.29% | -78% |
| 1,000,000 | 3,000 | -0.03%, 2.13%, 4.08% | +0.38%, 2.43%, 4.91% | +0.79%, 2.50%, 4.91% | -98% |
| 100,000 | 300 | -0.61%, 6.80%, 12.91% | -0.73%, 9.05%, 16.90% | +3.47%, 9.12%, 15.33% | -98% |
| 1,000,000 | 300 | +0.56%, 6.63%, 13.13% | +1.21%, 9.60%, 21.42% | +1.62%, 6.34%, 15.03% | -99.7% |

What one node keeps and receives per epoch under the chosen rule (observer 0):

| N | K | watched | table in memory | records on disk + 2 epochs of leaves | received per epoch |
|---|---|---|---|---|---|
| 100,000 | 3,000 | 2,951 | 369 KB | 91.6 MB | 4,009 KB |
| 1,000,000 | 3,000 | 2,999 | 375 KB | 93.0 MB | 3,988 KB |
| 100,000 | 300 | 275 | 34 KB | 8.5 MB | 397 KB |
| 1,000,000 | 300 | 275 | 34 KB | 8.5 MB | 391 KB |

A tenfold N leaves every number in a row pair within noise: state and traffic
depend on K. Received per epoch is about 84 new records (29,979 B each, mostly the
signature) and 2,200 leaves (714 B) at K = 3,000. One reconciliation with a node
of another centre sends about 1.35 K symbols (4,064 symbols, 64 KB at K = 3,000;
480, 8 KB at K = 300), with a node of nearly the same centre a few hundred.

Attacks at N = 100,000 (estimate against the honest truth; counted identities per
signature the attacker paid):

| attack | K | C nearest records | A, 1 path | A, 2 paths |
|---|---|---|---|---|
| (a) 2,000 Sybils within 0.1% of identity space | 3,000 | 0.95 per signature | 0.00 | 0.04 |
| (a) same | 300 | 0.97 per signature | 0.00 | 0.00 |
| (b) 2 of 4 relays hide | 3,000 | -0.34% | -1.98% | -2.99% |
| (b) 4 of 4 relays hide | 3,000 | -9.21% | -10.62% | -100% |
| (b) 4 of 4 relays hide | 300 | -8.45% | -8.33% | -100% |
| (c) 5,000 signatures aimed at node 0 | 3,000 | 1.07 per signature (156 landed) | 60.03 per signature | 59.98 per signature |
| (c) same | 300 | 0.94 per signature (12 landed) | 588.72 per signature | 587.71 per signature |

Design A ignores concentrated Sybils by luck of placement only. Ground into its
intervals (which its pulls reveal), each Sybil still needs one signed record, but
counts N/K-fold in the scaled interval counts, because grinding identity
documents into an interval costs nothing; two paths per leaf do not help, since
the Sybils deliver their own leaves. The chosen rule asks a
signature per counted identity everywhere, which is the reason it was chosen:
under it an attacker cannot buy a node's view cheaply, only pay per identity.
Hypothesis B shows only the identities some source happened to hold, a share of
about `1 - (1 - K/N)^S` with S sources (8 here): a source cannot hold an interval
chosen after the epoch unless it holds everybody, so it undercounts by most of the
network.
