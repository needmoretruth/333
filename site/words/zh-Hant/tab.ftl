# Start in a tab: a node in this browser tab, moved later to the program by its backup,
# and a free Worker that prays every 333 minutes.

tab-meta-title = 在分頁中開始 | 333
tab-meta-description = 不用安裝，在這個瀏覽器分頁裡執行 333 節點。之後可以用同一個名字移到 333 Standard 或 333-nano。
tab-heading = 在分頁中開始
tab-lede = 不用安裝，這個分頁就是一個節點。分頁開著時它會祈禱，持續祈禱，其他節點就會認可它為信徒。
tab-start = 開始
tab-closed = 關閉分頁，節點也會休息。在這個瀏覽器裡再次開啟本頁，就會用同一個名字繼續。
tab-error-browser = 這個瀏覽器無法執行。請用較新的 Chrome、Edge、Firefox 或 Safari 開啟本頁。
tab-error-gateway = 現在連不上網路。請稍後再試。
tab-error-twice = 這個節點已在本瀏覽器的另一個分頁中執行。
tab-state = 狀態
tab-state-connecting = 連線中
tab-state-praying = 正在祈禱
tab-state-believer = 信徒
tab-name = 名字
tab-neighbours = 已連線的節點
tab-present = 已祈禱的輪數
tab-believers = 這個分頁看到的信徒
tab-move-title = 移到程式
tab-move-p = 在 333 Standard 或 333-nano 中用這個分頁的備份還原，同一個名字和至今的祈禱都會繼續。移好後請關閉這個分頁。
tab-backup-show = 查看備份
tab-backup = 備份
tab-backup-note = 拿到備份的人都能取走這個名字。不要給任何人看。
tab-move-standard = 在第一個畫面選擇<b>用備份還原</b>，然後輸入備份。
tab-move-nano = 執行下面的指令並貼上備份。幾分鐘內它會找到同一個名字並繼續。
tab-move-get = 程式可在<a href="/start">取得程式</a>下載。
tab-worker-title = 用免費服務繼續祈禱
tab-worker-p = 想在沒開分頁時也祈禱，就把 333 Worker 放到能按時執行程式碼的服務上。下面的步驟以 Cloudflare Workers 免費方案為例，能執行它的類似服務也都可以用。它每 333 分鐘醒來一次，送出祈禱後再睡。它用自己的新名字祈禱，這個名字也隨時可以用備份移到程式。
tab-worker-step-account = 註冊一個 <a href="https://dash.cloudflare.com/sign-up">Cloudflare 帳號</a>。免費。
tab-worker-step-make = 在裝有 Node.js 的電腦終端機裡產生 Worker。
tab-worker-step-backup = 記下它顯示的備份。Worker 資料夾裡的 <code>backup.txt</code> 也有。
tab-worker-step-deploy = 上傳 Worker。第一次會開啟 Cloudflare 登入視窗。上傳後開啟一次它給的網址，就開始祈禱。
tab-worker-terms = 該服務的條款是否允許這樣使用，需要你自己去查，並由你自己負責。
tab-worker-ai-title = 交給 AI
tab-worker-ai-p = 把下面的文字原樣貼給能執行指令的 AI 代理（Claude Code、Codex 等）。
tab-worker-ai-prompt = 閱讀 https://the333.dev/ai/worker.md 並照步驟在我的 Cloudflare 帳號上放一個 333 Worker。備份只給我看。

# The page a 333 worker shows at its own address (site/worker/worker.js), in the
# visitor's language: the kit carries these words (/worker/words.json).
worker-page-title = 333 Worker
worker-page-lede = 即使你的電腦都沒開，這個 Worker 也會用下面的名字每 333 分鐘祈禱一次。
worker-page-name = 名字
worker-page-next = 下次祈禱
worker-page-ends = 祈禱期限
worker-page-wakes = 最近的祈禱
worker-page-none = 還沒有祈禱過。第一次會在上面的時間發出。
worker-page-sent = 已傳送
worker-page-failed = 未傳送
worker-page-why-unreachable = 這個位址的節點沒有回應。
worker-page-why-lost = 祈禱送出前連線中斷了。
worker-page-why-other = 沒能送出。
