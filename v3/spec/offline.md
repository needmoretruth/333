# 333 v3: files that go by hand

A 333 name can live on a computer that never meets a network. There it signs, and
files somebody carries take what it signed to a computer that has the internet. The
same files let a person sign any document as their name, and let anybody check it.

This file specifies those files: a signature on any file (section 3), a file of
prayers made ahead (section 4), and a request with its answer (sections 5 and 6);
what a node does with them (section 7); and the module `333-mod-offline` that makes
and reads them (section 8). `spec/vectors/offline.txt` holds the test vectors.

Each rule is **protocol** (another implementation must do the same), **default**
(what this program does) or **choice** (what the user sets), as in `entry.md`. Nothing
here is seen by the network: a node that takes a prayer or a record out of a file
hands it to others exactly as `stable.md` has it, and they check it as always.

Words used here: the **offline computer** has the backup and the keys and never
connects. The **online computer** runs a node.

## 1. What is assumed

- The online computer may be broken into. It never holds a key of the name or the
  backup, and nothing it says is taken as true by the offline computer.
- Whoever carries the files may read them. Prayers in a file can be said by anybody
  who has a copy, in their rounds and until the last of them; nothing else can be
  done with one (section 4).
- The offline computer's clock may be wrong, since nothing corrects it. A person is
  shown the date and asked (default).

## 2. The home without a network (default)

A home that holds the file `offline` (empty) never runs a node: the runtime refuses to
open its network, whichever way the node is started, and no program beside it reaches
outside either (`way::out`: downloads, newer versions, plugins). Its name, keys, presence chain
and journal are those of any home, so `rotate`, `move` and `retire` work there as they
do anywhere. `333-nano --offline enter` makes one with a new name.

## 3. A signature on any file (protocol)

The file begins with the six bytes `333SIG` and one byte, the version: 1. FROZEN: a
signature is kept beside its document for years and read by programs updated apart.
Then, in postcard, as every frame of 333 (`crates/wire`: varints for `u16` to `u64`,
a length before bytes, text and lists, fixed arrays bare):

| field | type | |
|---|---|---|
| `genesis` | 32 bytes | the network the name is of |
| `document` | bytes | the name's identity document (`stable.md` section 4) |
| `recovery` | bytes | the newest recovery of its key (`stable.md` section 12.3), or empty while it has the key of its document |
| `signed` | Signed | body, scheme (u8), signature |

The body is the claim:

| field | type | |
|---|---|---|
| `name` | 32 bytes | the name that signs |
| `size` | u64 | bytes of the document |
| `sha256` | 32 bytes | SHA-256 of them |
| `sha3` | 32 bytes | SHA3-256 of them |
| `called` | text | what the document was called: for people, never a path |
| `made` | u64 | Unix seconds by the signer's clock |

It is signed under `bound("333.v2.signed.file", genesis)` with the key the name has. No
record of the network is signed under that domain, so a signature on a file is never
a record, and no record passes for one. Two hashes of different families: another
document that passes for the one signed has to break both.

A reader takes the key of `document`, or, with a recovery, the key it moves the name to
once every recovery bridge the document commits to and that key itself signed it. It
then checks that `document` hashes to `name`, the scheme, and the signature. All of it
works with no network and no name of the reader's own. What it proves: whoever held
that key signed this document. What only a running node adds: whether the name still
has that key, goes by another name, was ended, and prays (default: shown when a node
runs). `made` is the signer's word and proves nothing.

A signature is about 30 kB, and 60 to 150 kB once the key was changed. Longer than
1 MB none is read.

## 4. A file of prayers (protocol)

The kit of `stable.md` section 13.2, unchanged, in a zip whose files are stored:

| file | |
|---|---|
| `kit.json`, `kit.bin` | the kit of the name |
| `2/kit.json`, `2/kit.bin`, `3/`... | those of its other nodes (`stable.md` section 4.2), at most 64 in all |
| `records.bin` | the recoveries and crossings that made the name what it is, oldest first, each in an Items frame; absent when there are none |
| `answer.json` | in an answer only (section 6) |

So the same file does for a node and for a Worker. `contacts` is empty: a node knows
its own. A kit begins with the round it is made in and holds as many as are asked for
(choice; a year unless said, 10 years at most). It takes about 0.8 MB a year of 333's
rounds: 40 bytes of table and frames beside each chain value, and one address record
of 30 kB every 90 rounds. Its address records state no address.

What a copy can do: say those prayers, in their rounds. A chain value does not lead to
the next, so none is said early, and it signs nothing. **When the name's key changes or
the name moves, every kit made before is refused** by each node that knows of the
change, because its values reach no anchor of the new chain. When the name ends, no
kit of it counts.

## 5. A request (protocol)

What only the backup can sign is asked for with a file. It begins with the six bytes
`333ASK` and one byte, the version: 1. FROZEN: two computers updated apart read each
other's. Then, in the same encoding:

| field | type | |
|---|---|---|
| `id` | 16 bytes | random: which request an answer is to |
| `wish` | u8, u8 | what is wished, and a number |
| `made` | u64 | Unix seconds by the online computer's clock |
| `net`, `genesis` | u32, 32 bytes | the network |
| `documents` | list of (bytes, u8) | the name's document, then those of its other nodes, each with the generation its key is at |
| `records` | list of (u16, bytes) | the recoveries and crossings that led there |

| wish | |
|---|---|
| (1, 0) | sign for this name on the offline computer from now on, with a new key |
| (2, 0) | more prayers |
| (3, 0) | a new key |
| (4, n) | another name, with at least n threes (0: any) |
| (5, 0) | the end of the name |

A program that does not know a wish says that a newer 333 made the file. A request is
not signed, as nothing in it is believed.

## 6. What the offline computer makes of it

It takes the wish from a request and nothing else on trust (protocol, for whoever
signs):

1. `net` and `genesis` are those of its own home; a request of another network is
   refused. A bridge leaf is spent once: the claim it signs is the same for one
   backup, generation, suite and network, so another network must never get one.
2. The name is the one it signs for, or one it had before. Another is refused.
3. `records` are checked as a node checks them. **When they prove a key's change or a move
   it did not sign, somebody else has the backup**: it says so and signs nothing.
4. A generation higher than its own that the records do not prove is refused as false.
5. A request that knows less than it (an older generation, a name before a move) is
   not signed anew: the online computer has not taken the last answer, which is
   written again.
6. A request answered before gets the same answer again: before it signs, it notes the
   request's number and how the name stood.

It shows a person what is wished, the name, and today's date by its clock, and asks. A
request made more than a day before or after that date is pointed out (default).

The answer is a file of prayers (section 4) of the name as it is now, with every record
that led there, and `answer.json`: `format` (1, FROZEN), `ask` (the request's number in
hex), `wish` (`bring`, `prayers`, `key`, `move`, `end`) and `was` (the names it leaves
behind). So the prayers go on with the round after a move or a new key. After an end it
holds no kit.

**A name that was used online** (wish 1). Its keys were on a computer that had the
internet, so carrying the backup over is not enough: a copy may have been taken before.
The offline computer is given the backup by hand, makes a new key of the next
generation, proven by the records and not by the request's word, and answers. The old
key stops counting as nodes hear of it. The answer holds the new record, which only the
backup can make: the proof that the backup was read right there. Only then does the
online computer offer to forget its own copy (default). What this cannot heal: whoever
copied the backup itself while it was online still has it. A new name with a new
backup, made offline, has no such past.

An online computer that hides a change of the key it knows of makes the offline one
sign a generation the network has already passed. Its prayers are then refused, which
both sides show; nothing false is signed.

## 7. What a node does with it

A node takes the records of an answer as it takes any (`stable.md` section 12), and
from then on, each round, the prayer of that round (local API `pray`, `stable.md`
section 10): the newest address record not after the round, once, and the chain value.
It checks both as if a stranger had brought them, pushes them with its own, and keeps
the name watched while it prays for it. For two rounds after a kit came it also passes
on the records that led to the name's key, which others may not have heard.

It refuses, with the word it gives: a kit of a key the name no longer has (`key`), of a
name that moved (`moved`) or ended (`retired`), and one that is no prayer of this
network (`bad`). The online computer's program refuses a kit made before the one it
has, the same file again, and one whose first round is still to come: the clock it was
made with is ahead (default).

The tag of section 11 of `stable.md` is keyed with the next round's value, which the kit
holds: so affiliation and message need no request, and the node says its own for the
names it prays for. What a kit cannot do: state where a node is reached, take letters
for the name, or sign.

## 8. The module (default)

`333-mod-offline` is beside each 333 Standard and off until a file is put in.
`333-nano offline` runs it as a command:

| command | |
|---|---|
| `sign FILE [OUT]` | a signature, beside the file |
| `check SIGNATURE [FILE]` | who signed, and whether the file is the same |
| `look FILE [FILE]` | what a file is and what it would do, changing nothing |
| `open FILE [OUT]` | that, once agreed to |
| `prayers [DAYS] [OUT]` | on the offline computer |
| `ask WISH [--of NAME] [--threes N] [OUT]` | on the online one |
| `list`, `drop NAME` | the names prayed for from a file |

`OUT` may be a folder: the file gets a name of its own there. Without it an answer goes
beside its request, a signature beside its file.

Files are known by their first bytes, not their names. The endings are `.333sig`,
`.333pray` and `.333ask`.

With `--lines` it answers a window, one `key value` a line, and `trouble WORD ABOUT` when
something is wrong; `step DONE ALL` counts the signatures made, each of which takes a
second or so. Beside a node it reports `kit NAME STATE UNTIL MADE` for each kit, with
STATE `praying`, `waiting`, `over`, `ahead`, `key`, `moved`, `ended` or `bad`. Thirty days before a
kit ends, seven days before and when it has, 333 Standard shows a notice of the system.
