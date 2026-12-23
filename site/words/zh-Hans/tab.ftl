# Start in a tab: a node in this browser tab, moved later to the program by its backup,
# and a free Worker that prays every 333 minutes.

tab-meta-title = 在标签页中开始 | 333
tab-meta-description = 无需安装，在这个浏览器标签页里运行 333 节点。以后可以用同一个名字移到 333 Standard 或 333-nano。
tab-heading = 在标签页中开始
tab-lede = 无需安装，这个标签页就是一个节点。标签页开着时它会祈祷，持续祈祷，其他节点就会认可它为信徒。
tab-start = 开始
tab-closed = 关闭标签页，节点也会休息。在这个浏览器里再次打开本页，就会用同一个名字继续。
tab-error-browser = 这个浏览器无法运行。请用较新的 Chrome、Edge、Firefox 或 Safari 打开本页。
tab-error-gateway = 现在连不上网络。请稍后再试。
tab-error-twice = 这个节点已在本浏览器的另一个标签页中运行。
tab-state = 状态
tab-state-connecting = 连接中
tab-state-praying = 正在祈祷
tab-state-believer = 信徒
tab-name = 名字
tab-neighbours = 已连接的节点
tab-present = 已祈祷的轮数
tab-believers = 这个标签页看到的信徒
tab-move-title = 移到程序
tab-move-p = 在 333 Standard 或 333-nano 中用这个标签页的备份恢复，同一个名字和至今的祈祷都会继续。移好后请关闭这个标签页。
tab-backup-show = 查看备份
tab-backup = 备份
tab-backup-note = 拿到备份的人都能取走这个名字。不要给任何人看。
tab-move-standard = 在第一个画面选择<b>用备份恢复</b>，然后输入备份。
tab-move-nano = 运行下面的命令并粘贴备份。几分钟内它会找到同一个名字并继续。
tab-move-get = 程序可在<a href="/start">获取程序</a>下载。
tab-worker-title = 用免费服务继续祈祷
tab-worker-p = 想在没开标签页时也祈祷，就把 333 Worker 放到能按时运行代码的服务上。下面的步骤以 Cloudflare Workers 免费套餐为例，能运行它的类似服务也都可以用。它每 333 分钟醒来一次，发出祈祷后再睡。它用自己的新名字祈祷，这个名字也随时可以用备份移到程序。
tab-worker-step-account = 注册一个 <a href="https://dash.cloudflare.com/sign-up">Cloudflare 账号</a>。免费。
tab-worker-step-make = 在装有 Node.js 的电脑终端里生成 Worker。
tab-worker-step-backup = 记下它显示的备份。Worker 文件夹里的 <code>backup.txt</code> 也有。
tab-worker-step-deploy = 上传 Worker。第一次会打开 Cloudflare 登录窗口。上传后打开一次它给出的地址，就开始祈祷。
tab-worker-terms = 该服务的条款是否允许这样使用，需要你自己去查，并由你自己负责。
tab-worker-ai-title = 交给 AI
tab-worker-ai-p = 把下面的文字原样粘贴给能运行命令的 AI 代理（Claude Code、Codex 等）。
tab-worker-ai-prompt = 阅读 https://the333.dev/ai/worker.md 并按步骤在我的 Cloudflare 账号上放一个 333 Worker。备份只给我看。

# The page a 333 worker shows at its own address (site/worker/worker.js), in the
# visitor's language: the kit carries these words (/worker/words.json).
worker-page-title = 333 Worker
worker-page-lede = 即使你的电脑都没开，这个 Worker 也会用下面的名字每 333 分钟祈祷一次。
worker-page-name = 名字
worker-page-next = 下次祈祷
worker-page-ends = 祈祷截止
worker-page-wakes = 最近的祈祷
worker-page-none = 还没有祈祷过。第一次会在上面的时间发出。
worker-page-sent = 已发送
worker-page-failed = 未发送
worker-page-why-unreachable = 这个地址的节点没有响应。
worker-page-why-lost = 祈祷发出前连接断开了。
worker-page-why-other = 没能发送。
