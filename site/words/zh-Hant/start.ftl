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
start-zero-p = 在一塊 16 MB 快閃記憶體、8 MB PSRAM 的 ESP32-S3 開發板上只執行節點。用 333 Standard 寫進開發板，或者用 333-nano：先 <code>333-nano module add esp32</code>，再 <code>333-nano esp32 flash</code>。
start-check-title = 檢查檔案
start-check-p = 所有檔案都在<a href="https://github.com/needmoretruth/333/releases/latest">發布頁面</a>上。<code>sha256sum -c SHA256SUMS --ignore-missing</code> 會在與發布頁面上逐位元組相同的檔案旁顯示 <code>OK</code>。<code>gh attestation verify FILE --repo needmoretruth/333</code> 會說明它由本儲存庫的工作流程建置，以及來自哪個提交。
