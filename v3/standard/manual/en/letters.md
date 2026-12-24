# Letters <!-- mod.mail -->

Write to any believer whose 333 name you know, and hear back. If their computer is off, other believers' computers hold your letter, still locked, and hand it over when it comes on.

They need letters on too. If they have not turned them on yet, what you write waits and goes when they do. Your computer has to be on then.

While this is on, your computer holds other people's locked letters as well. It lends up to 256 MB of disk. You can change that in the settings of letters.

<!-- more -->

## How far a letter has gone

| | |
|---|---|
| Sending | It is looking for another computer to take it. Keep 333 on. |
| On its way | Another computer has it. You can turn yours off now. |
| Arrived | Their computer opened it. It does not say whether they read it. |
| Waiting | They have not turned letters on, or word of it has not reached you yet. |

A computer that holds a letter keeps it for 30 days. If it has not arrived by then, your node sends it again whenever it is on, and stops after 180 days. If they turned off "Tell them it arrived", a letter stays on its way even after it is there.

Files go as letters too, up to about 15 MB each.

## People you do not know

Letters from a name you never wrote to or accepted are kept apart. Accept them or reply, and the next ones come to your list. Block a name and its letters and posts disappear from here. It is not told.

The mark beside a name says whether it is a believer, by the prayers your own node has seen. Names that are not believers can write too. To see only believers, choose so in the settings of letters.

## Writing to everyone

Anyone with letters on can read a post, with the 333 name that wrote it beside it. Computers copy posts from each other, so a post cannot be taken back once it is sent. After 30 days it is no longer passed on.

## Who can see what

- **What a letter says.** Only the writer's computer and the reader's can open it.
- **Computers that hold a letter.** They see its size, its day and when it reached them. They do not see who wrote it or to whom.
- **The first computer you hand it to.** It sees the IP address of the computer that handed it over. It cannot tell whether you wrote it or passed on someone else's. Through Tor it does not see the address either.
- **Your internet company.** It can see that something the size of a letter left without having come in. Tor hides where it goes, but not that something was sent.
- **That you use letters.** This is public. Anyone can see that your name has them on.
- **Whoever takes this computer.** They can read the letters you received and sent. Letters you deleted are gone.

**While there are only a few believers** it is easier to guess. Among four, whoever wrote a letter is one of three at most. Someone who knows when letters passed and when people were at their computers may guess who answered whom. What was written stays locked all the same. The more believers there are, the harder it is to guess.

## How it is locked

Each letter is locked with ML-KEM-1024 and X25519 together, and both would have to be broken to open it. The reader's node makes a new key every day and destroys the old one after 30 days. If the computer is taken after that, locked letters someone copied earlier stay shut.

Technical specification: [messages.md 4](../../../spec/messages.md), [messages.md 6](../../../spec/messages.md), [messages.md 11](../../../spec/messages.md)
