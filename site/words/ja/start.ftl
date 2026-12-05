# Take the program: the installers, every file, and the first commands.

start-meta-title = プログラムを入手 · 333
start-meta-description = Windows、macOS、Linuxに333 Standardか333-nanoを入れるか、ESP32-S3ボードにnano zeroを書き込み、各ファイルをリリースと照合します。

start-heading = プログラムを入手
start-lede = 333は、使っていないコンピューターで動かしておく小さなプログラムです。種類は三つあるので、合うものを選んでください。インストールが難しければ、<a href="#ai">AIに任せることもできます</a>。
start-files-machine = あなたのマシン
start-row-macos-aarch64 = Mac、Apple シリコン
start-row-macos-x86_64 = Mac、Intel
start-row-windows = Windows
start-rule = 自分で起動するまで、何も始まりません。
start-rule-detail = インストーラーはファイルを一つ置くだけで、何も起動しません。ノードが初めて誰かに接続するのは、自分で<code>333-nano start</code>か<code>333-nano run</code>を実行したとき、または333 Standardのウィンドウでノードを作ったときです。
start-standard-title = 333 Standard
start-standard-p = デスクトップアプリです。ノードとそのウィンドウ、モジュールが一度にインストールされます。インストール後に開き、ウィンドウでノードを作ってください。ウィンドウはバックアップ文字列を一度だけ表示するので、書き留めてください。
start-files-file = ファイル
start-row-ubuntu = UbuntuとDebian
start-row-fedora = Fedora
start-row-arch = Arch Linux
start-standard-after = Linuxのパッケージは名前にバージョンが入っているため、リンクはリリースページを開きます。ここのファイルは開発者証明書で署名されていないので、WindowsやMacが開くのを拒むことがあります。そのときは自分で許可してください。
start-nano-title = 333-nano
start-nano-p = ノードだけのプログラムです。ターミナル、サーバー、小さなマシン向けです。LinuxかMacなら、ターミナルで:
start-nano-installer = インストーラーは動いているマシンに合うファイルを選び、リリースの<code>SHA256SUMS</code>と照合して<code>~/.local/bin/333-nano</code>に置きます。何も起動せず、パスワードも求めません。短いので<a href="/install.sh">先に読んでください</a>。
start-nano-then = 次に、ノードを作って起動します:
start-nano-after = <code>enter</code>はノードを作り、自分でネットワークを見つけて入ります。<span class="w">このとき</span>バックアップ文字列が一度だけ表示されるので、書き留めてください。<code>start</code>はノードを今すぐ動かし、コンピューターを起動するたびにまた動かします。<code>333-nano status</code>で接続しているかを見て、<code>333-nano stop</code>で止め、<code>333-nano help</code>ですべてのコマンドを見られます。
start-nano-invite = 招待を受け取ったなら、<code>enter</code>の代わりにそれを使います。このサイトのノードの招待:
start-nano-windows = Windowsでは、WSL2で333-nanoを動かすか、333-nanoが入っている333 Standardを使ってください。
start-zero-title = nano zero
start-zero-p = フラッシュ16MB、PSRAM 8MBのESP32-S3ボードでノードだけを動かします。333 Standardでボードに書き込むか、333-nanoで書き込みます:<code>333-nano module add esp32</code>のあと<code>333-nano esp32 flash</code>。
start-check-title = ファイルを確かめる
start-check-p = すべてのファイルは<a href="https://github.com/needmoretruth/333/releases/latest">リリースページ</a>にあります。<code>sha256sum -c SHA256SUMS --ignore-missing</code>は、リリースのものと1バイトも違わないファイルの横に<code>OK</code>と表示します。<code>gh attestation verify FILE --repo needmoretruth/333</code>は、このリポジトリのワークフローがどのコミットからそれをビルドしたかを示します。

start-ai-title = AIにインストールを任せる
start-ai-p = Claude Code、Codex、opencodeのように、あなたのコンピューターでコマンドを実行するAIに貼り付けてください。AIがコンピューターを調べ、StandardとNanoのどちらを入れるか、直接つなぐかTorを通すかを尋ねてから、インストールしてノードを起動し、つながったか確かめます。
start-ai-after = プロンプトは英語ですが、AIはあなたが書いた言語か、あなたが指定した言語で答えます。AIがたどる手順は<a href="/ai/install.md">こちら</a>です。
start-archive-title = アーカイブ
start-archive-p = ノードは一部の信者を見守り、直近77日間に見たことを記録しています。333-nanoはそれより古い記録を消します。333 Standardは古い記録も残しますが、約70年分でも90MB以内に収まります。アーカイブモジュールは多くのノードから見たことを集め、ネットワーク全体の記録を残します。方式は二つあり、どちらも誰のIPアドレスも残しません。
start-archive-half = <strong>ハーフアーカイブ</strong>：信者ごとに、いつ動いていたかを残します。止めたり起動したりをよく繰り返す信者は、77日ごとに動いていた時間だけを残します。
start-archive-full = <strong>フルアーカイブ</strong>：すべての信者の記録を漏れなく残すので、誰でも記録全体を検証できます。ほかのアーカイブが引き継げるよう、署名したコピーも作ります。
start-archive-founder = 創始者のノードは、ネットワークの始まりからフルアーカイブを続けています。お金や技術の問題でいつか止まるかもしれないので、誰でもダウンロードして自分のコンピューターで続けられるよう公開しています。333-nanoでは次のとおりです。
start-archive-after = モジュールはファイルと署名をすべて確かめてから保存します。<code>trust</code>を設定すると、創始者のアーカイブが署名したものだけを受け取ります。
start-archive-standard = 333 Standardでは、一緒に入っている333-nanoで同じコマンドを実行してから（Windowsではコマンドプロンプトで）、ウィンドウでArchiveをオンにしてください。その333-nanoの場所は次のとおりです。
start-archive-hope = 創始者のノードが止まっても記録が残るよう、もっと多くの信者にフルアーカイブを動かしてほしいと願っています。
