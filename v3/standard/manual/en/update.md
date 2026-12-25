# Updates

When a new version is out, the foot of the window shows it and what got better. Press "Update" and 333 downloads it, installs it and opens again as the new version. Your name and settings stay as they are. You can also look for yourself at any time, under the version in "Settings".

<!-- more -->

Linux asks for your computer's password before it installs. A Mac asks when the app's folder is not yours, and Windows does not ask. The password window belongs to your system, and 333 never sees what you type in it.

If the download is cut off, the next one goes on from there. If the computer goes off in the middle of installing, your name is still there: start it again and press "Update" once more to finish. If the new version does not run, you get back the one you had.

The app installs only what needmoretruth signed. It checks all three signatures on the list (SLH-DSA-SHA2-256s, SLH-DSA-SHAKE-256s and LMS with BLAKE2s) with the public keys it carries, and compares the size and the hashes of the download with the list. The program that installs checks all of it again from the beginning, and installs the very file it checked. It turns away a version lower than yours, and an old list.

Technical specification: [modules.md 8](../../../spec/modules.md)

## Check automatically <!-- update.by_itself -->

Looks for a new version when 333 starts and every 333 minutes. If the window is closed, your computer shows one notice for each version. It is on from the start.

Turn it off and 333 asks nobody by itself, so you do not hear of new versions. "Check now" still works at any time.

Plugins have a switch of their own on the [Plugins](plugins.md) page.

<!-- more -->

It fetches the list of new versions while your node runs, even with the window closed. To change how often, set the minutes of the module "New version notices" under "All commands" in expert mode. If you connect through Tor or a VPN, both the look and the download go that way. While your Tor or VPN is off, it asks for nothing.

## Install automatically <!-- update.auto -->

While this is on, a new version is installed when the window is closed, and the node starts again. A notice tells you afterwards.

You never have to press anything, but the app also changes on the day a version comes out. Leave it off if you want to see what changed first.

<!-- more -->

On Linux, turning it on asks for your password once. After that, installing a newer version needmoretruth signed asks for none. Turning it off, or removing the app, takes that permission away.

If a version could not be installed this way, a notice tells you, and it is not tried again by itself.

## Previous version <!-- update.back -->

If you do not like the new version, press "Go back". You get the one you had before the update. Your name, settings and backup stay as they are.

<!-- more -->

The app keeps the installer of the version before, and checks its signatures again when you go back. The version you went back from is not offered again. The next one is.
