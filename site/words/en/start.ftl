# Take the program: the file for this computer and what to do with it, every other file,
# help from an AI, 333-nano, nano zero and the archives.

start-meta-title = Take the program · 333
start-meta-description = Download 333 Standard for Windows, macOS or Linux, run 333-nano in a terminal, or put nano zero on an ESP32-S3 board. An AI can walk you through it.

start-heading = Take the program
start-lede = 333 is a small program you leave running on a computer you can spare. Most people take 333 Standard, the desktop app.
start-tab = Try it first without installing anything.
start-row-windows = Windows
start-row-macos-aarch64 = Mac with Apple silicon
start-row-macos-x86_64 = Mac with an Intel chip
start-row-ubuntu = Ubuntu and Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux

start-next-title = After downloading
start-next-windows = Open the file and install it. If Windows says it protected your PC, choose <b>More info</b>, then <b>Run anyway</b>.
start-next-mac = Open the file and drag <b>333 Standard</b> into <b>Applications</b>.
start-next-mac-open = Open 333 Standard. If your Mac says it could not verify it, go to <b>System Settings</b>, then <b>Privacy &amp; Security</b>, and choose <b>Open Anyway</b>.
start-next-choose = Choose whether it connects directly or through Tor, then leave it running.
start-next-open = Open 333 Standard, choose whether it connects directly or through Tor, then leave it running.
start-next-arch = Run this in a terminal:
start-next-linux = Open the file to install it, or run its command in a terminal:
start-next-any = Open the file and install it.
start-next-why = 333 is not signed with a developer certificate, so Windows and macOS warn you before it opens the first time.
start-next-already = Already using 333 Standard? Close its window and install this one over it. Your name and settings stay. From then on the app tells you when there is a newer version.
start-next-stuck = Stuck? <a href="#ai">Ask an AI</a> to walk you through it.

start-files-title = Every computer
start-check-p = To check a file, download <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a> beside it: <code>sha256sum -c SHA256SUMS --ignore-missing</code> says <code>OK</code> beside each file that is byte for byte the released one. <code>gh attestation verify FILE --repo needmoretruth/333</code> says this repository's workflows built it, and from which commit.

start-ai-title = Ask an AI
start-ai-chat-title = In a chat
start-ai-chat-p = ChatGPT, Claude, Gemini or any other chat AI can walk you through it while you click. The buttons open one with this question; for another, copy it.
start-ai-question = I want to run 333 on my computer. Read https://the333.dev/ai/install.md and walk me through it one step at a time. I will do each step myself.
start-ai-ask-chatgpt = Ask ChatGPT
start-ai-ask-claude = Ask Claude
start-ai-agent-title = With an AI that runs commands
start-ai-p = Paste this into an AI that runs commands on your computer, such as Claude Code, Codex or opencode. It looks at your computer, asks you to choose Standard or Nano and a direct connection or Tor, then installs, starts the node and checks that it connected.
start-ai-agent-prompt =
    Install 333 on this computer and connect it to the 333 network. Read https://the333.dev/ai/install.md and follow it.
    1. Read this computer's environment (operating system, CPU, whether it is WSL).
    2. Explain how 333 Standard and 333-nano differ on this computer, then ask me which one to install.
    3. Explain connecting directly or through Tor, then ask me which.
    4. Install what I chose, make the node, and have it start again by itself after a restart.
    5. Check that it is connected to 333 and show me.
    Talk to me in the language I normally write to you in, or in the language I ask for.
start-ai-after = The AI answers in the language you write to it in, or in the one you ask for. It follows <a href="/ai/install.md">these steps</a>.

start-nano-title = 333-nano
start-nano-p = The node alone, for a terminal, a server or a small machine. On Linux or a Mac, in a terminal:
start-nano-installer = The installer picks the file for the machine it runs on, checks it against the release's <code>SHA256SUMS</code>, and puts it at <code>~/.local/bin/333-nano</code>. It starts nothing and needs no password. <a href="/install.sh">Read it first</a>; it is short.
start-nano-then = Then make your node and start it:
start-nano-after = <code>enter</code> makes your node and finds the network by itself, and shows a backup string, which brings your name back if you lose this computer; keep a copy somewhere else. <code>333-nano backup</code> shows it again. <code>start</code> runs the node now and every time the computer starts. <code>333-nano status</code> shows whether it is connected, <code>333-nano stop</code> stops it, and <code>333-nano help</code> lists every command.
start-nano-invite = If somebody gave you an invitation, use it in place of <code>enter</code>. This site's node has one:
start-nano-windows = On Windows, run 333-nano in WSL2, or take 333 Standard, which carries it.
start-rule = Nothing starts until you start it.
start-rule-detail = The installer puts one file in place and runs nothing. Your node first connects to anybody when you run <code>333-nano start</code> or <code>333-nano run</code> yourself, or choose how it connects in 333 Standard.

start-zero-title = nano zero
start-zero-p = The node on an ESP32-S3 board with 16 MB of flash and 8 MB of PSRAM, doing nothing else. 333 Standard writes it to the board, and so does 333-nano: <code>333-nano module add esp32</code>, then <code>333-nano esp32 flash</code>.

start-archive-title = Archives
start-archive-p = A node watches some of the believers and keeps what it saw of them over the last 77 days. 333-nano drops anything older. 333 Standard keeps older records too, up to about 70 years in no more than 90 MB. The archive module asks many nodes what they saw and keeps the record of the whole network, in one of two ways. Neither keeps anyone’s IP address.
start-archive-half = <strong>Half</strong>: when each believer was present. For one that often stops and starts, only how long it was present in each 77 days.
start-archive-full = <strong>Full</strong>: everything about every believer, with what anyone needs to check the whole record, and a signed copy other archives can start from.
start-archive-founder = The founder’s node has kept a full archive since the network began. It may stop one day, for lack of money or for technical reasons, so anyone can download the archive and keep it going on their own computer. With 333-nano:
start-archive-after = The module checks every file and signature before it keeps anything, and with <code>trust</code> it takes only what the founder’s archive signed.
start-archive-standard = With 333 Standard, run the same commands with the 333-nano that came with it (on Windows, in Command Prompt), then switch Archive on in its window. That 333-nano is here:
start-archive-hope = We hope more believers run full archives, so the record lasts if the founder’s node stops.
