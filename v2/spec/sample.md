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
  prefix `333`) moves nothing; crowding identities into one corner of identity space
  changes nothing beyond what the same identities spread out would.
- **Move an identity's sample key without a new signature.** A node takes only the
  one encoding of a record (section 3); re-encoding a signed record to roll a new
  item id is refused.
- **Invent a record or a leaf, or count an identity present for a node.** Records
  verify under the identity's key, leaves hash down to its presence chain's anchor (stable.md 3,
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

Costs (anyone can, and pays for each unit):

- **Add to the count by running more identities.** This is not an attack: 333
  counts running nodes, not people, so every identity that keeps pushing valid
  leaves is a node and counts as one, whoever runs it and however many one
  machine runs. Each costs an address record (one SLH-DSA signature, 0.3 to 1 s
  of CPU) and a valid leaf pushed every epoch from a presence chain it committed
  to (the leaf keeps the record in the samples, as for every identity). What the
  sampling rule guarantees is that nobody gets more than one count per identity
  run: measured 0.94 to 1.07 counted per signature, against one node or against
  all, crowded or not (section 7). M more identities raise everybody's estimate
  by about M, the number of nodes added.
- **Push other identities out of one node's table.** Keys that land within a
  node's reach replace its farthest entries. Each costs N/K signatures on
  average (a key landing within reach is a 1 in N/K draw), once: a landed
  identity that keeps pushing leaves stays until the node's own centre moves (its
  address changes); the node's estimate stays unbiased (it rises by the new identities, about 1 per signature), but it watches
  fewer of the others and its own view of them is noisier.
- **Lower an estimate by hiding.** Holding every relay of a node removes only what
  arrives by relays alone: measured -9% when all four relays hide (the direct
  path still brings 91%). Holding the identity's own connection as well is
  holding the identity.

## 2. The sample (protocol)

    key(identity)   = item_id(102, newest address record bytes)   (first 8 bytes of H, stable.md 1)
    centre(node)    = the first 8 bytes of the node's routing id (entry.md 2)
    distance(k, c)  = k XOR c, read as an unsigned 64-bit number

- **Freshness.** An identity is in a node's sample in epoch `e` while
  `alive(s, seen, e) = s <= e + 1 and e < max(s, seen) + RECORD_LIFE`, with `s`
  the epoch of its newest address record, `seen` the newest epoch this node
  counted it present (0 before its first leaf) and `RECORD_LIFE = 111` (FROZEN).
  A record alone, before any leaf, is fresh for 111 epochs from its own epoch
  (`fresh(s, e) = alive(s, 0, e)`). A node signs a new record when its key or
  offers change (a new address alone: a where record, below), and when it comes back after running through none of the
  last 99 epochs (`RESIGN_AGE`, default; the nodes that sampled it are letting it
  go, and its pushes carry a new record), no other time: its leaves keep it in
  the samples. An identity not seen for 111 epochs leaves the sample (ghosts,
  what the present share below measures); its entry stays outside the sample,
  its address still a way back to the network after a long outage, until the
  table holds more than K (below). Records are 30 KB and every sampler receives each, so
  records signed only to stay fresh were the second largest line of a node's
  traffic after address changes (until 2026-11-30 a node renewed its record every
  99 epochs). Simulated (`n333-lab sample N K 300 R MOVES MODE`, address records
  received per epoch, estimate RMS error), with 1% of the running identities
  changing address an epoch: at K = 3,000 (N = 30,000) renewing every 99 epochs
  45.0 records, 2.06%, liveness through leaves 28.9, 2.03%; at K = 300 (N =
  3,000) 3.98, 6.83% and 2.85, 6.77%. With 0.1% changing address an epoch: 30.6
  and 5.1 records at K = 3,000, 3.0 and 0.5 at K = 300, the RMS errors within
  noise of each other. Address changes were then the largest line (26 of the 29
  records at K = 3,000); since 2026-12-05 they sign where records (below), and
  2.7 records an epoch remain at K = 3,000, 0.3 at K = 300 (section 7).
- **A move: the where record (kind 109, stable.md 7).** When only an identity's
  address (or its door's) changed, it signs a where record `{rule, epoch,
  identity, follows, addr}` under `bound("333.v2.rec.where", genesis)`, not a
  new address record: `follows` is the sample key of its newest address record,
  so the key, and the identity's place in every table that holds it, stay. A node
  takes one only of an identity it watches, when `follows` is the key it holds,
  its epoch is after the address record's and at most the next epoch, its rule
  known and its signature that of the identity's current key; the newest counts,
  and a new address record ends it. It changes only where the identity is
  dialled: the static key, mode and offers stay the address record's. It is not
  passed on in reconciliation (a node needs an address only to dial it). Program
  default: it goes with the identity's pushes in its epoch and the next (to its
  key's holders and its neighbours), a Find answer carries it after the address
  record, and a node whose dial to a watched identity fails asks one holder of the
  identity's key for it (Find), at most once an identity and 8 identities an
  epoch. It is held in memory only. A node whose address record is out of date
  leaves no record at a meeting point until its next one. Before 2026-12-05 a
  move signed a new address record: a new key, so the identity left every table
  that held it and its age there (the neighbour choice's, section 5) began again,
  while identities that never move kept theirs. Vectors: kind `where`.
- **Old records.** A record whose own epoch is more than 110 epochs past comes
  in outside the sample: it counts against nothing, pushes nobody out and moves
  no reach, and it is not passed on in reconciliation. Its identity joins the
  sample with its first leaf counted. When the table holds more than K at an
  epoch's start, entries outside the sample go first: old records whose leaf did
  not come within 2 epochs (`GRACE`: the whole first epoch watched and the
  next), then the longest unseen. At most K old
  records wait at a time. So a newcomer to a network older than the record life
  counts everybody in its first epoch, and a record replayed after its identity
  stopped takes nobody's place. Vectors: kind `sample_alive`.
- **The table.** While a node heard of at most K identities it watches all of
  them and its reach is `2^64 - 1` (no limit): it counts exactly. Beyond K it
  keeps the K fresh identities whose keys lie nearest its centre, and its reach:
  every fresh identity whose key is nearer than the reach and that the node heard
  of is in the table. Admitting a nearer one when full drops the farthest and
  pulls the reach in to the dropped key; a record at or beyond the reach is
  refused before its signature is checked. At each epoch's start the node drops
  the entries outside the sample past their grace, then the farthest sampled ones
  beyond K. Pinned and local identities are kept
  beyond K and do not count against it, and so (program default) are the
  neighbours and the oldest identities up to 16 (section 5, Neighbours). Vectors: kind `sample_admit`.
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

The sample is of nodes: each identity document is one entry, so each node of an
identity (stable.md 4.2) is sampled, and counted, on its own. The same
estimator gives the official counts (stable.md 8, counts version 1) with
`present` replaced by the number of held nodes standing (C3) for the believers,
and by those counted present in the current epoch for the nodes praying now.
Vectors: kind `counts`.

## 5. Reaching the nodes that sample an identity (protocol and default)

- **Frame 18 Range** `{centre: u64, reach: u64}`, capability 3. A node whose reach
  is below `2^64 - 1` sends it before its first Symbols when it opens a
  reconciliation, and before its Difference when it answers one. Each side then
  codes only its records of identities whose keys lie within the other's range
  (the opener its own range plus its own identities), and sends only wanted
  records within the other's range. An old node skips the frame and reconciles
  everything, as before (protocol).
- **The DHT table holds nodes met anywhere** (entry.md 3), not only watched
  identities: 16 a bucket, 2 a /24 or /48. A node that samples needs paths to the
  nodes near its centre, and those are mostly identities it does not watch once N
  is far above K² (default).
- **Pushes.** Each epoch a node pushes its own leaves to the DHT holders of each
  of its keys (the nodes whose routing ids lie nearest `key || 0^24`, so whose
  centres lie nearest the key: those that sample it), besides its neighbours and
  pinned identities. When it starts and then every 4 epochs (`LOOKUP_EVERY`;
  each lookup is several connections) it looks up its own place and the holders of up
  to 4 of its keys (in turn), and pushes to the holders the lookups found, at the
  addresses they were found at. In the epoch it signs a new record, the record
  goes along (default).
- **Gathering.** Every sixteenth of an epoch while a leaf of a sampled identity is
  missing, the node asks, for each bucket of its table that is the path of a
  missing key, one contact of that bucket, the next one each round. A key's path
  is the bucket the key falls in, seen from this node: every contact there lies
  nearer the key than this node, so it samples the key as well and holds its
  leaf. When that bucket is empty, the nearest nonempty bucket farther out is the
  path, and the key is looked up once that epoch so the nodes near it enter the
  table. The connection pulls only the leaves whose path it is (and the peer's
  own) and reconciles the records of both samples. From the eighth round of each
  epoch the node also asks up to 8 missing identities' own nodes a round, those
  that take connections (default).
- **Pinned identities outside the sample.** The user chose to watch them, so
  their records must keep coming although no reconciliation carries them. On a
  connection to a pinned identity whose key lies outside this node's range, when
  its record's age is a multiple of 99 epochs (`RESIGN_AGE`) or the batch record its leaves will need next
  is missing, the node sends Find for the identity; the answer carries its
  address record and its two newest batch records (entry.md 3). A pinned
  identity that moved to an address nobody near this node knows is found by the
  DHT lookup of its record only (default).
- **Reconciliation partners.** In turn a neighbour and a holder of the node's own
  centre, whose sample is nearly its own (default).
- **Neighbours (default, `crate::policy`).** Pinned first, half the other slots
  to the oldest by age class (powers of two), one per /16 first, the rest by a
  secret rank of IP groups. An identity's age is the epochs since this node (or
  its invitation's contact) first saw it while it ran in at least 2/3 of the
  epochs counted of it, else the epochs counted present; at most 1,024
  (`AGE_CAP`), so every identity that old ties and the age slots of all nodes do
  not fall to the few oldest. Before 2026-12-05 the age was the epochs counted
  present of the last 333, so a burst of identities that ran steadily tied with
  the oldest after 256 epochs. The table keeps past K the neighbours and the
  next oldest up to 16 (`KEEP`): a burst of new keys nearer the centre pushes the
  others out of reach, and without this the age slots would have no old identity
  left to choose. Their records come by Find on a connection to them, as a pinned
  identity's do. Measured in section 7 (`n333-lab attacks N K M`).

## 6. Status (default)

The local API's `status` answer carries `estimate`, `held` and `exact`, and the
official counts `believers` and `praying` (stable.md 10). `333-nano status`
shows the two counts, and says whether they are estimated from its sample or
counted.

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

Distortions at N = 100,000 (estimate against the true number of running identities;
counted identities per signature paid):

| attack | K | C nearest records | A, 1 path | A, 2 paths |
|---|---|---|---|---|
| (a) 2,000 identities crowded within 0.1% of identity space | 3,000 | 0.95 per signature | 0.00 | 0.04 |
| (a) same | 300 | 0.97 per signature | 0.00 | 0.00 |
| (b) 2 of 4 relays hide | 3,000 | -0.34% | -1.98% | -2.99% |
| (b) 4 of 4 relays hide | 3,000 | -9.21% | -10.62% | -100% |
| (b) 4 of 4 relays hide | 300 | -8.45% | -8.33% | -100% |
| (c) 5,000 signatures aimed at node 0 | 3,000 | 1.07 per signature (156 landed) | 60.03 per signature | 59.98 per signature |
| (c) same | 300 | 0.94 per signature (12 landed) | 588.72 per signature | 587.71 per signature |

Design A ignores crowded identities by luck of placement only. Ground into its
intervals (which its pulls reveal), each such identity still needs one signed record, but
counts N/K-fold in the scaled interval counts, because grinding identity
documents into an interval costs nothing; two paths per leaf do not help, since
those identities deliver their own leaves. The chosen rule asks a
signature per counted identity everywhere, which is the reason it was chosen:
under it an attacker cannot buy a node's view cheaply, only pay per identity.
Hypothesis B shows only the identities some source happened to hold, a share of
about `1 - (1 - K/N)^S` with S sources (8 here): a source cannot hold an interval
chosen after the epoch unless it holds everybody, so it undercounts by most of the
network.

Routing at N above K² (`n333-lab route N K EPOCHS [1]`, 12 measured epochs,
24 observers): every node holds a DHT table of the nodes it met (16 a bucket,
a full table unless said), leaves move as section 5 says, a node keeps a leaf only
of an identity it samples, a leaf counts while it arrives in its epoch or the
next. Present is the share of the sampled identities that ran whose leaf reached
the observer in time; the honest network has every identity running, churn as
above. The quarter table holds each contact a full table would hold with odds
1/4 (a node that met few nodes), and looks a key up when its bucket is empty.

| N | K | network | table | present | estimate mean, RMS, p95 | connections an epoch |
|---|---|---|---|---|---|---|
| 1,000,000 | 300 | all run | full | 100.000% | +0.60%, 5.34%, 10.72% | 19 |
| 1,000,000 | 300 | all run | quarter | 100.000% | +0.60%, 5.34%, 10.72% | 18 |
| 1,000,000 | 300 | churn | full | 99.909% | +0.26%, 5.48%, 10.99% | 26 |
| 1,000,000 | 300 | churn | quarter | 99.115% | -0.57%, 5.61%, 12.05% | 36 |
| 10,000,000 | 3,000 | all run | full | 100.000% | -0.06%, 1.57%, 3.29% | 38 |
| 10,000,000 | 3,000 | all run | quarter | 100.000% | -0.06%, 1.57%, 3.29% | 38 |
| 10,000,000 | 3,000 | churn | full | 99.990% | +0.20%, 2.11%, 4.08% | 74 |
| 10,000,000 | 3,000 | churn | quarter | 98.982% | -0.80%, 3.69%, 6.26% | 143 |

Asking for each key its nearest contact instead of a bucket's contacts in turn
delivers the same and opens 3.5 to 4.7 times the connections (68 against 19 at
1,000,000 and K = 300, 179 against 38 at 10,000,000 and K = 3,000). Without own
nodes from the eighth round, churn leaves 99.714% (1,000,000) and 99.966%
(10,000,000) present. Without the lookup of an empty bucket the quarter table
leaves 99.710% present in the honest network. A table that met few nodes is the weak case under churn: about 1% of sampled leaves miss, and at K = 3,000 the estimate's RMS error grows from 2.1% to 3.7% (a running node's table fills as it meets nodes, which this run does not model). The engine's lookup finds all 8
true holders of a key in 100% of 200 lookups at both sizes with everybody
running (44 and 46 questions), 99.5% at 1,000,000 under churn.

The table grows with the logarithm of N, not with N: about 260 nodes in 19.5
buckets, 25 KB at N = 1,000,000; 315 nodes, 30 KB at 10,000,000; 376 nodes,
36 KB at 100,000,000 (`n333-lab table N`). Its bound is 16 nodes of 96 bytes a
bucket whatever N.

A burst of new identities against light nodes' neighbours (`n333-lab attacks N
K M [0]`, 2026-12-05): the honest network of section 7's churn runs 400 epochs,
then one operator starts M identities per honest one at once in 64 /16s, each
present every epoch and never moving (the steadiest an attacker can be). Eight
light nodes per rule watch K of the population on the real watch table and choose
8 neighbours a epoch with the engine's own functions; honest identities stand in
/16s of their own. The share of neighbour slots the attacker holds, and of light
nodes whose every neighbour is its, averaged over the 1,100 epochs after the
burst (its identities reach `AGE_CAP` at 1,024):

| N | K | M | before: age = present of 333, a move re-keys | age, keep, a move re-keys | after: age, keep, where records |
|---|---|---|---|---|---|
| 3,000 | 300 | 1 | 53.0%, 0.7% eclipsed | 20.8%, 0% | 18.5%, 0% |
| 3,000 | 300 | 10 | 80.5%, 24.5% | 42.4%, 0.1% | 39.7%, 0% |
| 30,000 | 3,000 | 1 | 25.0%, 0% at +256 | 0.0%, 0% at +256 | 1.6%, 0% at +256 |

At K = 3,000 the run was cut at +256 epochs (a run to +1,100 takes hours on the
lab desktop); there the table holds about 1,600 /16s of honest identities against
the attacker's 64, so one per /16 already keeps it out of all but the old rule,
which ranked the attacker's steady presence first.

With no age at all (secret rank and /16 only) the shares were 33.3% (M = 1) and
75.5% (M = 10). The age before 2026-12-05 did worse than none at M = 1: honest
identities that changed address got new keys, left the tables and began again at
age 0 while the attacker's kept aging. The age now without the kept identities
held 52.5% and 79.3% with moves re-keying, 19.8% and 44.2% with where records.
What remains is the slots ranked by secret, drawn from a table the burst fills
(85% the attacker's at M = 10): they are what lets new honest nodes in (4 to 40%
of the slots went to honest identities that started after the burst).

Traffic of a node an epoch with where records (`n333-lab sample N K 300 0 100
MODE`, MODE 1 before, 2 after: a move signs no address record): at K = 3,000 (N =
30,000) 28.9 address records before, 2.7 after; at K = 300 (N = 3,000) 2.8 and
0.3. A where record (29,900 B) reaches the 8 holders and 8 neighbours of the
identity that moved, about 0.13 an epoch per node with 1% moving, and a node
fetches one for about 0.08 of its 8 neighbours an epoch, each Found about 120 KB
(address, where and two batch records): about 1.8 MB a month (computed, not
simulated). A month (129.7 epochs) of address and where records: 112 MB before,
12.3 MB after at K = 3,000; 10.9 MB and 3.0 MB at K = 300.

Reads of a node holding 1,000 identities and of its one peer (`n333-lab many`,
bytes read through system calls an epoch): 7.0 MB and 12.8 MB before leaf
handling stopped reading a leaf to learn whether it holds one and checking
copies it already counted, 3.4 MB and 3.1 MB after (read calls 31,379 and
86,499 before, 14,081 and 18,694 after). What remains is read to be sent (own
leaves, the upper trees that prove them) or the identity document a pull needs
for each identity it asks for.

Memory while joining does not grow with the records taken in (default). A
connection that owes records keeps their places in the journal and reads two
Items frames of at most 128 KB at a time, the next when the runtime says it wrote
them; a node's own pushes wait the same way. The runtime reads a frame off a
socket only while the frames not yet handled fit in 256 KB over all connections
(one larger frame is read alone), so a slow verifier slows the sender through
TCP instead of filling memory. Records wait for a missing signer up to 256 KB.
Peak resident memory of the node holding 1,000 identities and of the node that
joins it (`n333-lab many`): 35.7 MB and 32.2 MB before, when every record owed
was read into frames at once and every frame received was queued; 6.8 MB and
4.4 MB after. The joining node's peak with 10, 300 and 1,000 identities is
3.8, 4.5 and 4.4 MB, about 0.6 KB an identity over a 3.8 MB base (2 MB of it the
runtime's mappings), so about 5.5 MB at K = 3,000 and 3.9 MB at K = 300. Its
working set over three epochs is 3.2, 3.3 and 3.7 MB. Taking 1,000 records takes
3 s instead of 2 s.
