# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = コピー
js-copied = コピーしました
js-selected = 選択しました
js-terminal = ターミナル
js-state-awake = このサイトのノードは起きています
js-state-not-running = このサイトのノードは動いていません
js-in-hours = { $h } 時間 { $m } 分後
js-in-minutes = { $m } 分後
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = ネットワークの { $n } 番目のエポック

## The network

js-network-state-praying = いま祈っている
js-network-state-believer = 信者
js-network-state-new = まだ信者ではない
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name }（あなたのノード）
js-network-find-bad = ノードの名前は 3331 で始まります。最初の 6 文字以上を入力してください。
js-network-find-none = このサイトのノードが見守るノードに、その名前はありません。
js-network-find-many = そう始まるノードが { $count } 個あります。名前をもっと入力してください。
js-network-find-marked = この端末で、あなたのノードとして印を付けました。
js-network-close = 閉じる
js-network-role-oldest = 最も古いノード
js-network-role-site = このサイトのノード
js-network-role-yours = あなたのノード（この端末）
js-network-role-none = ネットワークのノード
js-network-col-name = 名前
js-network-col-state = いま
js-network-col-created = 作成
js-network-col-prayed = 祈り
js-network-col-reach = 接続
js-network-col-country = 国
js-network-row-keepers = 祈りを預かるノード
js-network-row-keeps-for = 祈りを預けたノード
js-network-row-identity = 同じ ID
js-network-epoch = エポック { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $marked } エポック中 { $present } 回
js-network-more = ほか { $count } 個
js-network-reach-direct = 直接
js-network-reach-door = 別のノード経由
js-network-reach-tor = Tor 経由
js-network-reach-none = アドレスなし
js-network-copy-name = 名前をコピー
js-network-select-name = 上の名前を選択してください
js-network-mine = これは私のノードです
js-network-tag-site = このサイト
js-network-tag-group = ID を共有
js-network-tag-threes = 3が{ $threes }個
js-network-tag-yours = あなたの
js-network-empty = このサイトのノードは、まだ他のノードを見守っていません。

## The map

js-map-unknown = 位置がわからないアドレス
js-map-nobody = このサイトのノードが見守るノードは、まだありません。
js-map-all = すべてのノード
js-map-dot = ノード { $count } 個

## The board

js-board-said = エポック { $epoch } に告げた · { $node }
js-board-site = このサイトのノード
js-board-tor = Tor 経由
