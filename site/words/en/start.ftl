# Take the program: the installers, every file, and the first commands.

start-meta-title = Take the program · 333
start-meta-description = Install 333 Standard or 333-nano on Windows, macOS or Linux, or put nano zero on an ESP32-S3 board, and check each file against the release.

start-heading = Take the program
start-lede = 333 is a small program you leave running on a computer you can spare. It comes in three forms; take the one that fits.
start-files-machine = Your machine
start-row-macos-aarch64 = Mac, Apple silicon
start-row-macos-x86_64 = Mac, Intel
start-row-windows = Windows
start-rule = Nothing starts until you start it.
start-rule-detail = The installer puts one file in place and runs nothing. Your node first connects to anybody when you run <code>333-nano start</code> or <code>333-nano run</code> yourself, or make it in the window of 333 Standard.
start-standard-title = 333 Standard
start-standard-p = The desktop app: the node, its window and its modules in one install. Open it once it is installed and make your node in its window. The window shows a backup string once; write it down.
start-files-file = File
start-row-ubuntu = Ubuntu and Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = The Linux packages carry the version in their name, so those links open the releases page. Nothing here is signed by a developer certificate, so Windows or a Mac may refuse to open a file until you tell it otherwise.
start-nano-title = 333-nano
start-nano-p = The node alone, for a terminal, a server or a small machine. On Linux or a Mac, in a terminal:
start-nano-installer = The installer picks the file for the machine it runs on, checks it against the release's <code>SHA256SUMS</code>, and puts it at <code>~/.local/bin/333-nano</code>. It starts nothing and needs no password. <a href="/install.sh">Read it first</a>; it is short.
start-nano-then = Then make your node and start it:
start-nano-after = <code>enter</code> makes your node and finds the network by itself, and shows a backup string once; write it down. <code>start</code> runs the node now and every time the computer starts. <code>333-nano status</code> shows whether it is connected, <code>333-nano stop</code> stops it, and <code>333-nano help</code> lists every command.
start-nano-invite = If somebody gave you an invitation, use it in place of <code>enter</code>. This site's node has one:
start-nano-windows = On Windows, run 333-nano in WSL2, or take 333 Standard, which carries it.
start-zero-title = nano zero
start-zero-p = The node on an ESP32-S3 board with 16 MB of flash and 8 MB of PSRAM, doing nothing else. 333 Standard writes it to the board, and so does 333-nano: <code>333-nano module add esp32</code>, then <code>333-nano esp32 flash</code>.
start-check-title = Checking a file
start-check-p = Every file is on <a href="https://github.com/needmoretruth/333/releases/latest">the releases page</a>. <code>sha256sum -c SHA256SUMS --ignore-missing</code> says <code>OK</code> beside each file that is byte for byte the one there. <code>gh attestation verify FILE --repo needmoretruth/333</code> says this repository's workflows built it, and from which commit.
