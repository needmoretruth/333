# 333 v3: messages

A person who knows a 333 name can write to it. Only the computer that runs that name
opens the letter. The letter arrives though the other computer was off when it was
sent, and though the sender's is off when the other comes on: the nodes that turned
messages on carry each other's locked letters. A person can also write a post, which
everybody may read.

This file specifies the module `333-mod-mail` (`message` is already the word for a
tag, `stable.md` section 11), the small part of the node it rests on (section 2),
what is carried (sections 3 to 6), how nodes that carry talk (section 7), what each
keeps and drops (section 8), what each reader sees (section 9), and the local API
(section 10). Section 11 says what others can learn. `spec/vectors/messages.txt`
holds the test vectors.

Each rule is **protocol** (another implementation must do the same), **default**
(what this program does) or **choice** (what the user sets), as in `entry.md`.
Nothing here touches the count, the prayers or any record of `stable.md`: a node
without the module is the node it was.

## 1. Why a module, and why everybody carries

- **A module, off by default.** 333 counts nodes; it does not need letters to do so.
  A node without the module opens no port, keeps no letter and reads no new frame.
  The keys, the letters and the parsing of what strangers send stay in another
  process.
- **No server and no meeting in time.** In a network of four nobody is online for
  sure. Every node with the module on carries every letter while the network is
  small, so one of them being on is enough.
- **No address on the envelope.** A node that carries cannot see whose letter it
  holds. Each node tries its own keys on every letter it carries.

## 2. What the node does (protocol)

**Offer.** A node beside which the module runs and is ready lists capability 11
(FROZEN), `(11, 0)`, in the address record of its first identity, like capability 5
(`archive.md` section 1), never in Hello. Nodes that do not know the number ignore
it.

**A carried connection.** A connection whose first frame is Carry (kind 31, FROZEN)
instead of a Hello belongs to the module. The node hands its frames, one by one, to
the module's socket (below) and back, and does nothing else with it: no Hello, no
peer, no record. Every frame on it is kind 31 and at most 131,072 bytes. A node
without the module, and any older node, closes a connection that begins without a
Hello, so an older node is only a node that does not carry.

**Dialling.** The module opens no network socket of its own. It asks its node on the
local API, `carry <identity>`, followed by the address record of that identity when
another node told it (section 7.5); the node answers `carry ok` and then the connection
is the carried one, frames both ways, until either side closes it. The node dials as
it dials everybody: the address and the key of the identity's own address record,
through its door when it has one, and by the way the user chose. It is always sealed
(`stable.md` section 5.1): a node that seals nothing carries nothing. **A node that
goes through Tor carries through Tor only**, and while Tor or the VPN is not there
the answer is `carry none`, with the kill switch off too. When the node closes its
connections because its way changed, the carried ones close with them.

A carried connection does not say who dialled: it has no Hello, never resumes an
earlier connection (section 5.2 there would link the two), and through Tor has a
circuit of its own.

**Limits (default).** At most 16 carried connections taken and 8 dialled at once, at
most 4 taken from one address (an IPv6 /64). A connection silent for 60 seconds
ends.

**The module's sockets (default).** In the node's home, private like it:
`modules/mail/control.sock` for the local API of section 10 and
`modules/mail/in/control.sock` for carried connections the node took (a first line
`from N`, `N` a number for the address it came from, 0 behind an onion service, then
the frames); on Windows the named pipes of those folders (`stable.md` section 10).

## 3. The four things carried (protocol)

All start with `version` (u8), 1; Card, Keys and Post are postcard, a Letter is the
fixed layout of section 3.3. FROZEN for version 1. An item of an unknown version, or
one that is not the one encoding of what it says, is not carried.

| item | what | size |
|---|---|---|
| Card | a name says which keys its messages use | about 33 KB, once |
| Keys | this day's key for locking letters to it | 6.3 KB a day |
| Letter | one locked letter | 2, 4, 8, 16, 32 or 64 KiB |
| Post | one open letter to everybody | up to 8 KiB of text |

`day` is unix time divided by 86,400 (u32).

**The id** of an item is the first 16 bytes of `H("333.v2.msg.id", bytes)`, with the
`nonce` of a Letter or a Post left out of `bytes`, so nobody makes a second item of
one by changing its nonce.

**Work.** The `nonce` (u64) of a Letter or a Post earns it work: the number of
leading zero bits of Argon2id (version 0x13, 1,024 KiB, 1 pass, 1 lane, 16 bytes
out) of the nonce as 8 bytes BE with the id as salt. One try takes about a
millisecond and a mebibyte, so a graphics card is worth some hundreds of computers
here and not tens of thousands as with a bare hash; a checker pays one try. No work
is required to be carried. It is what is kept first when room runs out (section 8),
and what a reader may ask of strangers (section 9).

### 3.1 Card

`version`, `document` (the identity document, bytes), `made` (u64, unix seconds),
`ed` (an Ed25519 public key), `ml` (an ML-DSA-87 public key), `seal` (an X25519
public key), `scheme` (u8), `signature`. The identity's key signs all but the last
two under domain `333.v2.msg.card`.

The name is the hash of the document, so a card cannot name another's name. It is
taken when the signature holds under the key the node says the identity signs with
now (`key <identity>`, which follows recoveries and crossings), or, for a name the
node does not watch, under the document's own key. A card whose name retired, or
whose key the name moved away from, is dropped, so a key that leaked makes no card
once its owner turned it off. Of two cards of one name the later `made` wins; one
more than a day ahead is refused.

**Card signature.** Whatever the card signs, it signs with both `ed` and `ml`
(ML-DSA-87 with the domain as its context, deterministic), the Ed25519 signature of
64 bytes first, and both must hold. The Ed25519 one is over the domain followed by
the message.

Why a card at all: the identity's signature is 29,792 bytes and takes up to a second
to make. Signed once, it hands the daily work to smaller keys. Why two: a key for
locking letters is only as good as the signature that says whose it is, so that
signature must hold when elliptic curves fall; and the lattice library is young, so
one of the old kind stands beside it.

### 3.2 Keys

`version`, `card` (the id of the card), `name`, `day`, `dh` (an X25519 public key),
`kem` (an ML-KEM-1024 encapsulation key), `work` (u8: section 9), `signature` (the
card signature under `333.v2.msg.keys`). The newest `day` of the newest card wins;
one more than a day ahead is refused.

### 3.3 Letter

| field | bytes |
|---|---|
| `version` | 1 |
| `day`, the day it was sent, BE | 4 |
| `bits` | 1 |
| `place`, BE | 4 |
| `kem`, an ML-KEM-1024 ciphertext | 1,568 |
| `noise` (section 4) | the rest |
| `nonce`, BE | 8 |

Its whole length is one of the six sizes, exactly. `place` holds the first `bits`
bits of `H("333.v2.msg.place", name)`, the rest zero, and `bits` is 0 while every
node carries everything (section 7.4).

### 3.4 Post

`version`, `name`, `card`, `at` (u64, unix seconds), `kind`, `text`, `signature`
(the card signature under `333.v2.msg.post` over what is before it), `nonce` (8
bytes BE, the last of the post). Its `day` is that of `at`. `kind` is as in section
4, `text` at most 8,192 bytes.

## 4. Locking a letter (protocol)

To the newest Keys of the reader:

1. encapsulate to `kem`: a ciphertext and 32 shared bytes;
2. one Noise message, `Noise_Xpsk0_25519_ChaChaPoly_SHA256`: the reader's static key
   is `dh`, the sender's is its card's `seal`, the pre-shared key is the ML-KEM
   secret, the prologue is `333.v2.msg.letter` followed by the letter's bytes before
   `noise`.

Whoever would open it must break both X25519 and ML-KEM-1024. The sender is
authenticated by its `seal` key, inside, where nobody who carries it sees it, and
the reader cannot prove to others who wrote it (it could have made the same bytes
itself). That one proof is of the old kind only: whoever breaks X25519 on the day
could write under another's name to one reader, and would still read nothing. A
letter cannot be changed, given another day or another place, or be opened as
something else.

Inside, postcard: `from`, `to` (names), `letter` (16 random bytes), `at` (u64),
`kind` (at most 32 of `a-z 0-9 . -`), `part` and `parts` (u16), `text` (bytes), then
zeros to fill the size. What is longer than one letter holds goes as `parts` letters
of one `letter` value, `part` from 0, at most 256 (about 15 MB); the reader sees it
when all are there. `text` is for people when `kind` is `text`; a plugin's own kinds
start with its name and a point. The reader takes it when `to` is its name and the
sender's `seal` is the one in the card of `from`; when it lacks that card it asks
for it first (section 7.3) and says meanwhile that the sender is unchecked. The same
`letter` from one sender is shown once, however often and by whomever it is sent
again.

**Later theft.** A reader makes new Keys each day, and destroys a day's secret 30
days after the next Keys went out, when no letter locked to it is carried any more.
Whoever takes the computer after that cannot open the locked letters they recorded.
They do read what the owner kept unlocked in the box, so deleting a letter deletes
it. A reader that was off uses the key it last published, so a letter to a computer
that is off for months is opened when it returns.

**Arrival.** The reader answers a letter with one of kind `receipt`: the `letter`
values that arrived, 2 KiB like the shortest letter, after a random wait of up to 30
seconds. The sender then sees `arrived`. A reader may turn receipts off (choice),
and never sends one to a name it blocked.

## 5. One person on several computers, and a name that moved (default)

- **Several names in one home**: the module writes and reads for the first.
- **Several nodes of one identity** (`stable.md` section 4.2) are several names with
  one signing key. A letter to one of them goes to each of them that has a card, as
  separate letters.
- **A name that goes by a new one** (12.4 and 12.9, `moved <identity>` of the node): a
  letter to the old name goes to the new one. The reader's module signs a new card
  for the new name, and keeps the old one's secrets as long as letters locked to
  them are carried. The module asks the node about each name it has letters with or
  a decision on, keeps the answer (`moved OLD NEW` in its settings, since a node
  lets go of an old name in time) and takes what its user decided over to the new
  name: accepted, blocked, and what they call it. A name that was blocked stays so
  under the new one, whatever was said of the new one before.
- **A restore, a rotation or a lost folder**: the new home signs a new card. A
  sender whose letter has not arrived and sees a new card locks it again to it by
  itself.

## 6. Sending (default)

A letter goes through three states the sender sees: `waiting` (no Keys of the reader
seen yet), `carried N` (N other nodes said they hold it), `arrived`.

The sender does not say that it is the source. It hands the letter (`Hand`), on new
connections, to nodes drawn at random among those that carry, two at once until two
hold it, so that one that is off holds nothing up, then to one more every ten seconds
until three do. While fewer do, it goes on looking for half an hour: the one that says
it holds it may lie. Nodes it only heard of come after those it knows by itself, and
all that one node told it of count as one holder (section 7.5).
Whoever is handed a letter keeps it, answers `Took`, and at even odds tells the
others at once or hands it on the same way to one more; it tells the others within
two minutes at the latest, whatever becomes of the other. So the first node does not
know whether the one that handed it wrote it. The sender offers the letter with all
else it carries once another node offered it back, or after five minutes. A node
with nobody to dial offers it at once: those who dial it take it from its list.

Its own card, keys and posts go out the same way. To one node it hands one thing at
a time, so that with the connection it keeps it never uses up what that node allows
one address, and what others handed to it waits for turns of its own.

`carried 1` is there within seconds, and from then on the sender's computer may go
off. A letter nobody opened is dropped by the nodes that carry it after 30 days; the
sender's node, when it is on, locks and hands it again for 180 days, and then says
`gave up`. So a letter is lost only when the reader stays off for 30 days and the
sender does not come on after them.

By default all a node sends carries 11 bits of work, letters and answers alike, so
that work tells them apart no more than size does: a second or two of one core on a
desktop computer, some ten on a slow one, and nobody waits for it. Each part of a
message of more than four parts carries 8. When nodes say they are full (`floor`,
section 7) the sender's node works 2 bits harder than the middle of what those it is
connected with ask, at most 16 bits: one node that lies sets nobody to work.

## 7. How nodes that carry talk (protocol)

Every Carry frame body is one postcard value: a version byte (1), then the enum
`Say` (FROZEN order):

| n | message | what |
|---|---|---|
| 0 | `Open { store: [u8;16], bits: u8, place: u32, floor: u8 }` | the first from each side: the name of its list, the part it carries, the least work it keeps now |
| 1 | `After { store, seq: u64 }` | tell me your list from here |
| 2 | `News { seq: u64, items: Vec<(id, class u8, size u32, work u8)> }` | what I hold, at most 1,000 at a time |
| 3 | `Want { ids }` | send me these, at most 64 |
| 4 | `Item { class: u8, bytes }` | one |
| 5 | `Hand { class: u8, bytes }` | carry this (section 6) |
| 6 | `Took { id, kept: bool }` | the answer to Hand; and, with `kept` false, to a Want of what is not here any more |
| 7 | `Ask { name }` | the Card and Keys of a name, and the answer is Items, then `News` with none |
| 8 | `Ping` | nothing |
| 9 | `Near { names }` | nodes that carry, which I reached myself; at most 16 on one connection (section 7.5) |
| 10 | `Where { name }` | where is this one of those you told me? |
| 11 | `Here { name, record }` | the answer: its newest address record (`stable.md` section 7), its bytes as its node signed them, or none when not held |

A frame that does not decode ends the connection. So does an item nobody asked for,
one of another size or less work than the list said, and one that does not hold.

**7.1 Lists.** Each node numbers what it takes in the order it came. `After` asks
for the list from a number on, and is answered with one `News` as soon as there is
something: at once, or when it comes. The asker takes what it wants of those items,
and then asks for what follows with the next `After`; so nobody is sent a list
faster than it reads it. A node remembers how far it read each list by the list's
name, and a node that starts again has a list of a new name. The name a node gives
its list when it dials is a new one per node dialled and per day. A node lists to
another only what stands in the other's part (section 7.4).

**7.2 Who to dial (default).** `servers` lists the nodes whose records offer
capability 11, among those this node already watches: no new table. A record says so
an epoch late, so a node that answered with an `Open` once is taken for one that
carries whatever its record says, and is remembered in the file `peers`, 64 at most,
until it was not reached for a week. After these come, for one connection, the nodes
it was told of (section 7.5), and then any node that states an address. One that
does not carry closes the connection and is left alone for 15 seconds, and twice as
long each time, up to an epoch, by which its record says what it does; such nodes
are tried one every few seconds where more than 64 are known. One that carries and
closes at once has no room now or is starting, and is asked again a minute later.
One that is not reached is left alone for 30 seconds, and later for a third of the
time since it first did not answer, so that one that was off for a while is found
again within a third of that while: up to a quarter of an hour, or to four hours
when this node was only told of it and never reached it. While it is connected with
nobody it is likely the one that is off the network, and waits a minute at most. A
node that knows fewer than 8 that carry tries all of these again when another dials
it and carries: that one may be among them, and only one it reaches is told to
others. It does so after a second at the soonest, and after twice as long each time
it reached nobody new by it, up to five minutes. The module holds 3 connections, one
to the node it has known longest and two to nodes drawn at random, which it draws
anew about every hour, and after 10 to 30 minutes when it was only told of them.
Everything goes both ways over a connection, so a node nobody can dial carries too.

**7.3 Asking for a name.** A node that is sent keys or a post under a card it lacks
asks the sender for it (`Ask`), and looks at them again when it has come.

**7.4 When the network grows.** This version carries everything (`bits` 0) and lists
to those that carry a part; that is what the rest needs of it, so carrying a part is
a choice a later version makes alone. A node carries the letters, cards and keys
whose `place` agrees with the first `bits` of its own name's. It raises its `bits`
by one when a month of what arrives would not fit its disk, and only while it knows
at least 16 nodes that carry in its part; it lowers it when a quarter would do. In a
network of four `bits` is 0 whatever anybody sends. A sender hands a letter to nodes
of the reader's part, which it finds by hashing the names it knows: a node watches
up to 3,000 (`sample.md`), so with 30,000 nodes of which one in ten carries, it
knows about 300 that carry, some 18 in each of 16 parts. It writes no more bits of
the place on the letter than the node it hands it to uses.

**7.5 Hearing of others (protocol; the numbers are defaults).** A node has the
address records of those that came after it only an epoch later, more than five hours,
and until then nodes that have just come know their inviter and little else. So the
nodes that carry tell each other of more while they are connected. The node that *was
dialled* says `Near` with the names of nodes it dialled and reached itself within a
day, as soon as the other asked for its list, and again as it reaches more. The one
that dialled asks `Where` each is that its own node has no record of, and gets `Here`
with the record. Its node checks the record as it checks any (`record <identity>
<hex>`, `stable.md` sections 7 and 10): the signature of that name, and an address it
gets through to. The module writes it to `records/`, so that it is there after a restart,
and the node dials by it, the way it dials everybody: through Tor when it goes through
Tor. The node watches nobody for it, and passes on and counts nothing of it.

What this does not give to a node that lies:

- **Whom to dial is chosen by who dials.** A connection somebody else opened brings no
  names: a `Near` from the side that dialled ends it, as do more than 16 names, a
  `Where` of a name that was not told on that connection or was asked before, and a
  `Here` that was not asked for.
- **Few names of each.** A node takes 4 names a day from one node and holds 32 in all;
  a full list drops one that was never reached. A name whose record does not hold is
  dropped, and one that does not answer is tried ever more rarely, up to every four
  hours. So a node that tells of a thousand costs those that dialled it 4 records of
  30 KB a day, and for each some 30 dials in its first day and 6 in each of the six
  after that, by which it is forgotten.
- **Never all the places.** A name that was told takes one of the 3 connections, and a
  second only when no node this one knows by itself is there, told by another node. It
  is never the one known longest. For what is handed over, the names one node told are
  one holder however many hold it, so the sender goes on looking. Once a name is in
  this node's own records it is one like any other.

One that dials says no names itself: the same names on two connections would show that
one node opened both.

## 8. What is kept and dropped

**Room (choice).** The user sets the disk (`room`, 256 MB by default). Half of it is
for letters, a quarter for posts, a quarter for cards and keys. The user's own box
is not in it.

**Life (protocol).** A Letter or a Post is refused and dropped when its `day` is
more than 30 days ago or more than one ahead. Keys and their Card are dropped 180
days after their `day`.

**When it is full (default).** What is dropped first:

1. of letters, the least work for its size: work minus log2 of the size in 2 KiB,
   then drawn at random, so a flood of equal letters does not push out the others
   before itself;
2. of posts, those of names that are not believers while they fill more than half of
   the part, else those of believers; then the least work for the size, then at
   random;
3. of cards, those of names this node does not watch, then the oldest `day`.

The cards of names the user wrote to or accepted are never dropped, nor its own. A
new item that would be the first to go is not taken. The least work kept is the
`floor` it tells others.

**Traffic (choice).** `traffic`, 2 GB a day by default, both directions, as buckets
that fill all day and hold an eighth of it. A node that used one up waits for it to
fill: it slows and does not stop. A quarter is for what it hands over (section 6),
its user's letters and those of others alike, or it would show which are its own.
The rest is for all other connections, and one address or one node gets at most a
quarter of that. So a node that floods another stops neither the letters of its user
nor the others who come to it. Many addresses together can slow it to its rate. Who
hands over 16 things in a row that are not kept is cut off, and while less than half
of the first part is left nothing of others is handed on, only told later. Of a list
cards and keys are taken first, then the items with the most work.

## 9. What a reader sees (choice)

Nobody is kept from writing. Each reader chooses what to see:

- **First letters** from a name the reader never wrote to nor accepted are kept
  apart (`new`) until it is accepted. Writing back accepts. All such letters
  together take at most an eighth of `room`; the oldest go first.
- **Block** a name: its letters and posts are dropped on this computer, silently.
- **Believers only**: letters and posts from others are not shown.
- **Work**: the least work a first letter needs, 11 bits by default, which is what this
  program does for everything it sends (section 6). The Keys of each day ask one bit
  more, twice the work, for every doubling of the letters that wait to be accepted, from
  8 on: 12 bits at 8, 13 at 24, 14 at 56, 17 bits at the most, some two minutes of one
  core. So who sends many pays for them, and who writes once does not notice. An honest
  sender's node does it without being told; a letter with less than the Keys it is
  locked to asked for is dropped by the reader. A name that wrote here before asks
  nothing more: writing accepts. 0 asks nothing, however many come.

Beside each name stands `believer`, `not a believer`, or `unknown` for a name this
node does not watch, from the node's own count (`stable.md` section 8) at that
moment.

## 10. The local API, version 1

The module listens on its own socket (section 2) like the node on its own: one
request line, then the answer, which starts with `api 1` and ends when the module
closes it. Texts are one line: `\n` for a new line, `\\` for a backslash.

| request | answer |
|---|---|
| `status` | `name`, `ready` (1 once others can write to this name), `carriers` (nodes known to carry: by their records, or because they did with this one), `links`, `letters N BYTES`, `posts N BYTES`, `cards N BYTES`, `room BYTES`, `traffic BYTES`, `sent BYTES` and `taken BYTES` since the start, `bits`, `floor`, `unread`, `new`, `show`, `work`, `receipts`, `tell` |
| `send NAME TEXT` | `sent LETTER`, or `error ...`. NAME is a 333 name or what the user calls it |
| `send-file NAME PATH` | the same with a file: a letter of kind `file`, its name, a new line and its bytes |
| `post TEXT` | `posted ID` |
| `list [all\|new\|sent] [after N]` | one `letter N LETTER in\|out NAME believer\|other\|unknown STATE AT KIND TEXT` each, oldest first |
| `posts [after N]` | one `post N ID NAME believer\|other\|unknown AT KIND TEXT` each |
| `read LETTER` | `ok`: marks it read. LETTER is its number or its `N` |
| `save LETTER PATH` | `ok`: writes what it says, or the file in it, to a new file |
| `delete LETTER` | `deleted` |
| `accept NAME`, `block NAME`, `unblock NAME` | `ok` |
| `call NAME WORD` | `ok`: what the user calls a name, at most 32 letters; with no WORD, its name again. A space in it is written `_` where it stands for a NAME and more follows |
| `names` | one `name NAME accepted\|blocked\|- WORD` each, the rest of the line being the word, then one `moved OLD NEW` for each name that goes by a new one: letters with either are with one person |
| `readers` | one `reader NAME` for every name a letter can be locked to now: its keys are here |
| `set KEY VALUE` | `ok`: `show all\|believers`, `work N`, `receipts on\|off`, `tell ask\|off\|came\|name\|words` (what the notice of a new letter shows; `ask` until it is chosen, with no notice), `room MB`, `traffic MB` |
| `allow PLUGIN WHAT...`, `allowed` | `ok`; one `allow PLUGIN WHAT...` each |
| `export FILE`, `import FILE` | writes everything this node carries to one file, and takes such a file in: letters pass on a stick where no network is. The file says no more than a connection would |
| `watch` | stays open: `letter ...`, `post ...`, `state LETTER STATE` lines as they happen (`deleted` when it was), `names` when something was decided of a name or a choice changed, so `names` and `list` say otherwise now, and `missed` when the reader was too slow to be told all |

STATE of a letter that goes out: `waiting` (its reader's keys are not here: they
have letters off, or are not heard of yet), `sending` (it is being locked and handed
over), `carried:N`, `arrived`, `gave-up`; of
one that came: `new` (from a name not accepted yet), `unread`, `read`, `unchecked`
(the card that says who wrote it is not here yet). TEXT of a file is its size in
bytes and its name. Characters that would move or hide other text, or show nothing
themselves, are left out of TEXT. The module also tells its node `unread`, `new`
and `carriers`, so `status` of the node has them (`module-value mail new 2`).

`N` grows by one per line kept, so a program that was off asks `after` the last it
saw.

**Plugins.** A plugin host connects for its plugin and writes a first line `as
PLUGIN`, then the request. Such a connection may do only what the user allowed that
plugin, by `allow PLUGIN WHAT...` on a connection without `as`; WHAT is any of:

| word | the plugin may |
|---|---|
| `own` | send, list, watch and delete letters and posts of its own kinds (`PLUGIN.` and what follows) |
| `read` | read letters and posts of kind `text` |
| `send` | send letters and posts of kind `text` in the user's name |
| `names` | see and change who is accepted and blocked |

`send` and `post` take a kind as `kind=KIND` before the text. A plugin's own kinds
reach the reader's plugin of that name, and no other program but the user's. A
plugin with any of these may ask `status` too. Anything else is answered `error not
allowed`. `allow PLUGIN` with no word takes all back. A plugin that needs the module
asks once, when it is installed: one yes turns `mail` on and allows its words, as
Anon does. A plugin never gets the sockets, the keys or the folder: the host opens
the connection, and a host that runs plugins without holding them apart protects
nothing here.

```
as anon
send 333... kind=anon.note see you at nine
```

### 10.1 Commands

`333-nano mail` runs the module as a command (`modules.md` section 4), whose words
are for people:

```
333-nano mail                      new letters, and what this node carries
333-nano mail send NAME TEXT       write to a name (--file PATH: a file)
333-nano mail read [NAME]          the letters, oldest first
333-nano mail post TEXT            write to everybody
333-nano mail posts                what was written to everybody
333-nano mail call NAME WORD       use WORD for that name from now on
333-nano mail accept|block NAME
333-nano mail save N PATH          write letter N, or the file in it, to PATH
333-nano mail set KEY VALUE        what is kept, what is shown
333-nano mail export|import FILE   carry letters on a stick
```

`333-nano module set mail wait SECONDS` shortens the waits of section 6 (a minute by
default), for a network in a laboratory. What rests on time is also tried there with
nothing shortened: a network that has just begun, whose first letters pass while the
one who wrote them, and invited the reader, is off (`n333-lab mail`).

## 11. What others can learn

- **What is written:** nobody but the two. Posts are read by all.
- **That strangers write to a name in numbers:** its Keys ask for more work then
  (section 9), which says how many of their letters wait, to the nearest doubling.
- **A node that carries** sees the size, the day and when a letter reached it. It
  does not see from whom or to whom.
- **The first node a letter is handed to** sees the address of the machine that
  handed it, which wrote it or handed it on for another. Through Tor it sees
  neither.
- **Who watches a sender's whole line** (its provider) sees that a letter's worth of
  bytes went out that did not come in. Tor hides to whom, not that. Traffic to cover
  it is not made in this version.
- **With four believers** the crowd is at most three others. A carrier that sees a 2
  KiB letter soon after another may guess an answer between two of the four; someone
  who runs one of the nodes and knows when the people are at their computers may
  guess more. What is written stays closed; who writes is as hidden as four people
  allow, and grows with their number.
- **That a name uses messages** is public: it has a card. Whoever dials a node that
  carries also learns up to 16 nodes that one reached within a day, not which of them it
  is connected with now. Those nodes are no secret: their records say that they carry.
- **Whoever takes a computer** reads what is in its box and can write as it until
  its owner restores the name elsewhere.

## 12. What a hostile node can do

- **Not carry, or say it does:** a sender counts nodes that hold a letter but
  believes only the receipt, and keeps offering the letter to others until then. In
  a network where every node a sender knows lies, nothing arrives and the sender
  sees that.
- **Change or repeat:** a changed letter opens for nobody, a changed card, key or
  post has no signature, a repeated letter is shown once.
- **Fill:** it takes room and traffic only up to what each user set, and to push a
  letter out it must work more than its sender did for every letter in the room:
  past 11 bits, filling 128 MB with 2 KiB letters takes one core about two days, a
  computer of 32 cores an hour and a half, and each bit doubles it. A larger `room`
  makes it as much dearer. Senders who see the floor rise work above it.
- **Take every place:** 16 connections at a time are taken, so many machines can
  keep others from dialling in. The ones a node dials itself are not theirs to take.
- **Name its own machines:** section 7.5 says how few of them a node takes, and that
  they never come before those it knows by itself.
- **Offer an old key:** a node that hides a reader's newest Keys makes a sender use
  an older one the reader still opens.
