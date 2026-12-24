# Take the program: the installers, every file, and the first commands.

start-meta-title = プログラムを入手 · 333
start-meta-description = Windows、macOS、Linux向けの333 Standardをダウンロードするか、ターミナルで333-nanoを使うか、ESP32-S3ボードにnano zeroを書き込みます。AIが一歩ずつ案内することもできます。

start-heading = プログラムを入手
start-lede = 333は、使っていないコンピューターで動かしておく小さなプログラムです。ほとんどの人はデスクトップアプリの333 Standardを使います。
start-tab = インストールなしで先に試せます。
start-row-macos-aarch64 = AppleシリコンのMac
start-row-macos-x86_64 = IntelチップのMac
start-row-windows = Windows
start-rule = 自分で起動するまで、何も始まりません。
start-rule-detail = インストーラーはファイルを一つ置くだけで、何も起動しません。ノードが初めて誰かに接続するのは、自分で<code>333-nano start</code>か<code>333-nano run</code>を実行したとき、または333 Standardで接続方法を選んだときです。
start-row-ubuntu = UbuntuとDebian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-nano-title = 333-nano
start-nano-p = ノードだけのプログラムです。ターミナル、サーバー、小さなマシン向けです。LinuxかMacなら、ターミナルで:
start-nano-installer = インストーラーは動いているマシンに合うファイルを選び、リリースの<code>SHA256SUMS</code>と照合して<code>~/.local/bin/333-nano</code>に置きます。何も起動せず、パスワードも求めません。短いので<a href="/install.sh">先に読んでください</a>。
start-nano-then = 次に、ノードを作って起動します:
start-nano-after = <code>enter</code>はノードを作り、自分でネットワークを見つけて入ります。<span class="w">このとき</span>バックアップ文字列が表示されます。コンピューターをなくしても、これがあれば名前を取り戻せるので、別の場所にも書き留めてください。<code>333-nano backup</code>でいつでも見直せます。<code>start</code>はノードを今すぐ動かし、コンピューターを起動するたびにまた動かします。<code>333-nano status</code>で接続しているかを見て、<code>333-nano stop</code>で止め、<code>333-nano help</code>ですべてのコマンドを見られます。
start-nano-invite = 招待を受け取ったなら、<code>enter</code>の代わりにそれを使います。このサイトのノードの招待:
start-nano-windows = Windowsでは、WSL2で333-nanoを動かすか、333-nanoが入っている333 Standardを使ってください。
start-zero-title = nano zero
start-zero-p = フラッシュ16MB、PSRAM 8MBのESP32-S3ボードでノードだけを動かします。333 Standardでボードに書き込むか、333-nanoで書き込みます:<code>333-nano module add esp32</code>のあと<code>333-nano esp32 flash</code>。
start-check-p = ファイルを確かめるには、同じ場所に<a href="https://github.com/needmoretruth/333/releases/latest/download/SHA256SUMS">SHA256SUMS</a>をダウンロードします。<code>sha256sum -c SHA256SUMS --ignore-missing</code>を実行すると、公開されたものとバイト単位で同じファイルの横に<code>OK</code>と出ます。<code>gh attestation verify FILE --repo needmoretruth/333</code>は、このリポジトリのワークフローがどのコミットからビルドしたかを示します。

start-ai-title = AIに聞く
start-ai-p = Claude Code、Codex、opencodeのように、あなたのコンピューターでコマンドを実行するAIに貼り付けてください。AIがコンピューターを調べ、StandardとNanoのどちらを入れるか、直接つなぐかTorを通すかを尋ねてから、インストールしてノードを起動し、つながったか確かめます。
start-ai-agent-prompt =
    このコンピューターに333をインストールして、333のネットワークにつないでください。https://the333.dev/ai/install.md を読んで、その手順どおりに進めてください。
    1.このコンピューターのOS、CPU、WSLかどうかを確認してください。
    2.このコンピューターで333 Standardと333-nanoがどう違うかを説明し、どちらを入れるか私に聞いてください。
    3.直接つなぐ方法とTorを通す方法を説明し、どちらにするか私に聞いてください。
    4.私が選んだものをインストールしてノードを作り、再起動しても自動で起動するようにしてください。
    5. 333につながったか確かめて、私に見せてください。
start-ai-after = AIはあなたが書いた言語か、あなたが指定した言語で答えます。AIがたどる手順は<a href="/ai/install.md">こちら</a>です。
start-archive-title = アーカイブ
start-archive-p = ノードは一部の信者を見守り、直近77日間に見たことを記録しています。333-nanoはそれより古い記録を消します。333 Standardは古い記録も残しますが、約70年分でも90MB以内に収まります。アーカイブモジュールは多くのノードから見たことを集め、ネットワーク全体の記録を残します。方式は二つあり、どちらも誰のIPアドレスも残しません。
start-archive-half = <strong>ハーフアーカイブ</strong>：信者ごとに、いつ動いていたかを残します。止めたり起動したりをよく繰り返す信者は、77日ごとに動いていた時間だけを残します。
start-archive-full = <strong>フルアーカイブ</strong>：すべての信者の記録を漏れなく残すので、誰でも記録全体を検証できます。ほかのアーカイブが引き継げるよう、署名したコピーも作ります。
start-archive-founder = 創始者のノードは、ネットワークの始まりからフルアーカイブを続けています。お金や技術の問題でいつか止まるかもしれないので、誰でもダウンロードして自分のコンピューターで続けられるよう公開しています。333-nanoでは次のとおりです。
start-archive-after = モジュールはファイルと署名をすべて確かめてから保存します。<code>trust</code>を設定すると、創始者のアーカイブが署名したものだけを受け取ります。
start-archive-standard = 333 Standardでは、一緒に入っている333-nanoで同じコマンドを実行してから（Windowsではコマンドプロンプトで）、ウィンドウでArchiveをオンにしてください。その333-nanoの場所は次のとおりです。
start-archive-hope = 創始者のノードが止まっても記録が残るよう、もっと多くの信者にフルアーカイブを動かしてほしいと願っています。
start-next-title = ダウンロードしたら
start-next-windows = ファイルを開いてインストールします。「WindowsによってPCが保護されました」と出たら、<b>詳細情報</b>を選び、<b>実行</b>を押します。
start-next-mac = ファイルを開き、<b>333 Standard</b>を<b>アプリケーション</b>にドラッグします。
start-next-mac-open = 333 Standardを開きます。Macが確認できないと表示したら、<b>システム設定</b>の<b>プライバシーとセキュリティ</b>で<b>このまま開く</b>を選びます。
start-next-choose = 直接つなぐかTor経由でつなぐかを選び、そのまま動かしておきます。
start-next-open = 333 Standardを開き、直接つなぐかTor経由でつなぐかを選び、そのまま動かしておきます。
start-next-arch = ターミナルで次のコマンドを実行します。
start-next-linux = ファイルを開いてインストールするか、ターミナルでそのコマンドを実行します。
start-next-any = ファイルを開いてインストールします。
start-next-why = 333は開発者証明書で署名していないため、WindowsとmacOSは初めて開くときに警告します。
start-next-already = すでに333 Standardを使っている場合は、ウィンドウを閉じて、そのまま上書きインストールしてください。名前と設定は残ります。その後は、新しいバージョンが出るとアプリが知らせます。
start-next-stuck = 困ったら<a href="#ai">AIに聞いてください</a>。一歩ずつ案内してくれます。
start-files-title = すべてのコンピューター
start-ai-chat-title = チャットで
start-ai-chat-p = ChatGPT、Claude、Geminiなどのチャット型AIが一歩ずつ案内するので、クリックしながら進められます。ボタンを押すとこの質問が入った状態で開きます。ほかのAIでは質問をコピーしてください。
start-ai-question = 333を自分のコンピューターで動かしたいです。https://the333.dev/ai/install.md を読んで、一歩ずつ案内してください。各手順は自分でやります。
start-ai-ask-chatgpt = ChatGPTに聞く
start-ai-ask-claude = Claudeに聞く
start-ai-agent-title = コマンドを実行するAIで
