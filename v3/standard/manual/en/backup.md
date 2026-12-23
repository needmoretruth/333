# Your backup <!-- backup.title -->

A code that brings your name back on another computer. It starts with `333backup1`.

![When a computer breaks, typing the backup code into a new one carries the same name on.](figure:backup)

333 has no accounts and no password reset. If this computer breaks or goes missing, this code is the only way to get the same name back. The app saves it on this computer, but that copy can go down with the computer, so write it on paper or put it in a password manager too.

Anyone who has the code can use your name. Don't show it to others.

<!-- more -->

## Getting your name back

1. Install 333 Standard on the new computer and open it.
2. Press "I have an invitation or a backup".
3. Type the code under "Get your name back". Spaces and capitals don't matter.

Finding your name's records in the network can take a few minutes. If the old computer still runs the name, it stops there, because the name moves to a new key.

## If you lose it

333 keeps running without the backup. Praying and counting as a believer never use it. Three things are no longer possible:

- bringing the name back on another computer
- moving the name to a new key if the node's files leak (`333-nano rotate`)
- ending the name for good (`333-nano retire`)

While this computer works and has the backup saved, you can read it again under "Your backup".

## Where it is kept <!-- backup.where -->

Where on this computer the app keeps the backup. **Save on this computer** suits most people: if someone gets hold of the node's folder, the backup doesn't go with it.

Pick **Save in the node's folder** if you want to carry one folder around. On a computer other people use, write the code down and pick **Not on this computer**.

<!-- more -->

| Choice | Where the backup is |
|---|---|
| Save on this computer | `333-backups` in your home folder, one file for each name |
| Save in the node's folder | the file `backup` in that folder |
| Not on this computer | wherever you wrote it down |

The file is readable by your user account only, and the code inside is not encrypted. A person or program that gets into your account can read it.

## How it is made

It is 32 random bytes from the operating system, written as 68 letters and digits in a format called bech32m. Copy one wrong and the checksum fails, so the app tells you.

Your name's key and its recovery key are both hashed out of this code. It doesn't work backwards, so someone who copies the whole node folder still lacks the recovery key. The name's document carries a fingerprint of the recovery key, and other nodes accept a move or an ending only when that key signed it. The signature is SLH-DSA (FIPS 205), a NIST standard made to withstand quantum computers.

Specification: [stable.md 4.1](../../../spec/stable.md), [stable.md 4.3](../../../spec/stable.md)
