# Your backup <!-- backup.title -->

A code that brings this node's 333 name back on another computer. It starts with `333backup1`.

![When a computer breaks, typing the backup code into a new one carries the same name on.](figure:backup)

333 has no accounts and no password reset. If this computer breaks or goes missing, this code is the only way to get the same name back. The app saves it on this computer, but that copy can be lost with the computer, so write it on paper or put it in a password manager too.

Anyone who has the code can use your name. Don't show it to others.

<!-- more -->

## Getting your name back

1. Install 333 Standard on the new computer and open it.
2. Press "I have an invitation, a backup or a node file".
3. Type the code under "Get your name back". Spaces and capitals don't matter.

Finding your name's records in the network can take a few minutes. The computer gets a new key for the name. The backup code you wrote down stays the same and still works. If 333 still runs under that name on the old computer, it stops there.

## If you lose it

Without the backup, 333 keeps running. Your node prays as before and is still recognised as a believer. Three things are no longer possible:

- bringing the name back on another computer
- changing the name's key if the node's files leak (`333-nano rotate` in a terminal)
- ending the name for good (`333-nano retire` in a terminal)

While this computer works and has the backup saved, you can read it again under "Your backup".

## Where it is kept <!-- backup.where -->

You choose where the app keeps your backup. **Save on this computer** suits most people. It is stored apart from the node's folder, which holds the app's own files, so someone who copies that folder does not get the backup.

Pick **Save in the node's folder** if you want to carry one folder around. On a computer other people use, write the code down and pick **Not on this computer**.

<!-- more -->

| Choice | Where the backup is |
|---|---|
| Save on this computer | `333-backups` in your home folder, one file for each name |
| Save in the node's folder | the file `backup` in that folder |
| Not on this computer | wherever you wrote it down |

The file is readable by your user account only, and the code inside is not encrypted. A person or program that gets into your account can read it.

## How it is made

It is 32 random bytes from the operating system, written as 68 letters and digits in a format called bech32m. Some of them are check characters, so if you copy even one wrong, the app tells you.

Two kinds of key are worked out from this code. The **name's key** is for everyday use. The **recovery key** is for changing the name's key or ending the name. A changed key is the next one worked out from the same code, so the code stays the same. The node's folder holds only the name's key, and neither the backup nor the recovery key can be worked out from that key. If you saved the backup in the node's folder, whoever copies the folder gets the backup too.

Other nodes accept that a name was moved or ended only when the record of it is signed by the recovery key. The signature is SLH-DSA (FIPS 205), a NIST standard made to withstand quantum computers.

Technical specification: [stable.md 4.1](../../../spec/stable.md), [stable.md 4.3](../../../spec/stable.md)
