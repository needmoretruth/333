# Take the program: the installers, every file, and the first commands.

start-meta-title = 取得程式 · 333
start-meta-description = 在 Windows、macOS 或 Linux 上安裝 333 Standard 或 333-nano，或把 nano zero 寫進 ESP32-S3 開發板，並對照發布版本檢查每個檔案。

start-heading = 取得程式
start-lede = 333 是一個小程式，放在一台閒置的電腦上一直執行。它有三種形式，選適合你的那一種。
start-files-machine = 你的機器
start-row-macos-aarch64 = Mac，Apple 晶片
start-row-macos-x86_64 = Mac，Intel
start-row-windows = Windows
start-rule = 在你啟動之前，什麼都不會開始。
start-rule-detail = 安裝指令稿只放下一個檔案，不執行任何東西。只有當你自己執行 <code>333-nano start</code> 或 <code>333-nano run</code>，或在 333 Standard 的視窗裡建立節點時，你的節點才第一次連線別人。
start-standard-title = 333 Standard
start-standard-p = 桌面應用：節點、它的視窗和它的模組，一次裝好。安裝後打開它，在視窗裡建立你的節點。視窗只顯示一次備份字串，請記下來。
start-files-file = 檔案
start-row-ubuntu = Ubuntu 和 Debian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = Linux 套件的名稱裡帶有版本號，所以這些連結會打開發布頁面。這裡的檔案都沒有開發者憑證簽章，所以 Windows 或 Mac 可能會拒絕打開，直到你手動允許。
start-nano-title = 333-nano
start-nano-p = 只有節點的程式，適合終端機、伺服器或小型機器。在 Linux 或 Mac 上，打開終端機：
start-nano-installer = 安裝指令稿會為它所在的機器選好檔案，對照發布版本的 <code>SHA256SUMS</code> 檢查，然後放到 <code>~/.local/bin/333-nano</code>。它不啟動任何東西，也不需要密碼。<a href="/install.sh">先讀一讀</a>，它很短。
start-nano-then = 然後建立你的節點並啟動：
start-nano-after = <code>enter</code> 會建立你的節點並自己找到網路，同時只顯示一次備份字串，請記下來。<code>start</code> 讓節點現在執行，並在每次開機時再次執行。<code>333-nano status</code> 顯示是否已連線，<code>333-nano stop</code> 讓它停止，<code>333-nano help</code> 列出所有指令。
start-nano-invite = 如果有人給了你邀請，就用它代替 <code>enter</code>。本站節點的邀請：
start-nano-windows = 在 Windows 上，可以在 WSL2 裡執行 333-nano，或者使用內含 333-nano 的 333 Standard。
start-zero-title = nano zero
start-zero-p = 在一塊 16 MB 快閃記憶體、8 MB PSRAM 的 ESP32-S3 開發板上只執行節點。用 333 Standard 寫進開發板，或者用 333-nano：先 <code>333-nano module add esp32</code>，再 <code>333-nano esp32 flash</code>。
start-check-title = 檢查檔案
start-check-p = 所有檔案都在<a href="https://github.com/needmoretruth/333/releases/latest">發布頁面</a>上。<code>sha256sum -c SHA256SUMS --ignore-missing</code> 會在與發布頁面上逐位元組相同的檔案旁顯示 <code>OK</code>。<code>gh attestation verify FILE --repo needmoretruth/333</code> 會說明它由本儲存庫的工作流程建置，以及來自哪個提交。

start-ai-title = 讓 AI 來安裝
start-ai-p = 把這段話貼給能在你電腦上執行指令的 AI，例如 Claude Code、Codex 或 opencode。它會查看你的電腦，請你在 Standard 和 Nano 之間、直接連線和透過 Tor 之間做選擇，然後安裝、啟動節點，並檢查是否已連上。
start-ai-after = 提示詞是英文的，AI 會用你平常跟它說話的語言回答。它照<a href="/ai/install.md">這些步驟</a>做。
start-archive-title = 歸檔
start-archive-p = 節點會把它守望的信徒的情況保留 77 天。更早的紀錄，333-nano 會刪掉，333 Standard 會再保留大約 70 年，最多約 90 MB。歸檔模組走得更遠：它向許多節點詢問它們看到的情況，保存整個網路的紀錄，有兩種方式。兩種都不保存任何人的 IP 位址。
start-archive-half = <strong>半歸檔</strong>：每個信徒什麼時候在場。對經常停了又開的信徒，只記每 77 天裡在場了多少個紀元。
start-archive-full = <strong>完整歸檔</strong>：每個信徒的每個紀元，連同任何人核對整份紀錄所需的一切，以及其他歸檔可以接著做下去的簽章快照。
start-archive-founder = 創始者的節點從網路開始起就做完整歸檔。它可能有一天因為資金或技術問題停下。它的快照放在一個公開的儲存桶裡，任何人都可以下載，從那裡接著做完整歸檔：
start-archive-after = 模組在保存任何東西之前會核對每個檔案和每個簽章；設了 <code>trust</code>，就只接受創始者的歸檔簽過章的內容。檔案在那個位址的 <code>rolling/紀元/</code> 和 <code>history/</code> 下，每個檔案的 <span class="w">SHA-256</span> 寫在旁邊的 <code>manifest</code> 裡。
start-archive-hope = 我們希望更多信徒執行完整歸檔，這樣即使創始者的節點停下，紀錄也能留下來。
start-ask-title = 問 AI 333 是什麼
start-ask-p = 把這段話貼給能讀網頁的 AI，例如 ChatGPT、Claude 或 Gemini。它會讀 333 的維基和本站，用你的語言回答。
