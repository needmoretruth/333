# Take the program: the installers, every file, and the first commands.

start-meta-title = 取得程式 · 333
start-meta-description = 下載 Windows、macOS 或 Linux 版 333 Standard，在終端機裡執行 333-nano，或把 nano zero 寫入 ESP32-S3 開發板。AI 可以一步步帶你完成。

start-heading = 取得程式
start-lede = 333 是一個小程式，放在一台閒置的電腦上一直執行。大多數人用桌面應用程式 333 Standard。
start-tab = 可以先不安裝試試。
start-row-macos-aarch64 = Apple 晶片的 Mac
start-row-macos-x86_64 = Intel 晶片的 Mac
start-row-windows = Windows
start-rule = 在你啟動之前，什麼都不會開始。
start-rule-detail = 安裝指令稿只放下一個檔案，不執行任何東西。只有當你自己執行 <code>333-nano start</code> 或 <code>333-nano run</code>，或在 333 Standard 裡選擇連線方式時，你的節點才第一次連線別人。
start-row-ubuntu = Ubuntu 和 Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = 只有節點的程式，適合終端機、伺服器或小型機器。在 Linux 或 Mac 上，打開終端機：
start-nano-installer = 安裝指令稿會為它所在的機器選好檔案，對照發布版本的 <code>SHA256SUMS</code> 檢查，然後放到 <code>~/.local/bin/333-nano</code>。它不啟動任何東西，也不需要密碼。<a href="/install.sh">先讀一讀</a>，它很短。
start-nano-then = 然後建立你的節點並啟動：
start-nano-after = <code>enter</code> 會建立你的節點並自己找到網路，同時顯示備份字串。電腦丟了，憑它也能找回你的名字，請在別處也記一份。<code>333-nano backup</code> 可以隨時再看。<code>start</code> 讓節點現在執行，並在每次開機時再次執行。<code>333-nano status</code> 顯示是否已連線，<code>333-nano stop</code> 讓它停止，<code>333-nano help</code> 列出所有指令。
start-nano-invite = 如果有人給了你邀請，就用它代替 <code>enter</code>。本站節點的邀請：
start-nano-windows = 在 Windows 上，可以在 WSL2 裡執行 333-nano，或者使用內含 333-nano 的 333 Standard。
start-zero-title = nano zero
start-zero-p = 在一塊 16 MB 快閃記憶體、8 MB PSRAM 的 ESP32-S3 開發板上只執行節點。用 333 Standard 寫進開發板，或者用 333-nano：先 <code>333-nano module add esp32</code>，再 <code>333-nano esp32 flash</code>。
start-check-p = 要驗證檔案，把 <a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a> 下載到同一個資料夾：<code>sha256sum -c SHA256SUMS --ignore-missing</code> 會在每個與發布檔案逐位元組相同的檔案旁顯示 <code>OK</code>。<code>gh attestation verify FILE --repo needmoretruth/333</code> 會說明它由本儲存庫的工作流程從哪個提交建置。

start-ai-title = 問 AI
start-ai-p = 把這段話貼給能在你電腦上執行指令的 AI，例如 Claude Code、Codex 或 opencode。它會查看你的電腦，請你在 Standard 和 Nano 之間、直接連線和透過 Tor 之間做選擇，然後安裝、啟動節點，並檢查是否已連上。
start-ai-agent-prompt =
    在這台電腦上安裝 333，並把它連上 333 網路。請讀 https://the333.dev/ai/install.md 並照著做。
    1. 查看這台電腦的環境（作業系統、CPU、是不是 WSL）。
    2. 說明在這台電腦上 333 Standard 和 333-nano 有什麼不同，然後問我要裝哪一個。
    3. 說明直接連線和透過 Tor 連線，然後問我選哪種。
    4. 安裝我選的那個，建立節點，並讓它在重新開機後自動執行。
    5. 檢查它是否已連上 333，並給我看結果。
start-ai-after = AI 會用你寫給它的語言，或你指定的語言回答。它照<a href="/ai/install.md">這些步驟</a>做。
start-archive-title = 歸檔
start-archive-p = 節點守望一部分信徒，記下最近 77 天裡看到的情況。333-nano 會刪掉更早的紀錄。333 Standard 也保留更早的紀錄，大約 70 年的量也不超過 90 MB。歸檔模組向許多節點收集它們看到的情況，保存整個網路的紀錄，有兩種方式。兩種都不保存任何人的 IP 位址。
start-archive-half = <strong>半歸檔</strong>：每個信徒什麼時候在線。對經常停了又開的信徒，只記每 77 天裡在線了多久。
start-archive-full = <strong>完整歸檔</strong>：每個信徒的全部紀錄，連同任何人核對整份紀錄所需的一切，以及其他歸檔可以接著做下去的簽章副本。
start-archive-founder = 創始者的節點從網路開始起就一直做完整歸檔。它可能有一天因為資金或技術問題停下，所以這份歸檔公開給所有人下載，任何人都可以在自己的電腦上接著做。用 333-nano 這樣做：
start-archive-after = 模組在保存任何東西之前會核對每個檔案和每個簽章；設了 <code>trust</code>，就只接受創始者的歸檔簽過章的內容。
start-archive-standard = 用 333 Standard 的話，用它附帶的 333-nano 執行同樣的指令（Windows 上在命令提示字元裡），再在視窗裡打開 Archive。這個 333-nano 在：
start-archive-hope = 我們希望更多信徒執行完整歸檔，這樣即使創始者的節點停下，紀錄也能留下來。
start-next-title = 下載之後
start-next-windows = 打開檔案並安裝。如果 Windows 顯示「Windows 已保護您的電腦」，按<b>其他資訊</b>，再按<b>仍要執行</b>。
start-next-mac = 打開檔案，把 <b>333 Standard</b> 拖進<b>應用程式</b>。
start-next-mac-open = 打開 333 Standard。如果 Mac 說無法驗證它，前往<b>系統設定</b>的<b>隱私權與安全性</b>，按<b>仍要打開</b>。
start-next-choose = 選擇直接連線還是透過 Tor 連線，然後讓它一直執行。
start-next-open = 打開 333 Standard，選擇直接連線還是透過 Tor 連線，然後讓它一直執行。
start-next-arch = 在終端機裡執行：
start-next-linux = 打開檔案安裝，或在終端機裡執行對應的指令：
start-next-any = 打開檔案並安裝。
start-next-why = 333 沒有用開發者憑證簽署，所以 Windows 和 macOS 第一次打開時會警告。
start-next-already = 已經在用 333 Standard？關掉它的視窗，直接覆蓋安裝。你的名字和設定都會保留。之後有新版本時，應用程式會告訴你。
start-next-stuck = 卡住了？<a href="#ai">問問 AI</a>，它會一步步帶你完成。
start-files-title = 所有電腦
start-ai-chat-title = 在聊天裡
start-ai-chat-p = ChatGPT、Claude、Gemini 或其他聊天 AI 可以一步步帶你完成，你只要跟著點。按鈕會帶著這個問題打開它；用別的 AI 就複製這個問題。
start-ai-question = 我想在自己的電腦上執行 333。請讀 https://the333.dev/ai/install.md ，一步一步教我。每一步我自己來做。
start-ai-ask-chatgpt = 問 ChatGPT
start-ai-ask-claude = 問 Claude
start-ai-agent-title = 用能執行指令的 AI
