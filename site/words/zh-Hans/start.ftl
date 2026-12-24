# Take the program: the installers, every file, and the first commands.

start-meta-title = 获取程序 · 333
start-meta-description = 下载 Windows、macOS 或 Linux 版 333 Standard，在终端里运行 333-nano，或把 nano zero 写入 ESP32-S3 开发板。AI 可以一步步带你完成。

start-heading = 获取程序
start-lede = 333 是一个小程序，放在一台闲置的电脑上一直运行。大多数人用桌面应用 333 Standard。
start-tab = 可以先不安装试试。
start-row-macos-aarch64 = Apple 芯片的 Mac
start-row-macos-x86_64 = Intel 芯片的 Mac
start-row-windows = Windows
start-rule = 在你启动之前，什么都不会开始。
start-rule-detail = 安装脚本只放下一个文件，不运行任何东西。只有当你自己运行 <code>333-nano start</code> 或 <code>333-nano run</code>，或在 333 Standard 里选择连接方式时，你的节点才第一次连接别人。
start-row-ubuntu = Ubuntu 和 Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = 只有节点的程序，适合终端、服务器或小型机器。在 Linux 或 Mac 上，打开终端：
start-nano-installer = 安装脚本会为它所在的机器选好文件，对照发布版本的 <code>SHA256SUMS</code> 检查，然后放到 <code>~/.local/bin/333-nano</code>。它不启动任何东西，也不需要密码。<a href="/install.sh">先读一读</a>，它很短。
start-nano-then = 然后创建你的节点并启动：
start-nano-after = <code>enter</code> 会创建你的节点并自己找到网络，同时显示备份字符串。电脑丢了，凭它也能找回你的名字，请在别处也记一份。<code>333-nano backup</code> 可以随时再看。<code>start</code> 让节点现在运行，并在每次开机时再次运行。<code>333-nano status</code> 显示是否已连接，<code>333-nano stop</code> 让它停止，<code>333-nano help</code> 列出所有命令。
start-nano-invite = 如果有人给了你邀请，就用它代替 <code>enter</code>。本站节点的邀请：
start-nano-windows = 在 Windows 上，可以在 WSL2 里运行 333-nano，或者使用自带 333-nano 的 333 Standard。
start-zero-title = nano zero
start-zero-p = 在一块 16 MB 闪存、8 MB PSRAM 的 ESP32-S3 开发板上只运行节点。用 333 Standard 写进开发板，或者用 333-nano：先 <code>333-nano module add esp32</code>，再 <code>333-nano esp32 flash</code>。
start-check-p = 要校验文件，把 <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a> 下载到同一个文件夹：<code>sha256sum -c SHA256SUMS --ignore-missing</code> 会在每个与发布文件逐字节相同的文件旁显示 <code>OK</code>。<code>gh attestation verify FILE --repo needmoretruth/333</code> 会说明它由本仓库的工作流从哪个提交构建。

start-ai-title = 问 AI
start-ai-p = 把这段话粘贴给能在你电脑上执行命令的 AI，比如 Claude Code、Codex 或 opencode。它会查看你的电脑，请你在 Standard 和 Nano 之间、直接连接和通过 Tor 之间做选择，然后安装、启动节点，并检查是否已连上。
start-ai-agent-prompt =
    在这台电脑上安装 333，并把它连到 333 网络。请读 https://the333.dev/ai/install.md 并照着做。
    1. 查看这台电脑的环境（操作系统、CPU、是不是 WSL）。
    2. 说明在这台电脑上 333 Standard 和 333-nano 有什么不同，然后问我装哪一个。
    3. 说明直接连接和通过 Tor 连接，然后问我选哪种。
    4. 安装我选的那个，创建节点，并让它在重启后自动运行。
    5. 检查它是否已连上 333，并给我看结果。
start-ai-after = AI 会用你写给它的语言，或你指定的语言回答。它按<a href="/ai/install.md">这些步骤</a>做。
start-archive-title = 归档
start-archive-p = 节点守望一部分信徒，记下最近 77 天里看到的情况。333-nano 会删掉更早的记录。333 Standard 也保留更早的记录，大约 70 年的量也不超过 90 MB。归档模块向许多节点收集它们看到的情况，保存整个网络的记录，有两种方式。两种都不保存任何人的 IP 地址。
start-archive-half = <strong>半归档</strong>：每个信徒什么时候在线。对经常停了又开的信徒，只记每 77 天里在线了多久。
start-archive-full = <strong>完整归档</strong>：每个信徒的全部记录，连同任何人核对整份记录所需的一切，以及其他归档可以接着做下去的签名副本。
start-archive-founder = 创始者的节点从网络开始起就一直做完整归档。它可能有一天因为资金或技术问题停下，所以这份归档公开给所有人下载，任何人都可以在自己的电脑上接着做。用 333-nano 这样做：
start-archive-after = 模块在保存任何东西之前会核对每个文件和每个签名；设了 <code>trust</code>，就只接受创始者的归档签过名的内容。
start-archive-standard = 用 333 Standard 的话，用它自带的 333-nano 运行同样的命令（Windows 上在命令提示符里），再在窗口里打开 Archive。这个 333-nano 在：
start-archive-hope = 我们希望更多信徒运行完整归档，这样即使创始者的节点停下，记录也能留下来。
start-next-title = 下载之后
start-next-windows = 打开文件并安装。如果 Windows 提示“Windows 已保护你的电脑”，点<b>更多信息</b>，再点<b>仍要运行</b>。
start-next-mac = 打开文件，把 <b>333 Standard</b> 拖进<b>应用程序</b>。
start-next-mac-open = 打开 333 Standard。如果 Mac 提示无法验证它，前往<b>系统设置</b>的<b>隐私与安全性</b>，点<b>仍要打开</b>。
start-next-choose = 选择直接连接还是通过 Tor 连接，然后让它一直运行。
start-next-open = 打开 333 Standard，选择直接连接还是通过 Tor 连接，然后让它一直运行。
start-next-arch = 在终端里运行：
start-next-linux = 打开文件安装，或在终端里运行对应的命令：
start-next-any = 打开文件并安装。
start-next-why = 333 没有用开发者证书签名，所以 Windows 和 macOS 第一次打开时会提示警告。
start-next-already = 已经在用 333 Standard？关掉它的窗口，直接覆盖安装。你的名字和设置都会保留。之后有新版本时，应用会告诉你。
start-next-stuck = 卡住了？<a href="#ai">问问 AI</a>，它会一步步带你完成。
start-files-title = 所有电脑
start-ai-chat-title = 在聊天里
start-ai-chat-p = ChatGPT、Claude、Gemini 或其他聊天 AI 可以一步步带你完成，你只要跟着点。按钮会带着这个问题打开它；用别的 AI 就复制这个问题。
start-ai-question = 我想在自己的电脑上运行 333。请读 https://the333.dev/ai/install.md ，一步一步教我。每一步我自己来做。
start-ai-ask-chatgpt = 问 ChatGPT
start-ai-ask-claude = 问 Claude
start-ai-agent-title = 用能执行命令的 AI
