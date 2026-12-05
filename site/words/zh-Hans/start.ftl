# Take the program: the installers, every file, and the first commands.

start-meta-title = 获取程序 · 333
start-meta-description = 在 Windows、macOS 或 Linux 上安装 333 Standard 或 333-nano，或把 nano zero 写进 ESP32-S3 开发板，并对照发布版本检查每个文件。

start-heading = 获取程序
start-lede = 333 是一个小程序，放在一台闲置的电脑上一直运行。它有三种形式，选适合你的那一种。
start-files-machine = 你的机器
start-row-macos-aarch64 = Mac，Apple 芯片
start-row-macos-x86_64 = Mac，Intel
start-row-windows = Windows
start-rule = 在你启动之前，什么都不会开始。
start-rule-detail = 安装脚本只放下一个文件，不运行任何东西。只有当你自己运行 <code>333-nano start</code> 或 <code>333-nano run</code>，或在 333 Standard 的窗口里创建节点时，你的节点才第一次连接别人。
start-standard-title = 333 Standard
start-standard-p = 桌面应用：节点、它的窗口和它的模块，一次装好。安装后打开它，在窗口里创建你的节点。窗口只显示一次备份字符串，请记下来。
start-files-file = 文件
start-row-ubuntu = Ubuntu 和 Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = Linux 软件包的名字里带有版本号，所以这些链接会打开发布页面。这里的文件都没有开发者证书签名，所以 Windows 或 Mac 可能会拒绝打开，直到你手动允许。
start-nano-title = 333-nano
start-nano-p = 只有节点的程序，适合终端、服务器或小型机器。在 Linux 或 Mac 上，打开终端：
start-nano-installer = 安装脚本会为它所在的机器选好文件，对照发布版本的 <code>SHA256SUMS</code> 检查，然后放到 <code>~/.local/bin/333-nano</code>。它不启动任何东西，也不需要密码。<a href="/install.sh">先读一读</a>，它很短。
start-nano-then = 然后创建你的节点并启动：
start-nano-after = <code>enter</code> 会创建你的节点并自己找到网络，同时只显示一次备份字符串，请记下来。<code>start</code> 让节点现在运行，并在每次开机时再次运行。<code>333-nano status</code> 显示是否已连接，<code>333-nano stop</code> 让它停止，<code>333-nano help</code> 列出所有命令。
start-nano-invite = 如果有人给了你邀请，就用它代替 <code>enter</code>。本站节点的邀请：
start-nano-windows = 在 Windows 上，可以在 WSL2 里运行 333-nano，或者使用自带 333-nano 的 333 Standard。
start-zero-title = nano zero
start-zero-p = 在一块 16 MB 闪存、8 MB PSRAM 的 ESP32-S3 开发板上只运行节点。用 333 Standard 写进开发板，或者用 333-nano：先 <code>333-nano module add esp32</code>，再 <code>333-nano esp32 flash</code>。
start-check-title = 检查文件
start-check-p = 所有文件都在<a href="https://github.com/needmoretruth/333/releases/latest">发布页面</a>上。<code>sha256sum -c SHA256SUMS --ignore-missing</code> 会在与发布页面上逐字节相同的文件旁显示 <code>OK</code>。<code>gh attestation verify FILE --repo needmoretruth/333</code> 会说明它由本仓库的工作流构建，以及来自哪个提交。

start-ai-title = 让 AI 来安装
start-ai-p = 把这段话粘贴给能在你电脑上执行命令的 AI，比如 Claude Code、Codex 或 opencode。它会查看你的电脑，请你在 Standard 和 Nano 之间、直接连接和通过 Tor 之间做选择，然后安装、启动节点，并检查是否已连上。
start-ai-after = 提示词是英文的，AI 会用你平时跟它说话的语言回答。它按<a href="/ai/install.md">这些步骤</a>做。
start-archive-title = 归档
start-archive-p = 节点会把它守望的信徒的情况保留 77 天。更早的记录，333-nano 会删掉，333 Standard 会再保留大约 70 年，最多约 90 MB。归档模块走得更远：它向许多节点询问它们看到的情况，保存整个网络的记录，有两种方式。两种都不保存任何人的 IP 地址。
start-archive-half = <strong>半归档</strong>：每个信徒什么时候在场。对经常停了又开的信徒，只记每 77 天里在场了多少个纪元。
start-archive-full = <strong>完整归档</strong>：每个信徒的每个纪元，连同任何人核对整份记录所需的一切，以及其他归档可以接着做下去的签名快照。
start-archive-founder = 创始者的节点从网络开始起就做完整归档。它可能有一天因为资金或技术问题停下。它的快照放在一个公开的存储桶里，任何人都可以下载，从那里接着做完整归档：
start-archive-after = 模块在保存任何东西之前会核对每个文件和每个签名；设了 <code>trust</code>，就只接受创始者的归档签过名的内容。文件在那个地址的 <code>rolling/纪元/</code> 和 <code>history/</code> 下，每个文件的 <span class="w">SHA-256</span> 写在旁边的 <code>manifest</code> 里。
start-archive-hope = 我们希望更多信徒运行完整归档，这样即使创始者的节点停下，记录也能留下来。
start-ask-title = 问 AI 333 是什么
start-ask-p = 把这段话粘贴给能读网页的 AI，比如 ChatGPT、Claude 或 Gemini。它会读 333 的维基和本站，用你的语言回答。
