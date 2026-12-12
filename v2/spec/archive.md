# 333 v2: archives and serving recent records

A node counts only what it watches, for one window of 333 epochs, and forgets
the rest. An archive keeps the record longer: what serving nodes observed of each
identity, the identity documents, the newest chain values, and a record chain
that seals each epoch. This file specifies how a node serves what it observed
(section 1), the record chain (section 3), an archive's files (section 4), its
snapshots and how they pass from archive to archive over 333 (section 5) and
the bucket layout (section 6).
`spec/vectors/archive.txt` holds the test vectors;
`n333-conform check spec/vectors/archive.txt` checks an implementation.

Each rule is **protocol** (another implementation must do the same),
**default** (what this program does) or **choice** (what the user sets), as in
`entry.md`.

## 1. Serving recent records (protocol)

**Offer.** A node that serves lists capability 5 (FROZEN) in its address record,
never in Hello: the address record gets a last field `offers`, a list of
`(cap u16, epochs u32)` (FROZEN layout), here `[(5, n)]` with `n` the epochs of
the current window its watch has run (0 to 333). An asker finds servers in the
records it already holds, without dialling anyone to learn. The record names a
capability and a number, never a program or product: what software a node runs
is nobody's business. A node holding several identities offers only in its
first identity's record: one record per node is all an asker needs. `n` is
what the node held when it signed; an asker adds the epochs since the record's
own epoch, at most 333 in all, so a node never signs a record only to raise the
number, and one that was down meanwhile says so in the `ran` of its answers.
A node beside which a full archive published a snapshot also offers
capability 6 (FROZEN), `(6, n)` with `n` the epochs the snapshot covers
(section 5); an asker adds the epochs since as for 5, without the 333 bound.

**Request.** Recent (kind 20, FROZEN): `after` (an identity or none), `most`
(u16), `documents` (bool). It asks for the identities the node watches, in
ascending byte order, strictly after `after`.

**Answer.** Observed (kind 21, FROZEN): `refused` (u8), `closed` (u64), `ran`
(runs), `seen` (list), `more` (bool). `closed` is the newest epoch whose counts
are final at the serving node (`current - 2`, `closes` in `n333-rules`). Each
`seen` entry:

| field | what |
|---|---|
| `identity` | 32 bytes |
| `first_seen` | u64, the first epoch the serving node saw it |
| `since` | u64, the epoch it has watched it from (in the window, watched = epochs from `since` that are in `ran`) |
| `rule` | u16, the rule number of its newest address record |
| `present` | runs: the epochs the serving node counted it present |
| `value` | optional `(epoch u64, 32 bytes)`: the newest chain value the node holds |
| `document` | optional bytes: its 146-byte identity document, only when asked |
| `proof` | optional bytes: an equivocation proof of it the node holds |

**Runs** (FROZEN) say which of the 333 epochs `closed - 332 ..= closed` are in a
set, oldest first, as alternating lengths: off, on, off, on, ... The first
length may be 0; no other may be; a trailing off run is left out; the lengths
sum to at most 333. Epochs before 0 are off. Only this one encoding is taken:
an answer with another is refused. `[32, 10, 190, 1, 99, 1]` is 10 epochs on
after 32 off, one after 190 more, one at `closed`. `ran` says which epochs the
serving node's watch ran at all, so an epoch it was down is never read as an
absence.

**Pages.** At most `min(most, 256)` identities and about 60 KB a page; `more`
is set when identities remain after the last one given.

**Refusals** (FROZEN codes): 0 served, 1 this identity's share of the epoch is
used, 2 the fresh share it falls under is used (its network address's, or all
fresh identities' together), 3 the node's share is used, 4 the node does not
serve, 5 no identity shown, 6 no such snapshot file now. A refused answer
carries no `seen`.

**Who is served.** Only a connection whose Hello showed an identity. A Hello
only claims one, so an asker may also prove it: Prove (kind 22, FROZEN),
`epoch` (u64), `scheme` (u8), `signature` (bytes), the asker's signature under
`bound("333.v2.serve.prove", genesis)` over the server's identity (the one its
Hello on this connection showed, 32 bytes) followed by `epoch` as 8 bytes BE,
taken within one epoch of the server's. Vectors: `serve_prove`. Every answer
counts at least 16 KiB, so empty asks cost the asker too.

**Established and fresh.** An asker is established when it proved itself and
the serving node has itself counted it present in at least 24 epochs of its
window (a week of the main network's epochs): history no fresh identity can
have. An established asker's answers are charged to its identity and to the
node. Any other asker is fresh: charged to its identity, its network address
(an IPv4 address or an IPv6 /64, never stored, only a keyed hash in memory for
the epoch; every loopback connection, as through an onion service, is one
address), all fresh askers together, and the node. A node checks a proof only
from an identity it counts as established, at most 4,096 a node an epoch,
never per address (an onion service is one address for honest and flooding
askers alike); a proof that fails is charged to the address like an answer.

**Shares** (default): per identity 1 MiB an epoch, per network address 2 MiB
(fresh), all fresh askers 4 MiB, the whole node 8 MiB; they start again each
epoch. Why these numbers: a whole watch table of 3,000 identities is about
300 KB without documents and 750 KB with them, so one asker takes a whole
table each epoch within its own share; fresh identities cost nothing to make,
so the address share stops a flood from one place, and the fresh share stops
a flood from many, or through one onion service, from taking the half kept
for established archives; and the node share bounds the worst case at 8 MiB
an epoch, about 420 bytes a second on the main network's 19,980-second epoch,
while an archive asks a node about once in 111 epochs. Each bad proof costs
its sender a whole signature (about 30 KB), so using up the checks costs a
flood about 120 MB an epoch.

**Asking** (default). An asker asks only servers whose epochs reach back to
the first epoch it has still to fill (at most 333): one that ran for less
would read as absences where it was not looking. It asks them in random order,
a page at a time, proving its identity on each connection, and stops when
three answered and every identity it heard of was reported by three. A server
that does not answer within 15 seconds is left out for three rounds.

**Local API.** The request `servers` answers `net`, `genesis` and `epoch`
lines, then `server <identity> <address> <epochs>` per watched identity whose
newest address record offers capability 5 and states an address (never the
node's own), with `epochs` counted on to the current epoch as above, and
`snapshot <identity> <address> <epochs>` likewise for capability 6, and
`history <identity> <address> <epochs>` for capability 9 (below).
`status` adds `served bytes=<n> refused=<n> bytes-before=<n>
refused-before=<n>`: what serving gave and refused in this epoch and the one
before.

### 1.1 Keeping past windows (protocol; capability 9, version 1)

A node counts by its window and forgets each epoch as it leaves. So that a new
node, an archive that started late, or one that was off for longer than a
window can still fill what it missed from ordinary nodes, a node may keep what
it observed after it leaves the window, and serve it.

**What is kept.** Windows are aligned: window `w` is the epochs `333 w ..= 333 w
+ 332`. As each epoch leaves the node's window, the node writes its marks into
the file of the epoch's window: whether its watch ran then, and for each
identity it watched then or counted present then, whether it counted it
present. A row holds the identity, `first_seen` and `since` (u32 each), the
rule number of its newest address record when the row was made (u16) and the
window's 333 bits; the file is the window number (u64), the `ran` bits and the
rows sorted by identity: 56 bytes and 90 bytes per identity (a choice of this
program; only the answers below are protocol). The node keeps at most `history`
windows (choice; default 0 in the nano, 333 in 333 Standard, so about 70 years
of the main network and at most about 90 MB at K = 3,000) and drops the oldest
past that. The files are on disk only: one is read while an epoch leaves or a
History is answered. They hold no network address.

**Offer.** Capability 9 (FROZEN) in `offers`, `(9, n)` with `n` the epochs
from the first epoch of the oldest window the node keeps (or, while none has
left its window yet, of the window it first ran in) to the record's epoch. An
asker adds the epochs since the record's own, without the 333 bound, as for 6.
When the node drops its oldest window `n` is an epoch-count too high until the
next record; the asker learns it from refusal 7.

**Request.** History (kind 30, FROZEN): `window` (u64), `after` (an identity or
none), `most` (u16), `documents` (bool), the identities the node kept in that
window, in ascending byte order, strictly after `after`.

**Answer.** Observed (kind 21) as for Recent, with `closed = 333 window + 332`,
so the runs cover exactly the window; `ran` and each `present` from the file;
`value` none (a chain value of today proves the past ones, and Recent carries
it); `document` only when asked and the node still holds it. Refusal 7
(FROZEN): the node keeps no such window (it ran in none of it, dropped it, or
the window has not left its attendance window yet). Pages and shares as for
Recent: History and Recent draw on the same shares.

**Asking** (default). An archive whose first epoch to fill lies before the
oldest epoch a Recent answer covers (`current - 334`) asks, window by window
from the oldest it lacks, nodes that offer 9 and reach back into that window,
in random order, until three answered for it. A new archive starts as far back
as three such nodes reach (as far as all of them reach when fewer offer). When
some node keeps a window but none gave it this round (its share was used, or it
did not answer), the archive seals only up to the window before and asks again
next round; a window nobody keeps is sealed as it is, its epochs with nobody
present.

**Local API.** `servers` lists `history <identity> <address> <epochs>` per
watched identity whose newest address record offers 9 and states an address.
The setting `history N` (and `333-nano --history N` with a new identity) sets
how many windows the node keeps.

Vectors: `serve_history` (the request and an answer of a kept window) and an
`archive_offer` with capability 9.

## 2. The archive module (default)

`333-mod-archive` runs beside a node as its own process, so the node's memory
stays what it is; the standard client carries it switched off.

    333-mod-archive --half|--full --node-home DIR [--dir DIR] [--keep 2y|400d]
                    [--every EPOCHS] [--from DIR|bucket|network|URL] [--trust IDENTITY]
                    [--bucket ENDPOINT NAME REGION] [--upload]

It reads the node's `status` and `servers`, asks servers (section 1) every
111 epochs (a third of a window, so each epoch is asked about about three
times), dials as the node does (directly or through its Tor transport), and
signs as the node's first identity. `--keep` drops closed windows older than the
period from its own disk. Bucket keys come from `S3_ACCESS_KEY_ID` and
`S3_SECRET_ACCESS_KEY` or the file `s3-key` in its directory.

- **Half** (D-115): per identity per window, the epochs present as runs when on
  and off changed at most 8 times, else only the count; the first-seen epoch;
  rule changes; per epoch the archiving node's estimate and leaf count; the
  identity as its first 16 bytes, stored once; every equivocation proof; the
  record chain with its signatures and samples.
- **Full** (D-118): every bit (present and watched), every identity document,
  the newest checked chain value of each identity, the proofs and the record
  chain; and a signed snapshot after each round.

What several nodes observed of one identity is kept as views: nodes that agree
on every epoch both watched share a view; one that differs gets its own.
Differences are written down, never resolved. A chain value is kept only when it
hashes down to the identity's anchor, or to the value already held.

## 3. The record chain (protocol)

Identities are numbered in the order the archive first took them. For each
epoch `e`, oldest first:

Chain version 2 (`chain` = 2 in `chain.zst`): every hash below is
`both(d, parts)` of spec/stable.md 12.1, 16 bytes of SHA3-256 and 16 of
BLAKE2s-256, so whoever breaks one family matches half of a column or head and
not the whole (spec/stable.md 12.8).

- `column_e = both("333.v2.archive.column", e as 8 bytes BE, ids as 4 bytes BE,
  bitmap)`: `ids` the identities numbered when `e` is sealed; bit `i` (byte
  `i / 8`, bit `i % 8` from the least significant) set when any view counts
  identity `i` present in `e`.
- `h_e = both("333.v2.archive.head", h_(e-1), e as 8 bytes BE, column_e, estimate
  as 8 bytes BE)`; before the first head, 32 zero bytes; `estimate` is the
  archiving node's estimate for `e`, `2^64 - 1` when it did not run.
- Every head with `e` a multiple of 4 (from the archive's start) is signed by
  the archive that sealed it, with the key and scheme its identity signs with
  at that time, under `bound("333.v2.archive.sig.head",
  genesis)` over `e as 8 bytes BE || h_e`. An archive taken from a snapshot
  keeps the heads and signatures it took and signs the heads it seals with its
  own identity; `signers` in `chain.zst` holds each signer's document once, and
  each signature names its signer by number. A reader checks each signature
  with the scheme and key the signer's identity signs with now, as the
  reader's node followed its recoveries and crossings (local API `key`,
  spec/stable.md 10): a signature by a key the identity has left counts for
  nothing, so an archive signs its newest head again after its identity moved.
- One sample proof per epoch: identity `present[p mod n]` of the `n` counted
  present, `p` the first 8 bytes of `h_(e-1)` read BE (the next one when its
  value cannot reach `e`), with its chain value of `e`, hashed down from the
  newest value held. The head before picks it, so the archive cannot choose it.

An epoch is sealed once every server of a round reported it closed; its bits
are final from then on. Vectors: `archive_column`, `archive_head`.

An archive written before 0.12 (no `chain` field, heads in SHA-256) is sealed
again when it is opened: its identities are named again by their prefix, every
column whose bits a window file still holds and every head are recomputed in
`both`, the signatures of the old heads are dropped, and the newest head is
signed.

## 4. Files (FROZEN)

Every file is one postcard value compressed as one zstd frame (RFC 8878),
written whole or not at all. FROZEN because an archive outlives the program
that wrote it: any later implementation must read every archive ever written. A
new layout gets a new file name.

The compression level is the writer's choice, not part of the format: every
level writes frames any zstd decoder reads, at the same speed. The program
writes level 3 for files rewritten as a window fills and level 9 for a closed
window, written once. Measured on a closed window (2026-11-30): level 3 897 KB,
level 19 895 KB, and 19 took about 90 MB to compress, too much for the smallest
machines that keep an archive.

| file | value |
|---|---|
| `identities.zst` | `(prefixes: [[u8; 16]], first_seen: [i64])`, each prefix the name's bytes 0 to 7 and 16 to 23 (eight of each half of a name of version 2), first-seen epochs as differences from the one before (the first from 0) |
| `chain.zst` | `(net u32, genesis, mode u8 (0 half, 1 full), start u64, servers [[u8; 16]], rules [(index u32, epoch u64, rule u16)], stats [(epoch u64, (estimate u64, leaves u64))], heads [(epoch u64, ids u32, column, estimate u64, head, sample option (u32, [u8; 32]))], signers [bytes], sigs [(epoch u64, by u16, scheme u8, signature bytes)], proofs [bytes], chain u8)`, `chain` 2 |
| `open-<w>.zst`, `on-<w>.zst` (full) | `(window u64, rows [(gap u32, views [(sources [u16], present runs, watched runs)])])` |
| `half-<w>.zst` (half) | `(window u64, rows [(gap u32, views [(sources [u16], on: Runs(runs) \| Count(u16))])])` |
| `documents.zst` (full) | `[bytes]`: identity documents by number, empty when not held |
| `values.zst` (full) | `(newest u64, [option (back u64, [u8; 32])])`: each identity's newest checked chain value, its epoch `newest - back` |

Window `w` is the epochs `333 w ..= 333 w + 332`, so its runs end at
`333 w + 332`. Rows go by identity number, each giving the gap after the row
before (number minus previous minus 1; the first, its number), so the rows of
identities alike are alike byte for byte and compress. `sources` are numbers in
`servers`, which holds each serving identity's first 16 bytes. No file holds a
network address of anyone. Vectors: `archive_window`.

## 5. Snapshots (protocol)

A full archive writes `manifest` after each round: the encoded `Signed` record
(`body`, `scheme`, `signature`) whose body is `(net u32, genesis, archiver: the
archiving identity's document, epoch u64: the last sealed, files [(name, bytes
u64, sha256 [u8; 32], sha3 [u8; 32], blake2s [u8; 32])])` (FROZEN, version
2; a manifest written before 0.12 is not taken), signed by the archiving
identity's key now, in its scheme, under
`bound("333.v2.archive.sig.snap", genesis)`. The files are the closed windows
`on-*`, the open ones, `identities.zst`, `documents.zst`, `values.zst` and
`chain.zst`. The digests are plain SHA-256, SHA3-256 and BLAKE2s-256 of the
file, so anyone can check a file with `sha256sum`, `sha3sum -a 256` and `b2sum
-a blake2s`, and a file is taken only when all three match: a second file needs
a second preimage in every family at once. Vectors: `archive_manifest`.

Whoever takes a snapshot, from a directory (a USB stick), a bucket or over 333:

1. checks the manifest's signature with the scheme and key the archiver's
   identity signs with now (local API `key`);
2. checks every file's length and its three digests against the manifest;
3. when an archive is trusted (`--trust`), checks that it signed the manifest
   or signed heads of the chain: a snapshot passed on from archive to archive
   still carries the first one's signatures on every head that one sealed;
4. hashes every newest chain value down to its anchor;
5. recomputes the column of every sealed epoch from the bit files, follows the
   head chain, checks every sample proof and every head signature, each with
   its signer's key;
6. only then moves the files into place, and continues filling as an archive of
   its own.

One flipped byte, a signature by anyone else or a chain the trusted archive
never signed, and nothing is taken.

**Over 333** (protocol). A full archive publishes its snapshot beside its node
(default: the node's `snapshot` directory, the files linked so writing on does
not change them, and `offer` with the epochs it covers, replaced whole), and
the node offers capability 6. An asker connects as for Recent, proves its
identity, and asks Take (kind 23, FROZEN): `name` (string), `offset` (u64);
the node answers Part (kind 24, FROZEN): `refused` (u8, as for Observed),
`total` (u64, the file's length now), `bytes` (at most 60 KiB from `offset`).
The manifest is the file `manifest`. Parts are charged to the same shares as
Recent, so a 20 GB snapshot takes about 2,400 epochs from one archive at
8 MiB an epoch, less from several: the taker keeps what it has and goes on
from there, from the same archive or another, in later epochs. A file whose
`total` or hash changed (the archive published anew) is dropped and taken
again; a published snapshot stays at least 4 epochs, and twice as long as one
asker needs to take it at its 1 MiB share (default). Vectors: `serve_take`,
`serve_part`.

## 6. Buckets (default)

Any S3-compatible bucket (R2, AWS, B2, MinIO): SigV4 presigned requests over
HTTPS. A full archive with `--upload` (the founder's) writes, at most once every
4 epochs:

- `history/on-<w>.zst`: closed windows, written once, never deleted;
- `rolling/<epoch>/<file>` for every other snapshot file, and
  `rolling/<epoch>/manifest` last, so a snapshot is whole when its manifest is
  there.

It uploads a snapshot only once an epoch is sealed, right after the round that
wrote it. Before sending anything it lists the bucket: a snapshot whose manifest
the bucket holds is not sent again, nor is an object the bucket holds with the
same length (an upload cut short goes on with what is missing), so no object is
ever rewritten and a bucket lock that refuses rewrites does not get in the way.
It then adds what the upload brings; above 20 GB it refuses and says so. Each
object is tried once and retried at most 3 times. The program has no way to
delete: the operator sets a lifecycle rule on the bucket that drops `rolling/`
objects after 14 days. Files are not encrypted: the record is public and anyone
may check it.

A taker reads the newest `rolling/<epoch>/manifest` and the files it lists,
closed windows from `history/`. With the bucket's keys it lists `rolling/`
(`--from bucket`). At the bucket's public address (`--from https://...`) it
needs no keys and cannot list, so it asks for the manifest of each epoch from
its node's epoch back, 64 epochs at most (a little more than the 14 days
`rolling/` is kept), and takes the newest it finds. Either way every file is
checked as in section 5 before anything is kept.
