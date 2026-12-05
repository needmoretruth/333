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

start-ai-title = Let an AI install it
start-ai-p = Paste this into an AI that runs commands on your computer, such as Claude Code, Codex or opencode. It looks at your computer, asks you to choose Standard or Nano and a direct connection or Tor, then installs, starts the node and checks that it connected.
start-ai-after = It answers in the language you write to it in, and follows <a href="/ai/install.md">these steps</a>.
start-archive-title = Archives
start-archive-p = A node keeps what it saw of the believers it watches for 77 days. 333-nano forgets anything older; 333 Standard keeps it for about 70 years more, at most about 90 MB. The archive module goes further: it asks many nodes what they saw and keeps the record of the whole network, in one of two modes. Neither keeps anyone’s IP address.
start-archive-half = <strong>Half</strong>: when each believer was present. For a believer who often stops and starts, only how many epochs in each 77 days.
start-archive-full = <strong>Full</strong>: every epoch of every believer, with what anyone needs to check the whole record, and a signed snapshot other archives can start from.
start-archive-founder = The founder’s node keeps a full archive from the start of the network. It may stop one day, for money or for technical reasons. Its snapshots are in a public bucket, and anyone can download them and go on from there as a full archive:
start-archive-after = The module checks every file and signature before it keeps anything, and with <code>trust</code> it takes only what the founder’s archive signed. The files are at that address under <code>rolling/EPOCH/</code> and <code>history/</code>, each with its <span class="w">SHA-256</span> in the <code>manifest</code> beside it.
start-archive-hope = We hope more believers run full archives, so the record lasts if the founder’s node stops.
start-ask-title = Ask an AI about 333
start-ask-p = Paste this into an AI that can read the web, such as ChatGPT, Claude or Gemini. It reads the 333 wiki and this site and answers in your language.
