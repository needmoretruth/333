# Start in a tab: a node in this browser tab, moved later to the program by its backup,
# and a free Worker that prays every 333 minutes.

tab-meta-title = タブで始める | 333
tab-meta-description = インストールなしで、このブラウザのタブで333のノードを動かします。あとで同じ名前のまま333 Standardや333-nanoへ移せます。
tab-heading = タブで始める
tab-lede = インストールなしで、このタブがノードになります。タブを開いているあいだ祈り、祈り続けるとほかのノードが信者として認めます。
tab-start = 始める
tab-closed = タブを閉じるとノードも休みます。このブラウザでこのページをまた開くと、同じ名前で続きます。
tab-error-browser = このブラウザでは動かせません。最新のChrome、Edge、Firefox、Safariで開いてください。
tab-error-gateway = いまはネットワークにつながりません。少ししてからもう一度試してください。
tab-error-twice = このノードはこのブラウザの別のタブですでに動いています。
tab-state = 状態
tab-state-connecting = 接続中
tab-state-praying = 祈っている
tab-state-believer = 信者
tab-name = 名前
tab-neighbours = つながっているノード
tab-present = 祈った回数
tab-believers = このタブが見ている信者
tab-move-title = プログラムへ移す
tab-move-p = このタブのバックアップで333 Standardや333-nanoから復元すると、同じ名前とこれまでの祈りがそのまま続きます。移したらこのタブは閉じてください。
tab-backup-show = バックアップを表示
tab-backup = バックアップ
tab-backup-note = バックアップがあれば誰でもこの名前を取れます。誰にも見せないでください。
tab-move-standard = 最初の画面で<b>バックアップで復元</b>を選び、バックアップを入力します。
tab-move-nano = 下のコマンドを実行し、バックアップを貼り付けてください。数分で同じ名前を見つけて続きます。
tab-move-get = プログラムは<a href="/start">プログラムを入手</a>から入手できます。
tab-worker-title = 無料サービスで祈り続ける
tab-worker-p = タブを閉じていても祈るように、決まった時刻にコードを動かせるサービスに333のワーカーを置きましょう。下の手順はCloudflare Workersの無料プランを例にしたもので、同じように動かせる似たサービスなら何を使ってもかまいません。333分ごとに一度起きて祈りを送り、また眠ります。ワーカーは自分の新しい名前で祈り、その名前もバックアップでいつでもプログラムへ移せます。
tab-worker-step-account = <a href="https://dash.cloudflare.com/sign-up">Cloudflareのアカウント</a>を作ります。無料です。
tab-worker-step-make = Node.jsが入ったコンピューターのターミナルでワーカーを作ります。
tab-worker-step-backup = 表示されたバックアップを書き留めます。ワーカーのフォルダーの<code>backup.txt</code>にも入っています。
tab-worker-step-deploy = ワーカーを置きます。初回はCloudflareのログイン画面が開きます。置いたあとに出るアドレスを一度開くと祈り始めます。
tab-worker-terms = そのサービスの規約がこの使い方を認めているかは、置く人が自分で調べ、自分で責任を持ちます。
tab-worker-ai-title = AIに任せる
tab-worker-ai-p = コマンドを実行できるAIエージェント(Claude Code、Codexなど)に下の文をそのまま貼り付けてください。
tab-worker-ai-prompt = https://the333.dev/ai/worker.md を読んで、その手順どおりに私のCloudflareアカウントに333のワーカーを置いて。バックアップは私にだけ見せて。

# The page a 333 worker shows at its own address (site/worker/worker.js), in the
# visitor's language: the kit carries these words (/worker/words.json).
worker-page-title = 333ワーカー
worker-page-lede = このワーカーは、パソコンをつけていなくても、下の名前で333分ごとに一度祈ります。
worker-page-name = 名前
worker-page-next = 次の祈り
worker-page-ends = 祈りの期限
worker-page-wakes = 最近の祈り
worker-page-none = まだ祈っていません。上の時刻に最初の祈りを送ります。
worker-page-sent = 送信済み
worker-page-failed = 送信失敗
worker-page-why-unreachable = このアドレスのノードが応答しませんでした。
worker-page-why-lost = 祈りを送る前に接続が切れました。
worker-page-why-other = 送れませんでした。
