# 333 v2: the stable layers

This file specifies the parts of 333 v2 that the attendance mechanism does not
touch: hashing, signatures, identities, presence trees, framing, capabilities,
storage and the local API. Who counts whom (attendance, verdicts, admission) is
being redesigned (decision D-98) and is not specified here.

Every value marked FROZEN can only change by a new version number in the place
that carries it (scheme number, document version, kind number, capability
number, API version). `spec/vectors/v1.txt` holds test vectors for this file;
`n333-conform check spec/vectors/v1.txt` checks an implementation against them.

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

Signing is rare and verification is common. On hardware without fast SHA-512,
an implementation should route SHA-2 compression to an accelerator; see
`forks/sha2`.

## 3. Presence trees

An identity proves that it was alive in an epoch by revealing that epoch's leaf
and its path to a root it committed to earlier. Leaves are secret until revealed.

- Batch seed: `H("333.v2.batch", seed, batch as 4 bytes BE)`. FROZEN.
- Leaf `i` of a batch: `H("333.v2.leaf", batch seed, i as 4 bytes BE)`. FROZEN.
- Inner node: `H("333.v2.node", level as 1 byte, index as 4 bytes BE, left, right)`,
  levels counted from 1 above the leaves. FROZEN.
- Height: 4 to 24 (FROZEN bounds), written in the identity document; 20 by
  default (2^20 epochs a batch).
- Proof: index (4 bytes BE) || leaf (32) || `height` siblings bottom-up. 676
  bytes at height 20. FROZEN.

The root of batch 0 is in the identity document. The root of batch `b + 1` is
published in a Batch record (kind 105) signed by the identity while batch `b`
still has leaves, so an identity has no lifetime.

## 4. Identities

The identity document (146 bytes, FROZEN layout):

| field | bytes |
|---|---|
| version (1) | 1 |
| created epoch, BE | 8 |
| batch height | 1 |
| public key of generation 0 | 64 |
| root of presence batch 0 | 32 |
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
skips frames of a kind it does not know. Kind numbers are listed in
`crates/wire/src/kind.rs`; numbers 100 and above are signed records, stored and
forwarded as the exact bytes received so they verify wherever they travel.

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

## 7. Storage (n333-store-fs)

Records live in append-only logs, one per kind (and per epoch where records are
kept per epoch). Each entry is a 4-byte BE length and the record bytes. The node
keeps only offsets in memory (8 bytes a record). A torn last entry from a crash
is cut off when the log is opened. Single values, such as the upper levels of a
presence tree, are files written by rename.

## 8. The local API, version 1

A running node listens on the Unix socket `control.sock` in its home directory,
which only its owner can open. A client connects, writes one request line, and
reads until the node closes the connection. The answer starts with the line
`api 1`; then lines of `key value`.

| request | answer lines |
|---|---|
| `status` | `now`, `epoch`, `net` (epoch length in seconds), `genesis`, `active`, `joining` (0 or 1), optional `refused`, and one `member <identity> key=value ...` line per member |
| `invite` | `invite <pin>@<ip:port>`, or `invite -` when nobody can dial this node |
| `stop` | `stopping`; the node then exits |

Any other request is answered `error unknown request`. Keys a client does not
know are to be ignored; new keys may appear within version 1. The member line's
keys (`enrolled`, `present`, `absent` and the rest) depend on the attendance
design and will change with it.
