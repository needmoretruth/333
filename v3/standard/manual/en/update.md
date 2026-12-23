# Update notifier <!-- mod.update -->

Checks once a day whether a new version of 333 is out, and tells you. It is on from the start. Nothing is installed until you press the button.

Off, the app has no way to tell you about a new version. Turn it off only if you would rather check yourself.

<!-- more -->

It fetches the list of new versions every 24 hours. If you connect through Tor or a VPN, this check goes that way too.

The list is signed by the makers of 333. The app checks the signature with the public keys it carries, and checks that the file it downloaded has the hash in the list. If either fails the file is not used, so a file swapped on the way does not get installed.

There are three signatures, SLH-DSA-SHA2-256s, SLH-DSA-SHAKE-256s and LMS with BLAKE2s, and all three have to match. If one kind is ever broken the others still hold.

Technical specification: [modules.md 3](../../../spec/modules.md)
